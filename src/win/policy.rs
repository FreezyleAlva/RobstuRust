//! Windows policy adapter. One lease per setting, tied to an authenticated
//! HANDLE. Existing non-default policies and external changes take precedence.
use super::trust::Installation;
use robsturust::{
    bench::Applied,
    metrics::mib,
    priority::{Change, Gate, Lease, Release, Request, View, Windows},
    AppResult,
};
use std::{
    ffi::OsString, fs, io, mem::size_of, os::windows::ffi::OsStringExt, path::Path, time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT},
    System::{
        ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::*,
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    Power(u32, u32),
    Memory(u32),
}

impl Setting {
    fn read(self, h: HANDLE) -> AppResult<Self> {
        // SAFETY: the enum tag selects both the exact buffer type and the
        // associated PROCESS_INFORMATION_CLASS. Both buffers are initialized.
        unsafe {
            match self {
                Self::Power(..) => {
                    let mut v = PROCESS_POWER_THROTTLING_STATE {
                        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                        ..Default::default()
                    };
                    if GetProcessInformation(
                        h,
                        ProcessPowerThrottling,
                        (&raw mut v).cast(),
                        size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                    ) != 0
                        && v.Version == PROCESS_POWER_THROTTLING_CURRENT_VERSION
                    {
                        return Ok(Self::Power(v.ControlMask, v.StateMask));
                    }
                }
                Self::Memory(_) => {
                    let mut v = MEMORY_PRIORITY_INFORMATION::default();
                    if GetProcessInformation(
                        h,
                        ProcessMemoryPriority,
                        (&raw mut v).cast(),
                        size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
                    ) != 0
                    {
                        return Ok(Self::Memory(v.MemoryPriority));
                    }
                }
            }
        }
        Err(io::Error::last_os_error().to_string())
    }
    fn write(self, h: HANDLE) -> AppResult<()> {
        // SAFETY: each value is stack allocated for this synchronous call.
        let ok = unsafe {
            match self {
                Self::Power(control, state) => {
                    let v = PROCESS_POWER_THROTTLING_STATE {
                        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                        ControlMask: control,
                        StateMask: state,
                    };
                    SetProcessInformation(
                        h,
                        ProcessPowerThrottling,
                        (&raw const v).cast(),
                        size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                    )
                }
                Self::Memory(value) => {
                    let v = MEMORY_PRIORITY_INFORMATION {
                        MemoryPriority: value,
                    };
                    SetProcessInformation(
                        h,
                        ProcessMemoryPriority,
                        (&raw const v).cast(),
                        size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
                    )
                }
            }
        };
        if ok == 0 {
            Err(io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    }
}
fn change(
    h: HANDLE,
    pid: u32,
    lease: &mut Lease,
    normal: Setting,
    wanted: Setting,
    apply: bool,
) -> AppResult<()> {
    if *lease == Lease::Retired || (*lease == Lease::Free && !apply) {
        return Ok(());
    }
    let label = match normal {
        Setting::Power(..) => "QoS",
        Setting::Memory(_) => "prioritas memori",
    };
    let current = match normal.read(h) {
        Ok(value) => value,
        Err(e) if *lease == Lease::Free => {
            *lease = Lease::Retired;
            eprintln!("PID {pid} | {label} tidak tersedia, dilewati ({e}).");
            return Ok(());
        }
        Err(e) => return Err(format!("PID {pid} | Gagal memeriksa {label} ({e}).")),
    };
    match lease.decide(current, normal, wanted, apply) {
        Change::Apply => {
            if let Err(e) = wanted.write(h) {
                *lease = Lease::Retired;
                eprintln!("PID {pid} | Windows menolak {label}, dilewati ({e}).");
                return Ok(());
            }
            *lease = Lease::Owned;
            if wanted.read(h)? != wanted {
                return Err(format!("PID {pid} | {label} belum terkonfirmasi."));
            }
            println!("PID {pid} | {label} latar aktif.");
        }
        Change::Restore => {
            normal
                .write(h)
                .map_err(|e| format!("PID {pid} | Gagal memulihkan {label} ({e})."))?;
            if normal.read(h)? != normal {
                return Err(format!(
                    "PID {pid} | Pemulihan {label} belum terkonfirmasi."
                ));
            }
            *lease = Lease::Free;
            println!("PID {pid} | {label} kembali ke awal.");
        }
        Change::Retire => {
            *lease = Lease::Retired;
            println!("PID {pid} | Lewati {label} karena sudah diatur program lain.");
        }
        Change::Leave => {}
    }
    Ok(())
}
/// Resident bytes around one release.
#[derive(Clone, Copy, Debug)]
pub struct Freed {
    pub before: u64,
    pub after: u64,
}
pub struct Target {
    handle: HANDLE,
    pub pid: u32,
    gate: Gate,
    cpu: Lease,
    memory: Lease,
    timers: bool,
    release: Option<Release>,
}
impl Target {
    pub fn acquire(pid: u32, app: &Installation, timers: bool, release: bool) -> AppResult<Self> {
        // SAFETY: set-information covers scheduling and set-quota covers the RAM release only.
        // Validate the exact process path through the same handle before any change.
        let h = unsafe {
            OpenProcess(
                PROCESS_SET_INFORMATION
                    | PROCESS_QUERY_LIMITED_INFORMATION
                    | PROCESS_SYNCHRONIZE
                    | if release { PROCESS_SET_QUOTA } else { 0 },
                0,
                pid,
            )
        };
        if h.is_null() {
            return Err(format!("Windows tidak memberi izin penjadwalan PID {pid}. Gunakan trace untuk pemeriksaan baca saja."));
        }
        let target = Self {
            handle: h,
            pid,
            gate: Gate::default(),
            cpu: Lease::Free,
            memory: Lease::Free,
            timers,
            release: release.then(Release::default),
        };
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        // SAFETY: buffer has len writable UTF-16 elements.
        if unsafe { QueryFullProcessImageNameW(h, 0, buffer.as_mut_ptr(), &mut len) } == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        let observed = OsString::from_wide(&buffer[..len as usize]);
        let full = fs::canonicalize(Path::new(&observed)).map_err(|e| e.to_string())?;
        if full != app.path {
            return Err(format!(
                "PID {pid} berasal dari instalasi berbeda. Gunakan satu versi Studio."
            ));
        }
        Ok(target)
    }
    pub fn running(&self) -> bool {
        // SAFETY: held process handle has synchronization rights.
        unsafe { WaitForSingleObject(self.handle, 0) == WAIT_TIMEOUT }
    }
    pub fn resident(&self) -> Option<u64> {
        let mut m = PROCESS_MEMORY_COUNTERS {
            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        // SAFETY: held query handle and an initialized buffer of the stated size.
        (unsafe { K32GetProcessMemoryInfo(self.handle, &mut m, m.cb) } != 0)
            .then_some(m.WorkingSetSize as u64)
    }
    /// Moves resident pages to Windows memory management. Nothing is discarded:
    /// changed pages are compressed or paged out, and return when they are used.
    fn empty(&mut self) -> Option<Freed> {
        let before = self.resident()?;
        // SAFETY: the authenticated handle carries set-quota and query rights.
        if unsafe { K32EmptyWorkingSet(self.handle) } == 0 {
            eprintln!(
                "PID {} | RAM tidak bisa dilepas, dilewati ({}).",
                self.pid,
                io::Error::last_os_error()
            );
            self.release = None;
            return None;
        }
        let after = self.resident()?;
        println!(
            "PID {} | RAM fisik dilepas, {:.0} MiB menjadi {:.0} MiB.",
            self.pid,
            mib(before),
            mib(after)
        );
        Some(Freed { before, after })
    }
    /// Automatic release. Returns the sizes only when one happened.
    pub fn release_when_due(
        &mut self,
        now: Duration,
        minimized: bool,
        behind: bool,
        idle: Duration,
    ) -> Option<Freed> {
        if self.release.is_none() || !self.running() {
            return None;
        }
        let resident = self.resident()?;
        self.release
            .as_mut()?
            .due(View {
                now,
                minimized,
                behind,
                idle,
                resident,
            })
            .then(|| self.empty())
            .flatten()
    }
    /// Release that the user asked for, whatever the current size.
    pub fn release_now(&mut self, now: Duration) -> Option<Freed> {
        if !self.running() {
            return None;
        }
        self.release.as_mut()?.done(now);
        self.empty()
    }
    fn update(&mut self, request: Request) -> AppResult<()> {
        if !self.running() {
            return Ok(());
        }
        let mask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            | if self.timers {
                PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION
            } else {
                0
            };
        let cpu = change(
            self.handle,
            self.pid,
            &mut self.cpu,
            Setting::Power(0, 0),
            Setting::Power(mask, mask),
            request.cpu,
        );
        // Always attempt to restore BOTH settings, even if one operation fails.
        let memory = change(
            self.handle,
            self.pid,
            &mut self.memory,
            Setting::Memory(MEMORY_PRIORITY_NORMAL),
            Setting::Memory(MEMORY_PRIORITY_BELOW_NORMAL),
            request.memory && cpu.is_ok(),
        );
        cpu.and(memory)
    }
    pub fn tick(
        &mut self,
        time: Duration,
        w: Windows,
        fg: u32,
        pressure: bool,
        enabled: bool,
    ) -> AppResult<bool> {
        let request = self.gate.evaluate(time, w, fg, self.pid, pressure);
        let request = if enabled { request } else { Request::default() };
        self.update(request)?;
        Ok(request.cpu)
    }
    pub fn restore(&mut self) -> AppResult<()> {
        self.update(Request::default())
    }
    pub fn record(&self, total: &mut Applied) {
        total.eco_qos += usize::from(self.cpu == Lease::Owned);
        total.timer_policy += usize::from(self.cpu == Lease::Owned && self.timers);
        total.memory_priority += usize::from(self.memory == Lease::Owned);
    }
}
impl Drop for Target {
    fn drop(&mut self) {
        if let Err(e) = self.restore() {
            eprintln!("{e} Simpan pekerjaan dan buka ulang proses itu jika perlu.");
        }
        // SAFETY: only this Target owns the validated OpenProcess handle.
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_memory_policy_without_modifying_it() {
        let h = unsafe { GetCurrentProcess() };
        assert!(matches!(
            Setting::Memory(0).read(h),
            Ok(Setting::Memory(1..=5))
        ));
    }
}
