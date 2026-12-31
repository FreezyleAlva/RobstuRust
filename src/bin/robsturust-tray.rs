//! Double-click and sign-in entry point. It opens no console and only runs
//! `robsturust.exe start` from its own folder.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::{
        env,
        os::windows::process::CommandExt,
        process::{Command, ExitCode, Stdio},
    };
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
    let started = env::current_exe().ok().and_then(|here| {
        Command::new(here.with_file_name("robsturust.exe"))
            .arg("start")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .ok()
    });
    if started.is_some() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(not(windows))]
fn main() {}
