//! Paired measurements with a stable set of process handles, foreground PID
//! and minimized windows. Keep increases and unavailable counters explicit.
use crate::{
    metrics::{mib, Sample, Summary},
    AppResult,
};
use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub struct Reading {
    pub usage: Sample,
    pub private_resident: Option<u64>,
    pub faults: u32,
}
#[derive(Default, Debug, Clone, Copy, Serialize)]
pub struct Applied {
    pub timer_policy: usize,
    pub eco_qos: usize,
    pub memory_priority: usize,
}
impl Applied {
    pub fn any(&self) -> bool {
        self.timer_policy + self.eco_qos + self.memory_priority != 0
    }
}
#[derive(Debug, Serialize)]
pub struct Phase {
    pub total: Summary,
    pub private_resident_avg_mib: Option<f64>,
    pub faults_per_second: f64,
    pub timer_policy_samples: usize,
    pub eco_qos_samples: usize,
    pub memory_priority_samples: usize,
    pub any_policy_samples: usize,
}
#[derive(Default)]
pub struct PhaseBuilder {
    totals: Vec<Sample>,
    previous: Vec<u32>,
    faults: u64,
    resident: Vec<Option<u64>>,
    samples: Vec<Applied>,
}
impl PhaseBuilder {
    pub fn record(&mut self, data: &[Reading], policy: Applied) -> AppResult<()> {
        if data.is_empty() || (!self.previous.is_empty() && self.previous.len() != data.len()) {
            return Err("Set proses berubah saat uji.".into());
        }
        if !self.previous.is_empty() {
            for (p, old) in data.iter().zip(&self.previous) {
                self.faults += u64::from(p.faults.wrapping_sub(*old));
            }
        }
        self.previous = data.iter().map(|r| r.faults).collect();
        self.totals.push(Sample {
            cpu_ticks: data.iter().map(|r| r.usage.cpu_ticks).sum(),
            working_bytes: data.iter().map(|r| r.usage.working_bytes).sum(),
            private_bytes: data.iter().map(|r| r.usage.private_bytes).sum(),
            available_bytes: data[0].usage.available_bytes,
            foreground: data.iter().any(|r| r.usage.foreground),
        });
        self.resident
            .push(data.iter().map(|r| r.private_resident).sum());
        self.samples.push(policy);
        Ok(())
    }
    pub fn finish(self, seconds: f64, cpus: u32) -> AppResult<Phase> {
        let total = Summary::calculate(&self.totals, seconds, cpus)?;
        let resident: Option<u64> = self.resident.iter().copied().sum();
        Ok(Phase {
            private_resident_avg_mib: resident.map(|n| mib(n) / total.samples as f64),
            faults_per_second: self.faults as f64 / seconds,
            timer_policy_samples: self.samples.iter().filter(|s| s.timer_policy > 0).count(),
            eco_qos_samples: self.samples.iter().filter(|s| s.eco_qos > 0).count(),
            memory_priority_samples: self
                .samples
                .iter()
                .filter(|s| s.memory_priority > 0)
                .count(),
            any_policy_samples: self.samples.iter().filter(|s| s.any()).count(),
            total,
        })
    }
}
#[derive(Serialize, Debug)]
pub struct Delta {
    pub cpu_points: f64,
    pub private_resident_mib: Option<f64>,
    pub working_sum_mib: f64,
    pub private_commit_mib: f64,
    pub faults_per_second: f64,
    pub minimum_available_mib: f64,
}
impl Delta {
    pub fn between(a: &Phase, b: &Phase) -> AppResult<Self> {
        if a.any_policy_samples > 0 || b.any_policy_samples == 0 {
            return Err("Tidak ada pasangan fase normal dan fase dengan kebijakan aktif. Hasil tidak dapat dibandingkan.".into());
        }
        if a.total.logical_cpus != b.total.logical_cpus
            || a.total.samples != b.total.samples
            || a.total.foreground_pct != 100.0
            || b.total.foreground_pct != 100.0
        {
            return Err("Kondisi sistem atau fokus selama uji berbeda.".into());
        }
        Ok(Self {
            cpu_points: b.total.cpu_pct - a.total.cpu_pct,
            private_resident_mib: b
                .private_resident_avg_mib
                .zip(a.private_resident_avg_mib)
                .map(|(b, a)| b - a),
            working_sum_mib: b.total.working_avg_mib - a.total.working_avg_mib,
            private_commit_mib: b.total.private_avg_mib - a.total.private_avg_mib,
            faults_per_second: b.faults_per_second - a.faults_per_second,
            minimum_available_mib: b.total.min_free_mib - a.total.min_free_mib,
        })
    }
}
#[derive(Serialize)]
pub struct Report {
    pub studio_version: String,
    pub processes: usize,
    pub minimized_targets: usize,
    pub boost_first: bool,
    pub idle_timers_requested: bool,
    pub normal: Phase,
    pub boost: Phase,
    pub boost_minus_normal: Delta,
}
