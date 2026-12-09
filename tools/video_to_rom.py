#!/usr/bin/env python3
"""
Convert any video (.mp4, .mkv, .webm, .gif) into a 1-bit packed ROM image (.bin)
for Pure-NAND Bad Apple Players:
  - 64x64  (@ 16-bit ROM, 256 words/frame, max 4,096 frames in 20-bit ROM)
  - 128x128 (@ 32-bit ROM, 512 words/frame, max 2,048 frames in 20-bit ROM)

Layout per frame:
  - Pixel (x, y) is bit `x & (word_bits - 1)` of word:
      frame * (width * height // word_bits) + y * (width // word_bits) + (x // word_bits)
  - Stored little-endian (`<H` for 16-bit, `<I` for 32-bit), directly loadable via ROM -> "Load .bin / .hex"

Usage:
  python tools/video_to_rom.py bad_apple.mp4 -o bad_apple.bin --fps 15
  python tools/video_to_rom.py bad_apple.mp4 --preset 128x128 -o bad_apple_128x128.bin --fps 9
  python tools/video_to_rom.py --demo --preset 128x128 -o examples/bad_apple_demo_128x128.bin
"""

import argparse
import math
import shutil
import struct
import subprocess
import sys
from pathlib import Path

MAX_WORDS = 1 << 20  # 1,048,576 words (20-bit ROM)

PRESETS = {
    "64x64": (64, 64, 16),
    "128x128": (128, 128, 32),
}


def pack_frame_bytes_to_words(
    gray_frame: bytes,
    width: int = 64,
    height: int = 64,
    word_bits: int = 16,
    threshold: int = 128,
    invert: bool = False,
) -> bytes:
    """Pack row-major grayscale frame bytes into little-endian 16-bit or 32-bit packed pixel words."""
    if width % word_bits != 0:
        raise ValueError(f"width ({width}) must be a multiple of word_bits ({word_bits})")
    words_per_row = width // word_bits
    words_per_frame = height * words_per_row
    byte_width = word_bits // 8
    pack_fmt = "<H" if word_bits == 16 else "<I"
    out = bytearray(words_per_frame * byte_width)
    w_idx = 0
    for y in range(height):
        row_off = y * width
        for chunk in range(0, width, word_bits):
            word = 0
            for bit in range(word_bits):
                px = gray_frame[row_off + chunk + bit]
                lit = (px >= threshold) ^ invert
                if lit:
                    word |= 1 << bit
            struct.pack_into(pack_fmt, out, w_idx * byte_width, word)
            w_idx += 1
    return bytes(out)


def convert_with_ffmpeg(
    input_path: Path,
    output_path: Path,
    width: int,
    height: int,
    word_bits: int,
    fps: float,
    threshold: int,
    invert: bool,
    max_frames: int,
    stretch: bool,
) -> int:
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError(
            "ffmpeg not found on PATH. Install ffmpeg (e.g. `winget install Gyan.FFmpeg` "
            "or `sudo apt install ffmpeg`) and re-run."
        )

    words_per_frame = (width * height) // word_bits
    rom_max_frames = MAX_WORDS // words_per_frame

    if stretch:
        vf = f"fps={fps},scale={width}:{height}:flags=area,format=gray"
    else:
        # Preserve aspect ratio (e.g. 4:3 Bad Apple centered cleanly in black bars)
        vf = (
            f"fps={fps},"
            f"scale={width}:{height}:force_original_aspect_ratio=decrease:flags=area,"
            f"pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:black,"
            f"format=gray"
        )

    cmd = [
        ffmpeg,
        "-v", "error",
        "-i", str(input_path),
        "-vf", vf,
        "-f", "rawvideo",
        "-pix_fmt", "gray",
        "-",
    ]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE)
    assert proc.stdout is not None

    frame_bytes = width * height
    frames_written = 0
    cap = min(max_frames, rom_max_frames)

    with open(output_path, "wb") as f:
        while frames_written < cap:
            raw = proc.stdout.read(frame_bytes)
            if len(raw) < frame_bytes:
                break
            f.write(
                pack_frame_bytes_to_words(
                    raw,
                    width=width,
                    height=height,
                    word_bits=word_bits,
                    threshold=threshold,
                    invert=invert,
                )
            )
            frames_written += 1

    proc.stdout.close()
    proc.wait()
    if proc.returncode not in (0, None) and frames_written == 0:
        raise RuntimeError(f"ffmpeg failed with exit code {proc.returncode}")
    return frames_written


