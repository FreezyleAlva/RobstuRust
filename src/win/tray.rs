//! Notification area icon. One hidden window, one timer and no console.
//! Every switch lives in its menu, and quitting restores all policies.
use super::{control, policy::Freed, startup, usage, watch::Watch};
use robsturust::{cli::Options, priority::kernel_is_heavy, AppResult};
use std::{
    cell::RefCell,
    env, fs, io,
    mem::size_of,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, SetHandleInformation, ERROR_ALREADY_EXISTS,
            HANDLE_FLAG_INHERIT, HWND, LPARAM, LRESULT, POINT, WPARAM,
        },
        System::{
            Console::{GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE},
            LibraryLoader::GetModuleHandleW,
            Threading::{
                CreateMutexW, OpenProcess, WaitForSingleObject, CREATE_NEW_PROCESS_GROUP,
                CREATE_NO_WINDOW, PROCESS_SYNCHRONIZE,
            },
        },
        UI::{
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP,
                NIIF_INFO, NIIF_NOSOUND, NIIF_RESPECT_QUIET_TIME, NIIF_WARNING, NIM_ADD,
                NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICONDATAW,
                NOTIFYICON_VERSION_4,
            },
            WindowsAndMessaging::*,
        },
    },
};

const CLASS: PCWSTR = w!("RobstuRust.Tray");
const TITLE: &str = concat!("RobstuRust ", env!("CARGO_PKG_VERSION"));
const EVENT: u32 = WM_APP + 1;
const HELLO: u32 = WM_APP + 2;
/// NIN_SELECT with the keyboard flag. windows-sys does not export it.
const KEY_SELECT: u32 = NIN_SELECT | 1;
const ACTIVE: usize = 1;
const RELEASE: usize = 2;
const LOGIN: usize = 3;
const QUIT: usize = 4;
const LOCK_RETRY: Duration = Duration::from_secs(5);
const KERNEL_CHECK: Duration = Duration::from_secs(300);
static ON: &[u8] = include_bytes!("../../assets/tray-on.png");
static OFF: &[u8] = include_bytes!("../../assets/tray-off.png");

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn copy(text: &str, to: &mut [u16]) {
    let last = to.len() - 1;
    let mut n = 0;
    for unit in text.encode_utf16().take(last) {
        to[n] = unit;
        n += 1;
    }
    to[n] = 0;
}
fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / f64::from(1 << 30))
}

/// Dropping order matters. The watch restores policies before the lock opens.
struct Running {
    watch: Watch,
    _guard: control::Guard,
}
struct State {
    window: HWND,
    options: Options,
    running: Option<Running>,
    active: bool,
    icons: [HICON; 2],
    tip: String,
    released: u64,
    told: bool,
    warned: bool,
    locked: Option<Instant>,
    kernel: Option<Instant>,
}
thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}
/// Windows can deliver a message while another one is handled. Skip it then.
fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}
fn act(f: impl FnOnce(&mut State)) {
    let _ = with(f);
}

