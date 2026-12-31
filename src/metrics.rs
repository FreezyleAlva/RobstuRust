use crate::AppResult;
use serde::Serialize;
const MIB: f64 = 1_048_576.0;
pub fn mib(bytes: u64) -> f64 {
    bytes as f64 / MIB
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub cpu_ticks: u64,
    pub working_bytes: u64,
    pub private_bytes: u64,
    pub available_bytes: u64,
    pub foreground: bool,
}

#[derive(Serialize, Debug)]
pub struct Summary {
    pub seconds: f64,
    pub samples: usize,
    pub logical_cpus: u32,
    pub cpu_pct: f64,
    pub working_avg_mib: f64,
    pub working_peak_sample_mib: f64,
    pub private_avg_mib: f64,
    pub private_change_mib: f64,
    pub min_free_mib: f64,
    pub foreground_pct: f64,
}

impl Summary {
    pub fn calculate(points: &[Sample], seconds: f64, logical_cpus: u32) -> AppResult<Self> {
        if points.len() < 2 || !seconds.is_finite() || seconds <= 0.0 || logical_cpus == 0 {
            return Err("Data pengukuran belum cukup.".into());
        }
        let first = points[0];
        let last = points[points.len() - 1];
        let ticks = last
            .cpu_ticks
            .checked_sub(first.cpu_ticks)
            .ok_or("Penghitung CPU mundur.")?;
        let n = points.len() as f64;
        let avg = |f: fn(&Sample) -> u64| points.iter().map(|p| mib(f(p))).sum::<f64>() / n;
        Ok(Self {
            seconds,
            samples: points.len(),
            logical_cpus,
            cpu_pct: ticks as f64 / 10_000_000.0 / seconds / logical_cpus as f64 * 100.0,
            working_avg_mib: avg(|p| p.working_bytes),
            working_peak_sample_mib: mib(points
                .iter()
                .map(|p| p.working_bytes)
                .max()
                .unwrap_or_default()),
            private_avg_mib: avg(|p| p.private_bytes),
            private_change_mib: mib(last.private_bytes) - mib(first.private_bytes),
            min_free_mib: mib(points
                .iter()
                .map(|p| p.available_bytes)
                .min()
                .unwrap_or_default()),
            foreground_pct: points.iter().filter(|p| p.foreground).count() as f64 / n * 100.0,
        })
    }
}
