//! Small helpers that talk to the operating system.

use std::io;
use std::path::Path;
use std::process::Command;

/// Opens `path` in the system file manager (Explorer, Finder, …).
pub fn open_in_file_manager(path: &Path) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    // Spawn and forget: the file manager runs on its own.
    Command::new(program).arg(path).spawn().map(|_| ())
}
