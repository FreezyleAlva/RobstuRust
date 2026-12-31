mod control;
mod focus;
mod legacy;
mod policy;
mod startup;
mod trace;
mod tray;
mod trust;
mod usage;
mod watch;

use robsturust::{
    cli::{Action, Options},
    metrics::{mib, Summary},
    plan,
    priority::kernel_is_heavy,
    AppResult,
};
use std::{
    fs::File,
    io::Write,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};
use trust::Installation;
use usage::Process;
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

fn start(app: &Installation, place: Option<&Path>, new_window: bool) -> AppResult<()> {
    let args = plan::arguments(place);
    // Hold the verified file open without write/delete sharing until CreateProcess finishes.
    let _verified = app.verify()?;
    let dir = app.path.parent().ok_or("Folder Studio tidak valid.")?;
    let mut cmd = Command::new(&app.path);
    cmd.current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NEW_PROCESS_GROUP);
    if !new_window && place.is_none() && !usage::studios()?.is_empty() {
        println!("Studio sudah terbuka. Gunakan jendela yang ada, atau normal --new untuk membuka satu lagi.");
        return Ok(());
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Studio gagal dijalankan ({e})."))?;
    let pid = child.id();
    println!("Studio {}  |  PID {pid}", app.version);
    if let Ok(Some(status)) = child.try_wait() {
        return Err(format!(
            "Studio langsung keluar ({status}). Cek update Studio."
        ));
    }
    // GUI application. Dropping its handle leaves Studio running independently.
    drop(child);
    Ok(())
}
fn show(s: &Summary) {
    println!(
        "  CPU rata-rata       {:>8.2} % dari {} CPU logis",
        s.cpu_pct, s.logical_cpus
    );
    println!(
        "  RAM rata-rata       {:>8.1} MiB   puncak sampel {:.1} MiB",
        s.working_avg_mib, s.working_peak_sample_mib
    );
    println!(
        "  Commit privat       {:>8.1} MiB   perubahan {:+.1} MiB",
        s.private_avg_mib, s.private_change_mib
    );
    println!(
        "  RAM tersedia min.   {:>8.1} MiB   seluruh PC",
        s.min_free_mib
    );
    println!(
        "  Studio di depan     {:>8.0} %     durasi {:.1} dtk",
        s.foreground_pct, s.seconds
    );
}
fn save(path: Option<&Path>, report: &impl serde::Serialize) -> AppResult<()> {
    if let Some(path) = path {
        let bytes = serde_json::to_vec_pretty(report).map_err(|e| e.to_string())?;
        let mut f = File::create_new(path)
            .map_err(|e| format!("Tidak bisa membuat JSON baru ({e}). Berkas lama tetap utuh."))?;
        f.write_all(&bytes)
            .and_then(|_| f.flush())
            .map_err(|e| e.to_string())?;
        println!("Laporan lokal disimpan di {}", path.display());
    }
    Ok(())
}

fn take_sample(p: &Process, seconds: u32) -> AppResult<Summary> {
    println!("Fokuskan jendela Studio. Pengukuran mulai 5 detik lagi selama {seconds} detik.");
    thread::sleep(Duration::from_secs(5));
    let usage = p.measure(seconds)?;
    show(&usage);
    Ok(usage)
}

fn watch(o: &Options) -> AppResult<()> {
    let ids = usage::studios()?;
    let pid = match (o.pid, ids.as_slice()) {
        (_, []) => return Err("Buka Roblox Studio dahulu.".into()),
        (None, [id]) => *id,
        (Some(id), _) if ids.contains(&id) => id,
        _ => {
            return Err(format!(
                "Tentukan salah satu PID Studio dengan --pid. Pilihan {ids:?}."
            ))
        }
    };
    println!("Mengukur Roblox Studio PID {pid}.");
    let s = take_sample(&Process::studio(pid)?, o.seconds)?;
    save(o.out.as_deref(), &s)
}
fn doctor(o: &Options) -> AppResult<()> {
    let ram = usage::memory()?;
    let ids = usage::studios()?;
    println!(
        "{} CPU logis  |  RAM tersedia {:.0} dari {:.0} MiB",
        usage::cpus(),
        mib(ram.ullAvailPhys),
        mib(ram.ullTotalPhys)
    );
    if let Some(kernel) = usage::nonpaged() {
        println!("Memori kernel Windows  {:.0} MiB", mib(kernel));
        if kernel_is_heavy(kernel, ram.ullTotalPhys) {
            println!("  Terlalu besar. Ini bukan Studio dan tidak bisa dilepas program lain.");
            println!(
                "  Simpan pekerjaan, lalu pilih Restart. Shut down belum tentu mengosongkannya."
            );
        }
    }
    println!("Proses Studio aktif  {}", ids.len());
    for id in ids {
        match Process::studio(id).and_then(|p| p.read()) {
            Ok(s) => println!(
                "  PID {id:<7} RAM {:.1} MiB   commit privat {:.1} MiB",
                mib(s.working_bytes),
                mib(s.private_bytes)
            ),
            Err(e) => println!("  PID {id}  {e}"),
        }
    }
    let app = Installation::detect(o.studio.as_deref())?;
    let _file = app.verify()?;
    println!(
        "Instalasi {}  |  Tanda tangan Roblox Corporation valid.",
        app.version
    );
    println!("Gunakan trace untuk merekam Play Test atau bench untuk uji dua fase.");
    Ok(())
}

pub fn run(o: &Options, place: Option<&Path>) -> AppResult<()> {
    if o.out.as_ref().is_some_and(|p| p.exists()) {
        return Err("Nama laporan sudah ada. Pilih nama baru.".into());
    }
    match o.action {
        Action::Start => return tray::start(o.always),
        Action::Stop => return tray::stop(),
        Action::Tray => return tray::run(o.clone()),
        Action::Boost => return focus::run(o),
        Action::RemoveToolbar => return legacy::remove(),
        Action::Watch => return watch(o),
        Action::Trace => return trace::run(o),
        Action::Doctor => return doctor(o),
        _ => {}
    }
    let app = Installation::detect(o.studio.as_deref())?;
    match o.action {
        Action::Bench => focus::bench(&app, o),
        Action::Normal => start(&app, place, o.new_window),
        _ => Err("Perintah tidak dikenali.".into()),
    }
}
