use robsturust::AppResult;
use std::{
    io,
    ptr::null,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
        System::{
            Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT},
            Threading::CreateMutexW,
        },
    },
};
static STOP: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn stop(kind: u32) -> i32 {
    if matches!(kind, CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT) {
        STOP.store(true, Ordering::SeqCst);
        if kind == CTRL_CLOSE_EVENT {
            // Windows may terminate the process immediately after a close handler returns.
            for _ in 0..60 {
                if DONE.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
        return 1;
    }
    0
}
pub struct Guard(HANDLE);
impl Drop for Guard {
    fn drop(&mut self) {
        DONE.store(true, Ordering::SeqCst);
        // SAFETY: registered on the main thread, no borrowed state in callback.
        unsafe {
            SetConsoleCtrlHandler(Some(stop), 0);
            CloseHandle(self.0);
        }
    }
}
pub fn stopped() -> bool {
    STOP.load(Ordering::SeqCst)
}
pub fn lock() -> AppResult<Guard> {
    // SAFETY: local-session named mutex, held by handle lifetime only.
    unsafe {
        let handle = CreateMutexW(null(), 0, w!("Local\\RobstuRust.Session.2"));
        if handle.is_null() {
            return Err(io::Error::last_os_error().to_string());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return Err(
                "Sesi Boost atau uji A/B sudah berjalan. Hentikan dengan Ctrl+C di jendela asal."
                    .into(),
            );
        }
        if SetConsoleCtrlHandler(Some(stop), 1) == 0 {
            CloseHandle(handle);
            return Err("Terminal tidak mendukung pemulihan saat interupsi.".into());
        }
        Ok(Guard(handle))
    }
}

/// Spawn only this same binary, with numeric arguments and fixed switches.
/// A real console keeps errors visible and lets Node and npm return immediately.
pub fn own_console(o: &robsturust::cli::Options) -> AppResult<()> {
    use std::{mem::size_of, os::windows::ffi::OsStrExt};
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, CREATE_NEW_CONSOLE, PROCESS_INFORMATION, STARTUPINFOW,
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut command = format!("robsturust.exe boost --seconds {}", o.seconds);
    if let Some(pid) = o.pid {
        command.push_str(&format!(" --pid {pid}"))
    }
    if o.idle_timers {
        command.push_str(" --idle-timers")
    }
    if o.keep_ram {
        command.push_str(" --keep-ram")
    }
    let mut args: Vec<u16> = command.encode_utf16().chain(Some(0)).collect();
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut info = PROCESS_INFORMATION::default();
    // SAFETY: file name is absolute and NUL-terminated, args mutable,
    // no shell/inherited handles. Windows creates fresh console handles.
    unsafe {
        if CreateProcessW(
            path.as_ptr(),
            args.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_NEW_CONSOLE,
            null(),
            null(),
            &startup,
            &mut info,
        ) == 0
        {
            return Err(io::Error::last_os_error().to_string());
        }
        CloseHandle(info.hThread);
        CloseHandle(info.hProcess);
    }
    println!("Konsol Rust dibuka (PID {}). Periksa status di sana. Ctrl+C di konsol Rust untuk berhenti.",info.dwProcessId);
    Ok(())
}
