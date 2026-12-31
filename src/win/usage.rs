//! Read-only process counters. Handles request query and wait access only.
use robsturust::{
    bench::Reading,
    metrics::{Sample, Summary},
    plan, AppResult,
};
use std::{
    ffi::OsString,
    io,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::Path,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{
    RemoteDesktop::ProcessIdToSessionId, Threading::GetCurrentProcessId,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, ERROR_NO_MORE_FILES, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
        WAIT_TIMEOUT,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        ProcessStatus::{
            K32GetPerformanceInfo, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION,
            PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
        },
        SystemInformation::{GetTickCount, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{
            GetActiveProcessorCount, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
            WaitForSingleObject, ALL_PROCESSOR_GROUPS, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE,
        },
    },
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the only two constructors check for invalid handles.
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn last() -> String {
    io::Error::last_os_error().to_string()
}

pub fn studios() -> AppResult<Vec<u32>> {
    Ok(studio_tree()?.into_iter().map(|(id, _)| id).collect())
}
pub fn studio_tree() -> AppResult<Vec<(u32, u32)>> {
    let mut session = 0;
    // SAFETY: return value checked before using the current Windows session ID.
    if unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) } == 0 {
        return Err(last());
    }
    // SAFETY: Toolhelp only writes to the initialized PROCESSENTRY32W passed below.
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return Err(last());
        }
        let snap = Owned(h);
        let mut p = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap.0, &mut p);
        let mut ids = vec![];
        while more != 0 {
            let len = p
                .szExeFile
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(p.szExeFile.len());
            if plan::studio_name(Path::new(&OsString::from_wide(&p.szExeFile[..len]))) {
                let mut other = 0;
                if ProcessIdToSessionId(p.th32ProcessID, &mut other) != 0 && other == session {
                    ids.push((p.th32ProcessID, p.th32ParentProcessID));
                }
            }
            more = Process32NextW(snap.0, &mut p);
        }
        if GetLastError() != ERROR_NO_MORE_FILES {
            return Err(last());
        }
        ids.sort_unstable();
        Ok(ids)
    }
}

