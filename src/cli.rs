use crate::AppResult;
use std::{collections::HashSet, ffi::OsString, path::PathBuf};

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Action {
    Normal,
    Doctor,
    Watch,
    Boost,
    Start,
    Stop,
    Tray,
    RemoveToolbar,
    Trace,
    Bench,
    Help,
    Version,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub action: Action,
    pub studio: Option<PathBuf>,
    pub place: Option<PathBuf>,
    pub pid: Option<u32>,
    pub seconds: u32,
    pub out: Option<PathBuf>,
    pub reverse: bool,
    pub idle_timers: bool,
    pub keep_ram: bool,
    pub always: bool,
    pub delay: u32,
    pub dry_run: bool,
    pub new_window: bool,
}

impl Options {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> AppResult<Self> {
        use Action::*;
        let mut args = args.into_iter().peekable();
        let action = match args.peek().map(|s| s.to_string_lossy()).as_deref() {
            None => Normal,
            Some("-h" | "--help" | "help") => Help,
            Some("-V" | "--version" | "version") => Version,
            Some("normal" | "map" | "play") => Normal,
            Some("doctor") => Doctor,
            Some("watch") => Watch,
            Some("boost" | "focus") => Boost,
            Some("start") => Start,
            Some("stop") => Stop,
            // Internal. `start` runs the installed copy with it.
            Some("tray") => Tray,
            Some("remove-toolbar") => RemoveToolbar,
            Some("trace") => Trace,
            Some("bench") => Bench,
            Some("toolbar" | "no-plugins" | "bench-plugins" | "lite") => return Err(
                "Perintah v0.1 dihapus. Gunakan boost atau bench dengan setelan Studio tetap utuh."
                    .into(),
            ),
            Some(s) if s.starts_with("--") => Normal,
            _ => return Err("Perintah tidak dikenal. Lihat --help.".into()),
        };
        if matches!(action, Help | Version)
            || args
                .peek()
                .is_some_and(|a| !a.to_string_lossy().starts_with("--"))
        {
            args.next();
        }
        let mut o = Self {
            action,
            studio: None,
            place: None,
            pid: None,
            seconds: match action {
                Trace => 120,
                Boost => 1800,
                Bench => 45,
                _ => 20,
            },
            out: None,
            reverse: false,
            idle_timers: false,
            keep_ram: false,
            always: false,
            delay: 0,
            dry_run: false,
            new_window: false,
        };
        let mut seen = HashSet::new();
        while let Some(flag) = args.next() {
            let key = flag.to_str().ok_or("Nama opsi tidak valid.")?;
            if !seen.insert(key.to_owned()) {
                return Err(format!("Opsi {key} berulang."));
            }
            let mut value = || {
                args.next()
                    .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with("--"))
                    .ok_or_else(|| format!("Isi nilai untuk {key}."))
            };
            match key {
                "--help" | "-h" => {
                    o.action = Help;
                    break;
                }
                "--studio" if matches!(action, Normal | Doctor | Boost | Bench) => {
                    o.studio = Some(value()?.into())
                }
                "--place" if action == Normal => o.place = Some(value()?.into()),
                "--new" if action == Normal => o.new_window = true,
                "--pid" if matches!(action, Watch | Boost | Bench) => {
                    o.pid = Some(
                        value()?
                            .to_string_lossy()
                            .parse::<u32>()
                            .ok()
                            .filter(|n| *n > 0)
                            .ok_or("PID harus bilangan positif.")?,
                    )
                }
                "--seconds" if matches!(action, Watch | Boost | Bench | Trace) => {
                    let (min, max) = match action {
                        Boost => (10, 14400),
                        Trace => (5, 3600),
                        Bench => (15, 600),
                        _ => (5, 600),
                    };
                    o.seconds = value()?
                        .to_string_lossy()
                        .parse::<u32>()
                        .ok()
                        .filter(|n| (min..=max).contains(n))
                        .ok_or_else(|| format!("Durasi {min} sampai {max} detik."))?;
                }
                "--delay" if action == Trace => {
                    o.delay = value()?
                        .to_string_lossy()
                        .parse::<u32>()
                        .ok()
                        .filter(|v| *v <= 60)
                        .ok_or("Jeda 0 sampai 60 detik.")?;
                }
                "--out" if matches!(action, Watch | Trace | Bench) => {
                    let path = PathBuf::from(value()?);
                    if !path.extension().is_some_and(|s| {
                        s.eq_ignore_ascii_case("json")
                            || (action == Trace && s.eq_ignore_ascii_case("html"))
                    }) {
                        return Err("Gunakan .json untuk --out atau .html khusus trace.".into());
                    }
                    o.out = Some(path);
                }
                "--idle-timers" if matches!(action, Boost | Bench) => o.idle_timers = true,
                "--keep-ram" if action == Boost => o.keep_ram = true,
                "--always" if action == Start => o.always = true,
                "--reverse" if action == Bench => o.reverse = true,
                "--dry-run" if action == Normal => o.dry_run = true,
                _ if action == Start => {
                    return Err(format!(
                        "start tidak memerlukan {key}. Boost tetap aktif sampai Anda klik Quit di ikonnya."
                    ))
                }
                _ => return Err(format!("Opsi {key} tidak sesuai. Lihat --help.")),
            }
        }
        Ok(o)
    }
}

pub fn glb_paths(args: impl IntoIterator<Item = OsString>) -> AppResult<(PathBuf, PathBuf)> {
    let mut iter = args.into_iter();
    let (mut input, mut output) = (None, None);
    while let Some(arg) = iter.next() {
        if arg == "--out" && output.is_none() {
            let value = iter
                .next()
                .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with('-'))
                .ok_or("--out perlu nama berkas GLB.")?;
            output = Some(PathBuf::from(value));
        } else if !arg.is_empty() && !arg.to_string_lossy().starts_with('-') && input.is_none() {
            input = Some(PathBuf::from(arg));
        } else {
            return Err(
                "Gunakan glb FILE.gltf [--out FILE.glb]. Satu input dan satu output.".into(),
            );
        }
    }
    let input = input.ok_or("Pilih satu berkas .gltf.")?;
    let output = output.unwrap_or_else(|| input.with_extension("glb"));
    Ok((input, output))
}
