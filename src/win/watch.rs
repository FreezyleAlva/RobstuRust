//! Long-running manager shared by the console and the notification area.
//! Studio processes join and leave while it runs.
use super::{
    focus::{foreground, Screen},
    policy::{Freed, Target},
    trust::Installation,
    usage,
};
use robsturust::{
    cli::Options,
    priority::{Cohort, Pressure},
    AppResult,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const SCAN: Duration = Duration::from_secs(5);

pub struct Watch {
    targets: Vec<Target>,
    cohort: Cohort,
    pressure: Pressure,
    begin: Instant,
    scanned: Option<Instant>,
    pid: Option<u32>,
    studio: Option<PathBuf>,
    idle_timers: bool,
    release: bool,
}
impl Watch {
    pub fn new(o: &Options) -> Self {
        Self {
            targets: vec![],
            cohort: Cohort::default(),
            pressure: Pressure::default(),
            begin: Instant::now(),
            scanned: None,
            pid: o.pid,
            studio: o.studio.clone(),
            idle_timers: o.idle_timers,
            release: !o.keep_ram,
        }
    }
    pub fn len(&self) -> usize {
        self.targets.len()
    }
    /// Physical RAM of every managed Studio right now.
    pub fn resident(&self) -> u64 {
        self.targets.iter().filter_map(Target::resident).sum()
    }
    fn join(&mut self) -> AppResult<()> {
        let snapshot = usage::studio_tree()?;
        let ids: Vec<_> = snapshot.iter().map(|p| p.0).collect();
        let screen = Screen::read(&ids)?;
        let managed: Vec<_> = self.targets.iter().map(|t| t.pid).collect();
        let new = self
            .cohort
            .newcomers(&snapshot, &managed, self.pid, |pid| screen.get(pid));
        for pid in new {
            match self.acquire(pid) {
                Ok(target) => {
                    println!("PID {pid} | Studio ikut dikelola.");
                    self.targets.push(target);
                }
                Err(e) => {
                    eprintln!("PID {pid} | Dilewati. {e}");
                    self.cohort.refuse(pid);
                }
            }
        }
        Ok(())
    }
    fn acquire(&self, pid: u32) -> AppResult<Target> {
        // Studio can update between two launches. Detect and verify each time.
        let app = Installation::detect(self.studio.as_deref())?;
        let _verified = app.verify()?;
        Target::acquire(pid, &app, self.idle_timers, self.release)
    }
    /// One polling step. Returns the releases that happened in it.
    pub fn tick(&mut self) -> AppResult<Vec<Freed>> {
        self.targets.retain(Target::running);
        if self.scanned.is_none_or(|t| t.elapsed() >= SCAN) {
            self.scanned = Some(Instant::now());
            self.join()?;
        }
        let ids: Vec<_> = self.targets.iter().map(|t| t.pid).collect();
        let screen = Screen::read(&ids)?;
        let ram = usage::memory()?;
        let pressure = self.pressure.update(ram.ullAvailPhys, ram.ullTotalPhys);
        let idle = usage::input_idle();
        let now = self.begin.elapsed();
        let mut freed = vec![];
        let mut failed = vec![];
        for t in &mut self.targets {
            let fg = foreground();
            let fg = if fg == screen.active { fg } else { 0 };
            match t.tick(now, screen.get(t.pid), fg, pressure, true) {
                Ok(minimized) => {
                    // An unknown foreground counts as Studio, so nothing is assumed.
                    let behind = fg != 0 && fg != t.pid;
                    freed.extend(t.release_when_due(now, minimized, behind, idle));
                }
                Err(e) => {
                    eprintln!("{e}");
                    failed.push(t.pid);
                }
            }
        }
        for pid in failed {
            self.cohort.refuse(pid);
            self.targets.retain(|t| t.pid != pid);
        }
        Ok(freed)
    }
    pub fn release_now(&mut self) -> Vec<Freed> {
        let now = self.begin.elapsed();
        self.targets
            .iter_mut()
            .filter_map(|t| t.release_now(now))
            .collect()
    }
    /// Explicit restore, so that a failure is reported and not only printed.
    pub fn finish(&mut self) -> AppResult<()> {
        let errors: Vec<_> = self
            .targets
            .iter_mut()
            .filter_map(|t| t.restore().err())
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join(" "))
        }
    }
}
