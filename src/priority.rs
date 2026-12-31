//! State for a single, already authenticated process handle. No Win32 calls.
use std::{collections::BTreeSet, time::Duration};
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
/// An open editor needs more to justify the pages it will read back.
pub const OPEN_FLOOR: u64 = 1 << 30;
/// Window used to decide that Studio has finished loading.
pub const STEADY: Duration = Duration::from_secs(10);
/// Studio reads back what it really uses within this time.
pub const SETTLE: Duration = Duration::from_secs(120);
/// Shortest time between two automatic releases of one process.
pub const COOLDOWN: Duration = Duration::from_secs(300);

/// One observation of an authenticated process.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub now: Duration,
    /// Every window has been minimized for the grace period.
    pub minimized: bool,
    /// No keyboard or mouse input for a moment.
    pub quiet: bool,
    pub resident: u64,
}

/// Decides when physical RAM goes back to Windows. A minimized editor is
/// released on arrival. An open editor is released once it stops growing and
/// the user pauses. Both repeat only after real growth and a cooldown.
#[derive(Default, Debug)]
pub struct Release {
    parked: bool,
    steady: bool,
    base: Option<(Duration, u64)>,
    last: Option<Duration>,
    settled: Option<u64>,
}
impl Release {
    pub fn due(&mut self, v: View) -> bool {
        let arrived = v.minimized && !self.parked;
        if !v.minimized && self.parked && self.last.is_some() {
            // Learn the size in use again. The minimized size is not a baseline.
            self.last = Some(v.now);
            self.settled = None;
        }
        self.parked = v.minimized;
        let age = self.last.map(|t| v.now.saturating_sub(t));
        if self.settled.is_none() && age.is_some_and(|a| a >= SETTLE) {
            self.settled = Some(v.resident);
        }
        let (from, before) = *self.base.get_or_insert((v.now, v.resident));
        if v.now.saturating_sub(from) >= STEADY {
            self.steady = before.abs_diff(v.resident).saturating_mul(20) <= before;
            self.base = Some((v.now, v.resident));
        }
        let regrown = age.is_some_and(|a| a >= COOLDOWN)
            && self.settled.is_some_and(|s| v.resident >= s + s / 3);
        let due = if v.minimized {
            v.resident >= RELEASE_FLOOR && (arrived || regrown)
        } else {
            v.resident >= OPEN_FLOOR && self.steady && v.quiet && (age.is_none() || regrown)
        };
        if due {
            self.done(v.now);
        }
        due
    }
    /// Also called after a release the user asked for.
    pub fn done(&mut self, now: Duration) {
        self.last = Some(now);
        self.settled = None;
        self.base = None;
        self.steady = false;
    }
}

/// Kernel memory that cannot be paged is normally a small share of RAM. A
/// large share points at a driver, and no process release can recover it.
pub fn kernel_is_heavy(nonpaged: u64, total: u64) -> bool {
    nonpaged >= 1536 << 20 && total != 0 && u128::from(nonpaged) * 5 >= u128::from(total)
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

/// Membership for a session that keeps running. A process first seen under
/// another Studio stays excluded, even after that parent closes.
#[derive(Default, Debug)]
pub struct Cohort {
    children: BTreeSet<u32>,
    refused: BTreeSet<u32>,
}
impl Cohort {
    pub fn newcomers(
        &mut self,
        snapshot: &[(u32, u32)],
        managed: &[u32],
        selected: Option<u32>,
        windows: impl Fn(u32) -> Windows,
    ) -> Vec<u32> {
        let live: BTreeSet<u32> = snapshot.iter().map(|p| p.0).collect();
        self.children.retain(|p| live.contains(p));
        self.refused.retain(|p| live.contains(p));
        self.children.extend(
            snapshot
                .iter()
                .filter(|(_, parent)| live.contains(parent))
                .map(|p| p.0),
        );
        eligible(snapshot, selected, windows)
            .into_iter()
            .filter(|p| {
                !managed.contains(p) && !self.children.contains(p) && !self.refused.contains(p)
            })
            .collect()
    }
    /// Ask Windows only once per process.
    pub fn refuse(&mut self, pid: u32) {
        self.refused.insert(pid);
    }
}
