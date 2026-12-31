use super::usage::{self, Process};
use robsturust::{
    cli::Options,
    metrics::mib,
    trace::{self, rounded, Frame, Trace},
    AppResult,
};
use std::{
    collections::BTreeMap,
    fs::File,
    io::Write,
    thread,
    time::{Duration, Instant},
};

struct Track {
    p: Process,
    id: u32,
    last: Option<(u64, f64)>,
}

pub fn run(o: &Options) -> AppResult<()> {
    let cores = usage::cpus();
    let mut report = Trace {
        logical_cpus: cores,
        total_mib: rounded(mib(usage::memory()?.ullTotalPhys)),
        frames: vec![],
    };
    let mut tracks = BTreeMap::<u32, Track>::new();
    let mut next = 1u32;
    if o.delay > 0 {
        println!("Fokuskan Studio. Rekaman dimulai dalam {} detik.", o.delay);
        thread::sleep(Duration::from_secs(o.delay.into()));
    }
    let start = Instant::now();
    println!("Rekam {} detik. Untuk compare, pertahankan fokus dan jumlah proses yang sama sampai selesai.",o.seconds);
    let mut previous_count = None;
    let mut min_free = f64::MAX;
    let mut skipped = 0;
    let mut system_last = None;
    for tick in 0..=o.seconds {
        thread::sleep(Duration::from_secs(tick.into()).saturating_sub(start.elapsed()));
        let time = start.elapsed().as_secs_f64();
        if time > tick as f64 + 3.0 {
            return Err("Pengambilan sampel tertunda. Ulangi tanpa sleep Windows.".into());
        }
        let ids = usage::studios()?;
        tracks.retain(|pid, track| track.p.running() && ids.contains(pid));
        let mut missed = 0;
        let mut points = vec![];
        for pid in ids {
            if let std::collections::btree_map::Entry::Vacant(slot) = tracks.entry(pid) {
                match Process::studio(pid) {
                    Ok(p) => {
                        println!("  Studio {next}  |  PID {pid}");
                        slot.insert(Track {
                            p,
                            id: next,
                            last: None,
                        });
                        next += 1;
                    }
                    Err(_) => {
                        missed += 1;
                        continue;
                    }
                }
            }
            let track = tracks.get_mut(&pid).expect("entry inserted or held");
            let Ok(reading) = track.p.reading(true) else {
                missed += 1;
                continue;
            };
            let sample = reading.usage;
            let mut point = trace::point(track.id, sample, track.last, time, cores);
            point.resident = reading.private_resident.map(|n| rounded(mib(n)));
            points.push(point);
            track.last = Some((sample.cpu_ticks, time));
        }
        skipped += missed;
        let free = rounded(mib(usage::memory()?.ullAvailPhys));
        min_free = min_free.min(free);
        if tick % 10 == 0 || previous_count != Some(points.len()) || tick == o.seconds {
            println!("{time:>5.0} dtk  |  {} proses  |  commit privat {:.0} MiB  |  RAM tersedia {free:.0} MiB",points.len(),points.iter().map(|p|p.private).sum::<f64>());
        }
        previous_count = Some(points.len());
        let current = usage::system_times();
        let system_cpu = system_last
            .zip(current)
            .and_then(|(prev, next)| trace::system_cpu(prev, next));
        system_last = current;
        report.frames.push(Frame {
            system_cpu,
            t: rounded(time),
            free,
            missed,
            processes: points,
        });
    }
    if report.max_processes() == 0 {
        return Err(
            "Tidak ada sampel Studio yang bisa dibaca. Buka Studio dengan akun Windows yang sama."
                .into(),
        );
    }
    println!("Maksimum {} proses serentak. RAM tersedia terendah {min_free:.0} MiB. Sampel proses yang terlewat {skipped}.",report.max_processes());
    for id in 1..next {
        let mut points = report
            .frames
            .iter()
            .flat_map(|f| &f.processes)
            .filter(|p| p.id == id);
        if let Some(first) = points.next() {
            let last = points.next_back().unwrap_or(first);
            println!(
                "  Studio {id}   RAM {:+.1} MiB   commit privat {:+.1} MiB",
                last.ram - first.ram,
                last.private - first.private
            );
        }
    }
    println!("Kenaikan selama satu sesi belum membuktikan kebocoran memori.");
    if let Some(path) = &o.out {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
        {
            let html = report.html()?;
            File::create_new(path)
                .and_then(|mut f| f.write_all(html.as_bytes()))
                .map_err(|e| e.to_string())?;
            println!("Buka laporan lokal {}", path.display());
        } else {
            super::save(Some(path), &report)?;
        }
    }
    Ok(())
}