def generate_demo_rom(
    output_path: Path,
    width: int = 64,
    height: int = 64,
    word_bits: int = 16,
    frames: int = 32,
) -> int:
    """Generate a crisp monochrome spinning apple / silhouette demo .bin at any resolution."""
    scale_x = width / 64.0
    scale_y = height / 64.0
    pad_top = height * 0.125
    pad_bot = height * 0.875
    with open(output_path, "wb") as f:
        for fr in range(frames):
            angle = (2.0 * math.pi * fr) / frames
            cx = (width * 0.5) + (10.0 * scale_x) * math.cos(angle)
            cy = (height * 0.5) + (7.0 * scale_y) * math.sin(angle * 2.0)
            buf = bytearray(width * height)
            for y in range(height):
                for x in range(width):
                    if y < pad_top or y >= pad_bot:
                        continue
                    dx = (x - cx) / scale_x
                    dy = (y - cy) / scale_y
                    r = math.hypot(dx, dy)
                    in_body = r < 14.0 and not (dx > 7.5 and abs(dy) < 5.0)
                    in_leaf = (abs(dx - 2.0) < 3.0) and (-18.0 <= dy <= -13.0)
                    wipe = (((x / scale_x) + fr * 2.0) % 64.0) < 32.0
                    lit = in_body or in_leaf
                    if wipe:
                        lit = not lit
                    buf[y * width + x] = 255 if lit else 0
            f.write(
                pack_frame_bytes_to_words(
                    bytes(buf),
                    width=width,
                    height=height,
                    word_bits=word_bits,
                )
            )
    return frames


def main() -> int:
    p = argparse.ArgumentParser(
        description="Convert video to packed 1-bit ROM (.bin) for Pure-NAND Bad Apple Players"
    )
    p.add_argument("input", nargs="?", help="Input video file (.mp4, .mkv, .webm, .gif)")
    p.add_argument("-o", "--output", default="bad_apple.bin", help="Output .bin ROM path")
    p.add_argument(
        "--preset",
        choices=sorted(PRESETS.keys()),
        default="64x64",
        help="Target player preset (64x64 @ 16b ROM, or 128x128 @ 32b ROM)",
    )
    p.add_argument("--width", type=int, default=None, help="Override pixel width")
    p.add_argument("--height", type=int, default=None, help="Override pixel height")
    p.add_argument("--word-bits", type=int, choices=[16, 32], default=None, help="Override ROM word width")
    p.add_argument("--fps", type=float, default=15.0, help="Target frame rate (64x64 fits 3:39 @ <=18 FPS; 128x128 @ <=9.3 FPS)")
    p.add_argument("--threshold", type=int, default=128, help="Luma threshold 0..255 (default: 128)")
    p.add_argument("--invert", action="store_true", help="Invert black and white pixels")
    p.add_argument("--stretch", action="store_true", help="Stretch to target resolution instead of preserving aspect ratio")
    p.add_argument("--max-frames", type=int, default=None, help="Maximum frames to encode (default: full ROM capacity)")
    p.add_argument("--demo", action="store_true", help="Generate a 32-frame animated silhouette demo .bin without ffmpeg")
    args = p.parse_args()

    pw, ph, pbits = PRESETS[args.preset]
    width = args.width or pw
    height = args.height or ph
    word_bits = args.word_bits or pbits
    words_per_frame = (width * height) // word_bits
    rom_max_frames = MAX_WORDS // words_per_frame
    max_frames = args.max_frames or rom_max_frames

    out = Path(args.output)
    if args.demo:
        n = generate_demo_rom(out, width=width, height=height, word_bits=word_bits)
        print(
            f"Wrote {n} {width}x{height} ({word_bits}b) demo frames "
            f"({n * words_per_frame} words, {out.stat().st_size:,} bytes) -> {out}"
        )
        return 0

    if not args.input:
        p.error("Provide an input video file or pass --demo")

    inp = Path(args.input)
    if not inp.exists():
        print(f"Error: input file not found: {inp}", file=sys.stderr)
        return 1

    n = convert_with_ffmpeg(
        inp,
        out,
        width=width,
        height=height,
        word_bits=word_bits,
        fps=args.fps,
        threshold=args.threshold,
        invert=args.invert,
        max_frames=max_frames,
        stretch=args.stretch,
    )
    words = n * words_per_frame
    print(
        f"Encoded {n} frames ({width}x{height}, {word_bits}b) @ {args.fps:g} FPS -> {out} "
        f"({words:,} / {MAX_WORDS:,} ROM words, {out.stat().st_size / 1024:.1f} KiB)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
