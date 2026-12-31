//! A bounded controller. Only a fixed cohort of root Studio handles can
//! receive a policy. New processes never inherit a decision based on PID.
use super::{control, policy::Target, trust::Installation, usage, watch::Watch};
use robsturust::{
    bench::{Applied, Delta, Phase, PhaseBuilder, Report},
    cli::Options,
    priority::{eligible, Pressure, Windows},
    AppResult,
};
use std::{
    collections::BTreeMap,
    io, thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    },
};

#[derive(Debug, PartialEq, Eq)]
pub struct Screen {
    pub active: u32,
    windows: BTreeMap<u32, Windows>,
}
unsafe extern "system" fn window(hwnd: HWND, data: LPARAM) -> i32 {
    // SAFETY: EnumWindows calls synchronously with our unique reference.
    let map = &mut *(data as *mut BTreeMap<u32, Windows>);
    let mut id = 0;
    if GetWindowThreadProcessId(hwnd, &mut id) != 0 {
        if let Some(w) = map.get_mut(&id) {
            if IsWindowVisible(hwnd) != 0 {
                if IsIconic(hwnd) != 0 {
                    w.minimized = true;
                } else {
                    w.visible = true;
                }
            }
        }
    }
    1
}
pub fn foreground() -> u32 {
    let mut id = 0;
    // SAFETY: NULL foreground results in id=0 (never activate).
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut id);
    }
    id
}
impl Screen {
    pub fn read(ids: &[u32]) -> AppResult<Self> {
        let mut windows: BTreeMap<_, _> = ids.iter().map(|&id| (id, Windows::default())).collect();
        // SAFETY: callback observes the map only during this call.
        if unsafe { EnumWindows(Some(window), (&raw mut windows) as LPARAM) } == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        Ok(Self {
            active: foreground(),
            windows,
        })
    }
    pub fn get(&self, id: u32) -> Windows {
        self.windows.get(&id).copied().unwrap_or_default()
    }
}

struct Session {
    targets: Vec<Target>,
    ids: Vec<u32>,
    pressure: Pressure,
    begin: Instant,
}
impl Session {
    fn open(app: &Installation, o: &Options) -> AppResult<Self> {
        let verified = app.verify()?;
        let snapshot = usage::studio_tree()?;
        let ids: Vec<_> = snapshot.iter().map(|p| p.0).collect();
        let screen = Screen::read(&ids)?;
        let chosen = eligible(&snapshot, o.pid, |pid| screen.get(pid));
        if chosen.is_empty() {
            return Err(
                "Tidak ada editor utama yang cocok. Buka Studio dan periksa PID lewat doctor."
                    .into(),
            );
        }
        let targets = chosen
            .iter()
            // A RAM release outlives its phase and would bias a paired comparison.
            .map(|&id| Target::acquire(id, app, o.idle_timers, false))
            .collect::<AppResult<Vec<_>>>()?;
        drop(verified);
        println!("Editor yang diuji {chosen:?}. Minimalkan satu, biarkan satu lagi terlihat.");
        println!("Biarkan server, klien tes, ekspor dan animasi aktif tetap terlihat. Ctrl+C untuk berhenti.");
        if o.idle_timers {
            println!("Timer hemat aktif untuk editor latar. Waktu callback dapat berubah.")
        }
        Ok(Self {
            targets,
            ids,
            pressure: Pressure::default(),
            begin: Instant::now(),
        })
    }
    fn tick(&mut self, screen: &Screen, enabled: bool) -> AppResult<Applied> {
        let mut total = Applied::default();
        let ram = usage::memory()?;
        let pressure = self.pressure.update(ram.ullAvailPhys, ram.ullTotalPhys);
        for t in &mut self.targets {
            // Re-read foreground before writing. A newly focused target is
            // released even if a switch happened during window enumeration.
            let fg = foreground();
            t.tick(
                self.begin.elapsed(),
                screen.get(t.pid),
                if fg == screen.active { fg } else { 0 },
                pressure,
                enabled,
            )?;
            t.record(&mut total);
        }
        Ok(total)
    }
    fn restore(&mut self) -> AppResult<()> {
        let mut failures = vec![];
        for t in &mut self.targets {
            if let Err(e) = t.restore() {
                failures.push(e)
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join(" "))
        }
    }
}

pub fn run(o: &Options) -> AppResult<()> {
    let _guard = control::lock()?;
    let begin = Instant::now();
    let duration = Duration::from_secs(o.seconds.into());
    let mut watch = Watch::new(o);
    println!(
        "Boost berjalan {} detik. Studio yang baru dibuka ikut otomatis. Ctrl+C untuk berhenti.",
        o.seconds
    );
    if !o.keep_ram {
        println!("RAM dilepas saat Studio diminimalkan 8 detik, saat Anda pindah ke program lain, atau saat Anda berhenti sebentar.");
    }
    let mut alone = false;
    while !control::stopped() && begin.elapsed() < duration {
        watch.tick()?;
        match (watch.len(), o.pid) {
            (0, Some(pid)) => {
                return Err(format!(
                    "PID {pid} bukan editor Studio utama yang terbuka. Periksa lewat doctor."
                ))
            }
            (0, None) if !alone => {
                alone = true;
                println!("Menunggu Studio dibuka.");
            }
            (0, None) => {}
            _ => alone = false,
        }
        thread::sleep(Duration::from_millis(500).min(duration.saturating_sub(begin.elapsed())));
    }
    watch.finish()?;
    println!("Boost selesai. Kebijakan yang masih dikelola telah dipulihkan.");
    Ok(())
}