pub fn memory() -> AppResult<MEMORYSTATUSEX> {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: buffer and length are the same type.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return Err(last());
    }
    Ok(m)
}
/// Kernel memory that must stay in physical RAM.
pub fn nonpaged() -> Option<u64> {
    let mut p = PERFORMANCE_INFORMATION {
        cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };
    // SAFETY: buffer and length are the same type.
    (unsafe { K32GetPerformanceInfo(&mut p, p.cb) } != 0)
        .then(|| p.KernelNonpaged as u64 * p.PageSize as u64)
}
/// Time since the last keyboard or mouse input in this Windows session.
pub fn input_idle() -> Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: initialized structure. Both tick counts wrap in the same way.
    unsafe {
        if GetLastInputInfo(&mut last) == 0 {
            return Duration::ZERO;
        }
        Duration::from_millis(GetTickCount().wrapping_sub(last.dwTime).into())
    }
}
pub fn cpus() -> u32 {
    // SAFETY: valid constant, no pointers.
    unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }
}
fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}
pub struct Process {
    handle: Owned,
    pid: u32,
}
impl Process {
    pub fn studio(pid: u32) -> AppResult<Self> {
        let p = Self::open(pid)?;
        let mut name = vec![0u16; 32768];
        let mut n = name.len() as u32;
        // SAFETY: writable buffer with n UTF-16 units and a live query handle.
        if unsafe { QueryFullProcessImageNameW(p.handle.0, 0, name.as_mut_ptr(), &mut n) } == 0 {
            return Err(last());
        }
        if !plan::studio_name(Path::new(&OsString::from_wide(&name[..n as usize]))) {
            return Err("PID itu bukan Roblox Studio.".into());
        }
        Ok(p)
    }
    fn open(pid: u32) -> AppResult<Self> {
        // SAFETY: only process query and synchronization rights are requested.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            )
        };
        if handle.is_null() {
            return Err(format!("PID {pid} tidak bisa dibaca. {}", last()));
        }
        Ok(Self {
            handle: Owned(handle),
            pid,
        })
    }
    pub fn running(&self) -> bool {
        // SAFETY: the process handle is owned here and supports waiting.
        unsafe { WaitForSingleObject(self.handle.0, 0) == WAIT_TIMEOUT }
    }
    pub fn read(&self) -> AppResult<Sample> {
        Ok(self.reading(false)?.usage)
    }
    pub fn reading(&self, detailed: bool) -> AppResult<Reading> {
        if !self.running() {
            return Err("Proses Studio berakhir atau berpindah saat update. Jalankan ulang setelah update selesai.".into());
        }
        let h = self.handle.0;
        let mut times = [FILETIME::default(); 4];
        let mut m = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        // A sentinel ensures an older Windows version that only fills the
        // EX prefix never turns an unknown private working set into zero.
        let mut extended = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            PrivateWorkingSetSize: usize::MAX,
            ..Default::default()
        };
        let mut private_resident = None;
        let mut fg = 0;
        // SAFETY: times has four distinct entries. The EX struct is accepted when cb is its size.
        unsafe {
            if GetProcessTimes(
                h,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            ) == 0
            {
                return Err(last());
            }
            if detailed
                && K32GetProcessMemoryInfo(h, (&raw mut extended).cast(), extended.cb) != 0
                && extended.cb as usize == size_of::<PROCESS_MEMORY_COUNTERS_EX2>()
                && extended.PrivateWorkingSetSize <= extended.WorkingSetSize
                && extended.PrivateWorkingSetSize > 0
            {
                private_resident = Some(extended.PrivateWorkingSetSize as u64);
                m.WorkingSetSize = extended.WorkingSetSize;
                m.PrivateUsage = extended.PrivateUsage;
                m.PageFaultCount = extended.PageFaultCount;
            } else if K32GetProcessMemoryInfo(h, (&raw mut m).cast(), m.cb) == 0 {
                return Err(last());
            }
            GetWindowThreadProcessId(GetForegroundWindow(), &mut fg);
        }
        Ok(Reading {
            private_resident,
            faults: m.PageFaultCount,
            usage: Sample {
                cpu_ticks: ticks(times[2]) + ticks(times[3]),
                working_bytes: m.WorkingSetSize as u64,
                private_bytes: m.PrivateUsage as u64,
                available_bytes: memory()?.ullAvailPhys,
                foreground: fg == self.pid,
            },
        })
    }
    pub fn measure(&self, seconds: u32) -> AppResult<Summary> {
        let mut points = Vec::with_capacity(seconds as usize + 1);
        let begin = Instant::now();
        points.push(self.read()?);
        for i in 1..=seconds {
            thread::sleep(Duration::from_secs(i.into()).saturating_sub(begin.elapsed()));
            points.push(self.read()?);
        }
        let elapsed = begin.elapsed().as_secs_f64();
        if elapsed > seconds as f64 + 2.0 {
            return Err("Sampel terputus. Ulangi tanpa sleep atau hibernasi Windows.".into());
        }
        Summary::calculate(&points, elapsed, cpus())
    }
}

pub fn system_times() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    // GetSystemTimes only observes the current processor group beyond 64 CPUs.
    if cpus() > 64 {
        return None;
    }
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: three distinct FILETIME output buffers live through the call.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    Some((ticks(idle), ticks(kernel).checked_add(ticks(user))?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_current_process_counters_without_write_access() {
        let pid = std::process::id();
        let p = Process::open(pid).unwrap();
        let x = p.read().unwrap();
        assert!(x.working_bytes > 0 && x.private_bytes > 0 && cpus() > 0);
        assert!(Process::studio(pid).is_err());
        assert!(!studios().unwrap().contains(&pid));
    }
}
