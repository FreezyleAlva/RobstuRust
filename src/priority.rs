//! State for a single, already authenticated process handle. No Win32 calls.
use std::time::Duration;
pub const GRACE: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Windows {
    pub minimized: bool,
    pub visible: bool,
}
impl Windows {
    pub fn all_minimized(self) -> bool {
        self.minimized && !self.visible
    }
}

#[derive(Default, Debug)]
pub struct Pressure(bool);
impl Pressure {
    /// Hysteresis avoids toggling memory priority around one threshold.
    pub fn update(&mut self, available: u64, total: u64) -> bool {
        self.0 = total != 0
            && u128::from(available) * 100 < u128::from(total) * if self.0 { 22 } else { 15 };
        self.0
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub cpu: bool,
    pub memory: bool,
}

#[derive(Default)]
pub struct Gate(Option<Duration>);
impl Gate {
    pub fn evaluate(
        &mut self,
        now: Duration,
        windows: Windows,
        foreground: u32,
        pid: u32,
        pressure: bool,
    ) -> Request {
        if foreground == 0 || foreground == pid || !windows.all_minimized() {
            self.0 = None;
            return Request::default();
        }
        let cpu = now.saturating_sub(*self.0.get_or_insert(now)) >= GRACE;
        Request {
            cpu,
            memory: cpu && pressure,
        }
    }
}

/// Smallest resident size worth releasing. Below it, a release only adds faults.
pub const RELEASE_FLOOR: u64 = 512 << 20;

/// Release physical RAM once per minimized period. Reopening re-arms it.
#[derive(Default, Debug)]
pub struct Release(bool);
impl Release {
    pub fn due(&mut self, idle: bool, resident: u64) -> bool {
        if !idle {
            self.0 = false;
            return false;
        }
        if self.0 {
            return false;
        }
        self.0 = true;
        resident >= RELEASE_FLOOR
    }
}

/// Alter a setting only when it starts at its default. A change by another
/// program retires that setting for this process for the rest of this run.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lease {
    #[default]
    Free,
    Owned,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Apply,
    Restore,
    Leave,
    Retire,
}

impl Lease {
    pub fn decide<T: Eq>(self, current: T, normal: T, ours: T, want: bool) -> Change {
        match self {
            Self::Retired => Change::Leave,
            Self::Owned if current != ours => Change::Retire,
            Self::Owned if !want => Change::Restore,
            Self::Free if want && current != normal => Change::Retire,
            Self::Free if want => Change::Apply,
            _ => Change::Leave,
        }
    }
}
/// The initial snapshot fixes who can be managed. A Studio parent, an
/// excluded PID or a headless process can never join through later polling.
pub fn eligible(
    snapshot: &[(u32, u32)],
    selected: Option<u32>,
    windows: impl Fn(u32) -> Windows,
) -> Vec<u32> {
    snapshot
        .iter()
        .filter_map(|&(pid, parent)| {
            if pid == 0
                || selected.is_some_and(|v| v != pid)
                || snapshot.iter().any(|&(id, _)| id == parent)
            {
                return None;
            }
            let w = windows(pid);
            (w.visible || w.minimized).then_some(pid)
        })
        .collect()
}
