//! Verify the file itself and the leaf signer before spawning a candidate.
//! No shell, PATH search, PowerShell profile or remote fetch is involved.
use robsturust::{
    plan::{candidates, studio_name},
    AppResult,
};
use std::{
    env,
    fs::{self, File, OpenOptions},
    mem::size_of,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HANDLE, INVALID_HANDLE_VALUE},
        Security::{
            Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE},
            WinTrust::*,
        },
        Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, FILE_SHARE_READ,
            VS_FIXEDFILEINFO,
        },
    },
};

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn file_version(path: &Path) -> Option<[u32; 4]> {
    let name = wide(path);
    // SAFETY: name is terminated. The API owns the returned sub-block within `bytes`.
    unsafe {
        let len = GetFileVersionInfoSizeW(name.as_ptr(), null_mut());
        if !(1..=4_194_304).contains(&len) {
            return None;
        }
        let mut bytes = vec![0u8; len as usize];
        if GetFileVersionInfoW(name.as_ptr(), 0, len, bytes.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut info = null_mut();
        let mut size = 0;
        if VerQueryValueW(bytes.as_ptr().cast(), w!("\\"), &mut info, &mut size) == 0
            || info.is_null()
            || (size as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let fields = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        if fields.dwSignature != 0xFEEF04BD {
            return None;
        }
        let (hi, lo) = (fields.dwFileVersionMS, fields.dwFileVersionLS);
        Some([hi >> 16, hi & 0xffff, lo >> 16, lo & 0xffff])
    }
}

unsafe fn leaf_name(state: HANDLE) -> Option<String> {
    // SAFETY: only called before closing a successful WinVerifyTrust state.
    if state.is_null() {
        return None;
    }
    let data = WTHelperProvDataFromStateData(state);
    if data.is_null() {
        return None;
    }
    let signer = WTHelperGetProvSignerFromChain(data, 0, 0, 0);
    if signer.is_null() {
        return None;
    }
    let cert = WTHelperGetProvCertFromChain(signer, 0);
    if cert.is_null() || (*cert).pCert.is_null() {
        return None;
    }
    let mut name = [0u16; 512];
    let n = CertGetNameStringW(
        (*cert).pCert,
        CERT_NAME_SIMPLE_DISPLAY_TYPE,
        0,
        null(),
        name.as_mut_ptr(),
        name.len() as u32,
    ) as usize;
    if n < 2 || n >= name.len() {
        return None;
    }
    String::from_utf16(&name[..n - 1]).ok()
}

fn verified_file(path: &Path) -> AppResult<File> {
    let handle = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|e| format!("Berkas Studio tidak bisa dibuka ({e})."))?;
    let name = wide(path);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: name.as_ptr(),
        hFile: handle.as_raw_handle(),
        ..Default::default()
    };
    let mut trust = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: handle, name, info and state all outlive both calls. Always close trust state.
    let (status, signer) = unsafe {
        let status = WinVerifyTrust(INVALID_HANDLE_VALUE, &mut action, (&raw mut trust).cast());
        let signer = if status == 0 {
            leaf_name(trust.hWVTStateData)
        } else {
            None
        };
        trust.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(INVALID_HANDLE_VALUE, &mut action, (&raw mut trust).cast());
        (status, signer)
    };
    if status != 0 {
        return Err(format!("Windows gagal memverifikasi tanda tangan Studio (0x{status:08X}). Perbarui lewat installer resmi."));
    }
    if !signer.is_some_and(|s| s.eq_ignore_ascii_case("Roblox Corporation")) {
        return Err("Penerbit file tidak terverifikasi sebagai Roblox Corporation.".into());
    }
    Ok(handle)
}

pub struct Installation {
    pub path: PathBuf,
    pub version: String,
}
impl Installation {
    pub fn detect(explicit: Option<&Path>) -> AppResult<Self> {
        let mut items = if let Some(custom) = explicit {
            if !studio_name(custom) {
                return Err(
                    "Arahkan --studio ke RobloxStudio.exe atau RobloxStudioBeta.exe.".into(),
                );
            }
            vec![custom.to_owned()]
        } else {
            ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
                .into_iter()
                .filter_map(env::var_os)
                .flat_map(|root| candidates(Path::new(&root)))
                .collect()
        };
        if items.is_empty() {
            return Err("Studio belum ditemukan. Buka Studio resmi sekali atau berikan --studio dengan lokasi RobloxStudio.exe atau RobloxStudioBeta.exe.".into());
        }
        items.sort_by_cached_key(|p| {
            (
                file_version(p),
                p.metadata().and_then(|m| m.modified()).ok(),
            )
        });
        // Never silently fall back to an old binary when the most recent one fails verification.
        let path = fs::canonicalize(items.pop().unwrap())
            .map_err(|e| format!("Instalasi Studio tidak dapat diakses ({e})."))?;
        if !studio_name(&path) {
            return Err("Nama executable tidak sesuai.".into());
        }
        let version =
            file_version(&path).ok_or("Versi Studio tidak terbaca. Periksa instalasi.")?;
        let version = version.map(|n| n.to_string()).join(".");
        Ok(Self { path, version })
    }

    pub fn verify(&self) -> AppResult<File> {
        let file = verified_file(&self.path)?;
        let now = file_version(&self.path)
            .ok_or("Versi tidak terbaca.")?
            .map(|n| n.to_string())
            .join(".");
        if now != self.version {
            return Err("Versi Studio berubah di tengah pengujian. Ulangi setelah update.".into());
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn our_test_executable_is_not_studio() {
        let this = std::env::current_exe().unwrap();
        assert!(verified_file(&this).is_err());
        assert!(Installation::detect(Some(&this)).is_err());
    }
}