impl State {
    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            ..Default::default()
        }
    }
    fn summary(&self) -> String {
        if !self.active {
            return "Paused".into();
        }
        match &self.running {
            None if self.locked.is_none() => "Starting".into(),
            None => "Waiting for another Boost session to end".into(),
            Some(r) => match r.watch.len() {
                0 => "Waiting for Studio".into(),
                n => format!("{n} Studio, using {} of RAM", gb(r.watch.resident())),
            },
        }
    }
    fn show(&mut self, first: bool) {
        let tip = format!("RobstuRust\n{}", self.summary());
        if !first && tip == self.tip {
            return;
        }
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = EVENT;
        d.hIcon = self.icons[usize::from(!self.active)];
        copy(&tip, &mut d.szTip);
        // SAFETY: the structure is fully initialized and outlives each call.
        unsafe {
            if first {
                // Explorer may still be starting at sign-in. TaskbarCreated retries.
                Shell_NotifyIconW(NIM_ADD, &d);
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &d);
            } else {
                Shell_NotifyIconW(NIM_MODIFY, &d);
            }
        }
        self.tip = tip;
    }
    fn say(&self, title: &str, text: &str, warning: bool) {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags =
            NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME | if warning { NIIF_WARNING } else { NIIF_INFO };
        copy(title, &mut d.szInfoTitle);
        copy(text, &mut d.szInfo);
        // SAFETY: same as above. Windows copies the text.
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }
    fn count(&mut self, freed: &[Freed]) -> u64 {
        let sum = freed
            .iter()
            .map(|f| f.before.saturating_sub(f.after))
            .sum::<u64>();
        self.released += sum;
        sum
    }
    fn step(&mut self) {
        if self.active
            && self.running.is_none()
            && self.locked.is_none_or(|t| t.elapsed() >= LOCK_RETRY)
        {
            self.locked = Some(Instant::now());
            self.running = control::lock().ok().map(|guard| Running {
                watch: Watch::new(&self.options),
                _guard: guard,
            });
        }
        let result = self.running.as_mut().map(|r| r.watch.tick());
        match result {
            Some(Ok(freed)) if !freed.is_empty() => {
                let sum = self.count(&freed);
                if !self.told {
                    self.told = true;
                    self.say(
                        &format!("{} released from Studio", gb(sum)),
                        "Studio loads back only what it needs. This message appears once.",
                        false,
                    );
                }
            }
            Some(Err(e)) => eprintln!("{e}"),
            _ => {}
        }
        if self.kernel.is_none_or(|t| t.elapsed() >= KERNEL_CHECK) {
            self.kernel = Some(Instant::now());
            self.check_kernel();
        }
        self.show(false);
    }
    fn check_kernel(&mut self) {
        let (Some(kernel), Ok(ram)) = (usage::nonpaged(), usage::memory()) else {
            return;
        };
        if !self.warned && kernel_is_heavy(kernel, ram.ullTotalPhys) {
            self.warned = true;
            self.say(
                &format!("Windows itself is using {}", gb(kernel)),
                "This is kernel memory, not Studio, and only a restart frees it. Save your work, then choose Restart.",
                true,
            );
        }
    }
    fn toggle(&mut self) {
        self.active = !self.active;
        self.locked = None;
        if !self.active {
            self.stop();
        }
        self.step();
    }
    fn stop(&mut self) {
        if let Some(mut r) = self.running.take() {
            if let Err(e) = r.watch.finish() {
                eprintln!("{e}");
            }
        }
    }
    fn release(&mut self) {
        let freed = self
            .running
            .as_mut()
            .map(|r| r.watch.release_now())
            .unwrap_or_default();
        if freed.is_empty() {
            self.say("Nothing to release", "No Studio is open right now.", false);
        } else {
            let sum = self.count(&freed);
            self.told = true;
            self.say(
                &format!("{} released from Studio", gb(sum)),
                "Studio loads back only what it needs.",
                false,
            );
        }
        self.show(false);
    }
    fn login(&mut self) {
        let result = startup::set(!startup::enabled());
        if let Err(e) = result {
            self.say("Windows startup was not changed", &e, true);
        }
    }
}

fn menu(window: HWND) {
    let Some((active, studios, lines)) = with(|s| {
        let studios = s.running.as_ref().map_or(0, |r| r.watch.len());
        let mut lines = vec![TITLE.to_owned(), s.summary()];
        if s.released > 0 {
            lines.push(format!("Released so far: {}", gb(s.released)));
        }
        (s.active, studios, lines)
    }) else {
        return;
    };
    let check = |on| if on { MF_CHECKED } else { MF_UNCHECKED };
    let allow = |on| if on { MF_ENABLED } else { MF_GRAYED };
    // SAFETY: the menu is created, shown and destroyed on this thread. No state
    // is borrowed while Windows runs the menu loop, so the timer keeps working.
    let choice = unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let add = |flags, id, text: &str| {
            AppendMenuW(menu, MF_STRING | flags, id, wide(text).as_ptr());
        };
        let line = || {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        };
        for text in &lines {
            add(MF_GRAYED, 0, text);
        }
        line();
        add(check(active), ACTIVE, "Active");
        add(allow(studios > 0), RELEASE, "Release RAM now");
        line();
        add(
            check(startup::enabled()) | allow(startup::available()),
            LOGIN,
            "Always on (start with Windows)",
        );
        line();
        add(MF_ENABLED, QUIT, "Quit");
        let mut at = POINT::default();
        GetCursorPos(&mut at);
        // Without the foreground, a click elsewhere would not close the menu.
        SetForegroundWindow(window);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            at.x,
            at.y,
            0,
            window,
            null(),
        );
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        choice as usize
    };
    match choice {
        ACTIVE => act(State::toggle),
        RELEASE => act(State::release),
        LOGIN => act(State::login),
        // SAFETY: our own window, on its own thread, with no state borrowed.
        QUIT => unsafe {
            DestroyWindow(window);
        },
        _ => {}
    }
}

