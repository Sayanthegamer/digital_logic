pub mod assembler;
pub mod compiler;
pub mod debugger;
pub mod peripherals;
pub mod profiler;
pub mod simulator;
pub mod sleep;
pub mod storage;
pub mod turbo;
pub mod types;
pub mod worker;

#[cfg(test)]
mod tests;

// Re-export everything for backward compatibility
pub use assembler::{
    AssembledProgram, AssemblerError, IsaDefinition, IsaInstruction, OperandFormat, SourceLineInfo,
    assemble, disassemble_word,
};
pub use debugger::{Breakpoint, BreakpointCondition, DebugStopEvent, DebuggerState, Watchpoint};
pub use peripherals::{
    DisplayColorMode, DisplayFrame, KEYBOARD_BIT_A, KEYBOARD_BIT_D, KEYBOARD_BIT_DOWN,
    KEYBOARD_BIT_ENTER, KEYBOARD_BIT_ESC, KEYBOARD_BIT_LEFT, KEYBOARD_BIT_RIGHT, KEYBOARD_BIT_S,
    KEYBOARD_BIT_SHIFT, KEYBOARD_BIT_SPACE, KEYBOARD_BIT_SPARE0, KEYBOARD_BIT_SPARE1,
    KEYBOARD_BIT_SPARE2, KEYBOARD_BIT_SPARE3, KEYBOARD_BIT_UP, KEYBOARD_BIT_W, KEYBOARD_PIN_NAMES,
    MemoryWindow, PeripheralConfig, PeripheralDevice, PeripheralKind, RGBA_BLACK, RGBA_WHITE,
    UART_RING_CAP, decode_pixel_color, parse_memory_file, rgba8888, unpack_rgba8888,
};
pub use simulator::Simulator;
pub use sleep::SleepDomain;
pub use storage::{NO_SOURCE, SoAGateStorage};
pub use turbo::{
    ExecutionMode, TurboEngine, TurboStatus, VerifiedSubchipLut, compile_verified_subchip_lut,
};
pub use types::*;
pub use worker::{SimCommand, SimSnapshot, SimulationWorker};
