//! Optional sign-in entry for the current user. Nothing is written until the
//! user turns it on in the menu, and turning it off removes the entry.
use robsturust::AppResult;
use std::{env, io, os::windows::ffi::OsStrExt, path::PathBuf, ptr::null_mut};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
            RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
        },
    },
};

pub const MAIN: &str = "robsturust.exe";
/// Starts the icon without a console window at sign-in.
pub const LAUNCHER: &str = "robsturust-tray.exe";
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Task Manager records a disabled entry here.
const APPROVED: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: PCWSTR = w!("RobstuRust");

pub fn home() -> AppResult<PathBuf> {
    let root = env::var_os("LOCALAPPDATA").ok_or("LocalAppData tidak ditemukan.")?;
    Ok(PathBuf::from(root).join("RobstuRust").join("app"))
}
fn launcher() -> Option<PathBuf> {
    home()
        .ok()
        .map(|h| h.join(LAUNCHER))
        .filter(|p| p.is_file())
}
pub fn available() -> bool {
    launcher().is_some()
}
fn command(path: &std::path::Path) -> Vec<u16> {
    let quote = u16::from(b'"');
    [quote]
        .into_iter()
        .chain(path.as_os_str().encode_wide())
        .chain([quote, 0])
        .collect()
}
pub fn enabled() -> bool {
    let Some(path) = launcher() else {
        return false;
    };
    let wanted = command(&path);
    let mut value = [0u16; 1024];
    let mut size = size_of_val(&value) as u32;
    let mut state = [0u8; 12];
    let mut length = state.len() as u32;
    // SAFETY: both buffers are writable and their byte sizes are passed.
    unsafe {
        let run = RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        );
        let approved = RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            NAME,
            RRF_RT_REG_BINARY,
            null_mut(),
            state.as_mut_ptr().cast(),
            &mut length,
        );
        run == 0
            && value.get(..size as usize / 2) == Some(wanted.as_slice())
            && (approved != 0 || state[0] & 1 == 0)
    }
}
pub fn set(on: bool) -> AppResult<()> {
    // SAFETY: constant key names. The value is a terminated string whose exact
    // size in bytes is passed, and Windows copies it.
    let status = unsafe {
        if on {
            let path = launcher().ok_or("The startup program is missing. Run start again.")?;
            let value = command(&path);
            RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                value.as_ptr().cast(),
                size_of_val(value.as_slice()) as u32,
            )
        } else {
            match RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) {
                ERROR_FILE_NOT_FOUND => 0,
                status => status,
            }
        }
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32).to_string())
    }
}