fn close() {
    let state = STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    if let Some(mut s) = state {
        s.stop();
        // SAFETY: removes the icon that this window added and frees its handles.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &s.data());
            for icon in s.icons {
                DestroyIcon(icon);
            }
        }
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_TIMER => act(State::step),
        EVENT => {
            if matches!(
                (l as u32) & 0xffff,
                WM_CONTEXTMENU | NIN_SELECT | KEY_SELECT
            ) {
                menu(window);
            }
        }
        HELLO => act(|s| s.say("RobstuRust is already on", &s.summary(), false)),
        WM_CLOSE => {
            DestroyWindow(window);
        }
        WM_ENDSESSION if w != 0 => close(),
        WM_DESTROY => {
            close();
            PostQuitMessage(0);
        }
        // Explorer restarted, so the icon has to be added again.
        m if m >= 0xC000 && m == RegisterWindowMessageW(w!("TaskbarCreated")) => {
            act(|s| s.show(true))
        }
        _ => return DefWindowProcW(window, message, w, l),
    }
    0
}

fn icon(png: &[u8]) -> AppResult<HICON> {
    // SAFETY: Windows accepts PNG icon images and copies the static buffer.
    let icon = unsafe {
        CreateIconFromResourceEx(
            png.as_ptr(),
            png.len() as u32,
            1,
            0x0003_0000,
            0,
            0,
            LR_DEFAULTCOLOR,
        )
    };
    if icon.is_null() {
        Err(format!(
            "Ikon gagal dimuat ({}).",
            io::Error::last_os_error()
        ))
    } else {
        Ok(icon)
    }
}

