# Deployment and Build Guide

This simulator is built using Rust and `eframe`. It compiles to native standalone executables for desktop and Android.

## Prerequisites

1. Install [Rust via rustup](https://rustup.rs/).
2. For Linux users, install the required graphics/Wayland dependencies for `eframe`/`winit`:
   ```bash
   # Ubuntu/Debian
   sudo apt-get update
   sudo apt-get install -y pkg-config libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev
   ```

## Development Build

To build and run the simulator in debug mode:

```bash
cargo run
```

To run the complete test suite (51 unit tests and 20 integration suites, 138 tests total):

```bash
cargo test
```

## Feature Flags & Optional Cranelift JIT

By default, the `jit` feature is enabled (`default = ["jit"]`), activating the Cranelift native JIT backend for `TurboJit` mode on supported 64-bit targets (`x86_64`, `aarch64`, `riscv64`, `s390x`). To build without Cranelift JIT dependencies (falling back to `TurboFastPath`):

```bash
cargo build --release --no-default-features
```

## Production / Release Build

For maximum performance (crucial when simulating complex circuits like 32-bit CPUs, multi-bank RAM, or 1,000,000+ gate circuits), you **must** build in release mode:

```bash
cargo build --release
```

The resulting executable will be located at:
- **Linux/macOS**: `./target/release/logic_simulator_bin`
- **Windows**: `.\target\release\logic_simulator_bin.exe`

You can run it directly:

```bash
cargo run --release
```

## Distribution

Because the application compiles to a standalone binary (linked to system graphics backends like DirectX, Vulkan, Metal, or OpenGL/Wayland/X11), you can package the executable generated in `target/release/` and distribute it directly.

## Android Build

The application compiles as a native Android APK using `android.app.NativeActivity` and `eframe` / `winit`, offering fullscreen hardware acceleration and touch-gesture support.

### Prerequisites

1. **Install Android NDK & SDK**:
   - Ensure the Android SDK and NDK are installed on your machine.
   - Set the `NDK_HOME` or `ANDROID_NDK_ROOT` environment variable to point to your NDK installation directory.

2. **Add Android Targets**:
   ```bash
   rustup target add aarch64-linux-android armv7-linux-androideabi
   ```

3. **Install cargo-ndk**:
   ```bash
   cargo install cargo-ndk
   ```

### Building the Release APK

1. **Compile Native Libraries**:
   Compile the Rust codebase using `cargo-ndk` to generate the `.so` native library binaries:
   ```bash
   cargo ndk -t arm64-v8a -t armeabi-v7a -o android/app/src/main/jniLibs build --release
   ```
   `Cargo.toml` automatically gates the optional `cranelift-*` dependencies to 64-bit architectures (`x86_64`, `aarch64`, `riscv64`, `s390x`), so `arm64-v8a` (`aarch64`) builds with Cranelift JIT enabled while `armeabi-v7a` (`armv7`) compiles cleanly without Cranelift and falls back at runtime to `TurboFastPath`.

2. **Assemble APK with Gradle**:
   Navigate to the `android/` Gradle project directory and compile the package:
   ```bash
   cd android
   ./gradlew assembleRelease
   ```

The resulting release APK will be located at:
- `android/app/build/outputs/apk/release/app-release.apk`

## Example Circuits & ROM Conversion Tool

Pre-built Pure-NAND motherboard demos (such as `examples/bad_apple_pure_nand.json`, `examples/bad_apple_128x128_pure_nand.json`, and accompanying `.bin` ROM images) can be opened directly from the simulator.

To convert video files (`.mp4`, `.mkv`, `.webm`, `.gif`) into little-endian 1-bit packed ROM `.bin` images for `Rom` peripherals (or generate a standalone test image without `ffmpeg`):

```bash
python tools/video_to_rom.py bad_apple.mp4 -o bad_apple.bin --fps 15
python tools/video_to_rom.py --demo --preset 128x128 -o examples/bad_apple_demo_128x128.bin
```
