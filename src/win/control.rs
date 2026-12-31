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
                "Sesi Boost atau uji A/B sudah berjalan. Tekan Ctrl+C di jendela asal, atau jalankan stop jika ikonnya ada di pojok taskbar."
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
