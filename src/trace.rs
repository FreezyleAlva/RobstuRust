//! The exported trace contains only numeric metrics, booleans and session-local IDs.
use crate::{
    metrics::{mib, Sample},
    AppResult,
};
use serde::Serialize;
#[derive(Debug, Serialize)]
pub struct Point {
    pub id: u32,
    pub ram: f64,
    pub private: f64,
    pub resident: Option<f64>,
    pub cpu: Option<f64>,
    pub focused: bool,
}

#[derive(Debug, Serialize)]
pub struct Frame {
    pub t: f64,
    pub free: f64,
    pub system_cpu: Option<f64>,
    pub missed: u32,
    pub processes: Vec<Point>,
}
#[derive(Debug, Serialize)]
pub struct Trace {
    pub logical_cpus: u32,
    pub total_mib: f64,
    pub frames: Vec<Frame>,
}

pub fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
pub fn point(id: u32, s: Sample, last: Option<(u64, f64)>, now: f64, cores: u32) -> Point {
    let cpu = last.and_then(|(ticks, time)| {
        let delta = now - time;
        if delta <= 0.0 || cores == 0 {
            return None;
        }
        let used = s.cpu_ticks.checked_sub(ticks)?;
        Some(rounded(used as f64 / 100_000.0 / delta / cores as f64))
    });
    Point {
        id,
        ram: rounded(mib(s.working_bytes)),
        private: rounded(mib(s.private_bytes)),
        resident: None,
        cpu,
        focused: s.foreground,
    }
}

impl Trace {
    pub fn html(&self) -> AppResult<String> {
        let data = serde_json::to_string(self).map_err(|e| e.to_string())?;
        Ok(include_str!("report.html").replace("__TRACE_JSON__", &data.replace('<', "\\u003c")))
    }
    pub fn max_processes(&self) -> usize {
        self.frames
            .iter()
            .map(|f| f.processes.len())
            .max()
            .unwrap_or(0)
    }
}

/// Kernel time includes idle time. Discontinuities are missing, never 0%.
pub fn system_cpu(previous: (u64, u64), current: (u64, u64)) -> Option<f64> {
    let idle = current.0.checked_sub(previous.0)?;
    let total = current.1.checked_sub(previous.1)?;
    if total == 0 || idle > total {
        return None;
    }
    Some(rounded(100.0 * (total - idle) as f64 / total as f64))
}