/// Runs in the background copy until Quit, `stop` or sign-out.
pub fn run(options: Options) -> AppResult<()> {
    // SAFETY: standard window setup on one thread. The mutex lives until exit.
    unsafe {
        let single = CreateMutexW(null(), 0, w!("Local\\RobstuRust.Tray"));
        if single.is_null() {
            return Err(io::Error::last_os_error().to_string());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(single);
            return Ok(());
        }
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        // A normal hidden window. Message-only windows miss TaskbarCreated.
        let window = CreateWindowExW(
            0,
            CLASS,
            wide(TITLE).as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return Err(io::Error::last_os_error().to_string());
        }
        let mut state = State {
            window,
            options,
            running: None,
            active: true,
            icons: [icon(ON)?, icon(OFF)?],
            tip: String::new(),
            released: 0,
            told: false,
            warned: false,
            locked: None,
            kernel: None,
        };
        state.show(true);
        state.say(
            "RobstuRust is on",
            "Studio RAM is released automatically. Click the icon to pause it, keep it always on or quit.",
            false,
        );
        STATE.with(|s| *s.borrow_mut() = Some(state));
        if SetTimer(window, 1, 1000, None) == 0 {
            DestroyWindow(window);
            return Err("Timer Windows tidak tersedia.".into());
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        CloseHandle(single);
    }
    Ok(())
}

fn find() -> Option<HWND> {
    // SAFETY: constant class name, no window title filter.
    let window = unsafe { FindWindowW(CLASS, null()) };
    (!window.is_null()).then_some(window)
}
fn title(window: HWND) -> String {
    let mut text = [0u16; 64];
    // SAFETY: the buffer length is passed in full.
    let n = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}
fn wait(mut ready: impl FnMut() -> bool) -> bool {
    for _ in 0..60 {
        if ready() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    false
}
/// Closes a running icon and waits for its process, which frees its files.
fn end(window: HWND) -> AppResult<()> {
    let mut pid = 0;
    // SAFETY: only synchronization is requested for the process that owns our class.
    let gone = unsafe {
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        PostMessageW(window, WM_CLOSE, 0, 0);
        if process.is_null() {
            wait(|| find().is_none())
        } else {
            let done = WaitForSingleObject(process, 6000) == 0;
            CloseHandle(process);
            done
        }
    };
    if gone {
        Ok(())
    } else {
        Err("RobstuRust di pojok taskbar belum menutup. Klik ikonnya, lalu Quit.".into())
    }
}

/// npx keeps its files in a cache that can disappear, so the icon runs from a
/// stable copy. Identical files are left alone.
fn install(from: &Path, home: &Path) -> AppResult<PathBuf> {
    let folder = from.parent().ok_or("Folder program tidak valid.")?;
    let main = home.join(startup::MAIN);
    if folder == home {
        return Ok(from.to_owned());
    }
    fs::create_dir_all(home)
        .map_err(|e| format!("Folder {} gagal dibuat ({e}).", home.display()))?;
    for (source, target) in [
        (from.to_owned(), main.clone()),
        (folder.join(startup::LAUNCHER), home.join(startup::LAUNCHER)),
    ] {
        let Ok(bytes) = fs::read(&source) else {
            continue;
        };
        if fs::read(&target).is_ok_and(|old| old == bytes) {
            continue;
        }
        if !wait(|| fs::write(&target, &bytes).is_ok()) {
            return Err(format!(
                "{} sedang dipakai. Jalankan stop dulu.",
                target.display()
            ));
        }
    }
    if main.is_file() {
        Ok(main)
    } else {
        Err("Salinan program tidak lengkap.".into())
    }
}

/// A piped terminal waits until every copy of its pipe is closed. The icon runs
/// for hours, so it must not inherit the streams of this short process.
fn keep_streams() {
    for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: only clears the inheritance flag. Invalid handles are refused.
        unsafe {
            SetHandleInformation(GetStdHandle(id), HANDLE_FLAG_INHERIT, 0);
        }
    }
}

pub fn start(always: bool) -> AppResult<()> {
    let already = match find() {
        Some(window) if title(window) == TITLE => {
            // SAFETY: a private message without pointers.
            unsafe {
                PostMessageW(window, HELLO, 0, 0);
            }
            true
        }
        Some(window) => {
            end(window)?;
            false
        }
        None => false,
    };
    if already {
        println!("RobstuRust sudah aktif. Cari ikonnya di pojok kanan taskbar.");
    } else {
        launch()?;
        println!("RobstuRust aktif di pojok kanan taskbar. Terminal ini boleh ditutup.");
        println!("RAM Studio dilepas otomatis. Klik ikonnya untuk jeda atau keluar.");
    }
    if always {
        startup::set(true)?;
        println!("RobstuRust juga akan menyala setiap kali Anda masuk Windows.");
    }
    Ok(())
}
fn launch() -> AppResult<()> {
    let here = env::current_exe().map_err(|e| e.to_string())?;
    let home = startup::home()?;
    let exe = install(&here, &home)?;
    keep_streams();
    Command::new(exe)
        .arg("tray")
        .current_dir(&home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map_err(|e| format!("Ikon gagal dijalankan ({e})."))?;
    if wait(|| find().is_some()) {
        Ok(())
    } else {
        Err("Ikon tidak muncul. Coba jalankan boost untuk melihat pesannya.".into())
    }
}
pub fn stop() -> AppResult<()> {
    match find() {
        Some(window) => {
            end(window)?;
            println!("RobstuRust dimatikan.");
        }
        None => println!("RobstuRust memang tidak aktif."),
    }
    Ok(())
}