fn require_stable(session: &Session, layout: &Screen) -> AppResult<()> {
    if usage::studios()? != session.ids || session.targets.iter().any(|t| !t.running()) {
        return Err("Proses Studio berubah. Tunggu Play Test stabil sebelum mengulang uji.".into());
    }
    if layout != &Screen::read(&session.ids)? {
        return Err("Jendela atau fokus berubah. Uji dibatalkan agar hasil tidak bias.".into());
    }
    Ok(())
}

fn phase(
    session: &mut Session,
    layout: &Screen,
    readers: &[usage::Process],
    boost: bool,
    seconds: u32,
) -> AppResult<Phase> {
    let label = if boost { "Boost" } else { "Normal" };
    println!("{label} | Penyesuaian 10 detik, lalu {seconds} detik pengukuran.");
    let mut data = PhaseBuilder::default();
    let start = Instant::now();
    let mut first = None;
    let last;
    let mut deadline = Duration::ZERO;
    let mut sample = 0;
    loop {
        if control::stopped() {
            return Err("Uji dibatalkan.".into());
        }
        let screen = Screen::read(&session.ids)?;
        if &screen != layout {
            return Err("Fokus atau jendela berubah. Ulangi dengan tampilan yang sama.".into());
        }
        let policy = session.tick(&screen, boost)?;
        let now = start.elapsed();
        if now >= deadline {
            if now.saturating_sub(deadline) > Duration::from_millis(750) {
                return Err("Jeda pengukuran terlalu lama. Ulangi tanpa sleep.".into());
            }
            require_stable(session, layout)?;
            if sample >= 10 {
                let readings = readers
                    .iter()
                    .map(|r| r.reading(true))
                    .collect::<AppResult<Vec<_>>>()?;
                if readings
                    .iter()
                    .zip(&session.ids)
                    .any(|(p, &pid)| p.usage.foreground != (pid == layout.active))
                {
                    return Err("Fokus berubah saat pembacaan.".into());
                }
                if boost && !policy.any() {
                    return Err("Tidak ada kebijakan Boost aktif. Pastikan editor lain diminimalkan dan Windows mendukung QoS.".into());
                }
                let instant = Instant::now();
                first.get_or_insert(instant);

                data.record(&readings, policy)?;
                if sample == 10 + seconds {
                    last = instant;
                    break;
                }
            }
            deadline += Duration::from_secs(1);
            sample += 1;
        }
        thread::sleep(Duration::from_millis(200).min(deadline.saturating_sub(start.elapsed())));
    }
    let duration = last.duration_since(first.ok_or("Tidak ada awal.")?);
    data.finish(duration.as_secs_f64(), usage::cpus())
}
pub fn bench(app: &Installation, o: &Options) -> AppResult<()> {
    let _guard = control::lock()?;
    let mut session = Session::open(app, o)?;
    let readers = session
        .ids
        .iter()
        .map(|&pid| usage::Process::studio(pid))
        .collect::<AppResult<Vec<_>>>()?;
    println!("Fokuskan Studio dalam 8 detik dan pertahankan sampai selesai. Durasi total sekitar {} detik.",28+2*o.seconds);
    for _ in 0..40 {
        if control::stopped() {
            return Err("Uji dibatalkan.".into());
        }
        thread::sleep(Duration::from_millis(200));
    }
    let layout = Screen::read(&session.ids)?;
    let minimized = session
        .targets
        .iter()
        .filter(|t| layout.get(t.pid).all_minimized())
        .count();
    if minimized == 0 || !layout.get(layout.active).visible {
        return Err("Uji memerlukan satu Studio di depan dan minimal satu editor lain diminimalkan. Gunakan trace untuk satu proses.".into());
    }
    let first = phase(&mut session, &layout, &readers, o.reverse, o.seconds)?;
    session.restore()?;
    let second = phase(&mut session, &layout, &readers, !o.reverse, o.seconds)?;
    session.restore()?;
    let (normal, boost) = if o.reverse {
        (second, first)
    } else {
        (first, second)
    };
    let delta = Delta::between(&normal, &boost)?;
    println!("{} proses | hasil Boost dikurangi Normal", readers.len());
    println!(
        "CPU rata-rata  {:.2}% -> {:.2}%  ({:+.2} poin)",
        normal.total.cpu_pct, boost.total.cpu_pct, delta.cpu_points
    );
    if let Some(value) = delta.private_resident_mib {
        println!("RAM privat rata-rata  {value:+.1} MiB");
    } else {
        println!("RAM privat tidak tersedia pada Windows ini. Jumlah working set bisa menghitung halaman bersama lebih dari sekali.")
    }
    println!(
        "Jumlah working set  {:+.1} MiB | commit privat  {:+.1} MiB | page fault  {:+.1}/detik",
        delta.working_sum_mib, delta.private_commit_mib, delta.faults_per_second
    );
    println!(
        "Sampel kebijakan aktif dari {} | QoS {} | memori {} | timer {}",
        boost.total.samples,
        boost.eco_qos_samples,
        boost.memory_priority_samples,
        boost.timer_policy_samples
    );
    if boost.memory_priority_samples == 0 {
        println!("Kebijakan memori tidak aktif pada uji ini. Selisih RAM tidak dapat dikaitkan dengannya.")
    }
    println!(
        "Ulangi dengan urutan terbalik. Bandingkan kelancaran dari MicroProfiler secara terpisah."
    );
    super::save(
        o.out.as_deref(),
        &Report {
            studio_version: app.version.clone(),
            processes: readers.len(),
            minimized_targets: minimized,
            boost_first: o.reverse,
            idle_timers_requested: o.idle_timers,
            normal,
            boost,
            boost_minus_normal: delta,
        },
    )
}
