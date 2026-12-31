//! Explicit removal only. Never ship/install the old quality-changing plugin.
use super::usage;
use robsturust::AppResult;
use std::{fs, io::Read, path::PathBuf, ptr::null};
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
const LEGACY_SHA256: &str = "18effd233f30bcc4febd025aa880763517f1f887a9a816fdbd74b3bd3b97c3eb";
pub fn remove() -> AppResult<()> {
    if !usage::studios()?.is_empty() {
        return Err("Pulihkan kualitas lewat toolbar lama jika masih aktif, simpan pekerjaan, lalu tutup semua Studio.".into());
    }
    let root = std::env::var_os("LOCALAPPDATA").ok_or("LocalAppData tidak ditemukan.")?;
    let path = PathBuf::from(root)
        .join("Roblox")
        .join("Plugins")
        .join("RobstuRust.rbxmx");
    if !path.try_exists().map_err(|e| e.to_string())? {
        println!("Toolbar lama tidak ditemukan.");
        return Ok(());
    }
    let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() != 3355 {
        return Err("Plugin berbeda dari toolbar purwarupa. Dibiarkan utuh.".into());
    }
    let mut data = [0u8; 3355];
    fs::File::open(&path)
        .and_then(|mut f| f.read_exact(&mut data))
        .map_err(|e| e.to_string())?;
    let mut digest = [0u8; 32];
    // SAFETY: documented SHA-256 pseudo handle on Windows 10 or newer.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            data.as_ptr(),
            data.len() as u32,
            digest.as_mut_ptr(),
            32,
        )
    };
    let hash: String = digest.iter().map(|v| format!("{v:02x}")).collect();
    if status != 0 || hash != LEGACY_SHA256 {
        return Err("Isi toolbar berbeda dari purwarupa. Dibiarkan utuh.".into());
    }
    fs::remove_file(&path).map_err(|e| e.to_string())?;
    println!("Toolbar purwarupa dilepas. Periksa sendiri nilai grafis lama di Studio.");
    Ok(())
}
