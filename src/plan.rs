use crate::AppResult;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};
pub const EXE: &str = "RobloxStudioBeta.exe";
pub const NAMES: [&str; 2] = [EXE, "RobloxStudio.exe"];

pub fn studio_name(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|x| NAMES.iter().any(|n| x.eq_ignore_ascii_case(n)))
}

/// Only one directory below Versions. Never use PATH, the current directory or the network.
pub fn candidates(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root.join("Roblox").join("Versions")) else {
        return vec![];
    };
    entries
        .flatten()
        .filter(|e| {
            e.file_type().is_ok_and(|t| t.is_dir())
                && e.file_name().to_string_lossy().starts_with("version-")
        })
        .flat_map(|e| NAMES.map(|name| e.path().join(name)))
        .filter(|p| p.is_file())
        .collect()
}

pub fn local_place(path: &Path) -> AppResult<PathBuf> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("rbxl") || e.eq_ignore_ascii_case("rbxlx"))
    {
        return Err("Pilih berkas lokal .rbxl atau .rbxlx.".into());
    }
    let full = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !full.is_file() {
        return Err("Berkas place tidak ditemukan.".into());
    }
    Ok(full)
}

/// Each value is a separate OS argument. Arbitrary CLI switches never reach Studio.
pub fn arguments(place: Option<&Path>) -> Vec<OsString> {
    match place {
        None => vec![],
        Some(path) => vec![
            "--task".into(),
            "EditFile".into(),
            "--localPlaceFile".into(),
            path.into(),
        ],
    }
}
