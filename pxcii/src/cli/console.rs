//! Console mode setup for ANSI escape sequences.

/// Turns on virtual terminal processing of stdout on Windows.
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn enable_ansi() {
    use windows_sys::Win32::System::Console::{
        GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        STD_OUTPUT_HANDLE,
    };

    // SAFETY: both calls only read and rewrite the console mode of this process. When stdout is a
    // pipe or a file, they fail and leave the mode unchanged, which is what a pipe consumer wants.
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0;
        let _ = GetConsoleMode(handle, &raw mut mode);
        let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
    }
}

/// Unix terminals understand escape sequences without setup.
#[cfg(not(windows))]
pub(crate) fn enable_ansi() {}
