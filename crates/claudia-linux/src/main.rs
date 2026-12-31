//! The binary `claudia-linux`.

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    claudia_linux::run()
}

/// The program is for Linux: other systems have clients of their own.
#[cfg(not(target_os = "linux"))]
fn main() {}
