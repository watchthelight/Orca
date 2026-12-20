// <wtl> project: orca | file: crates/players/src/win/raw.rs | author: watchthelight </wtl>
//! The only module of this crate that uses `unsafe`.
//!
//! The Core Audio session API (the per-application volume and mute of the Windows mixer) and the
//! foreground window calls are COM and Win32. The `windows` crate exposes them as `unsafe fn`
//! and offers no Windows Runtime route to them. Everything here is a small safe function over
//! them; no pointer or COM object leaves the module.
//!
//! Only volume and mute can be changed. Route checks read metadata. No audio is captured.
//!
//! One more call starts a player's program with an argument, in a way that hands it none of
//! this process's open files, and asks it to show its window without taking the keyboard.
//! Where a player takes it anyway, its window is put behind the one that had it
//! (`place_behind`, `focus_window`).

mod routes;
pub(super) use routes::web_started;
pub use routes::{Output, Outputs, Transport, render_outputs};

use std::collections::HashMap;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::Mutex;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, CreateProcessW, GetCurrentThreadId, OpenProcess, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, STARTF_USESHOWWINDOW, STARTUPINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SW_MINIMIZE, SW_RESTORE,
    SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetWindowPos, ShowWindow, SwitchToThisWindow,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR};

/// The major version in the executable's fixed version resource, without starting it.
pub(crate) fn file_major(path: &Path) -> Option<u32> {
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
    };
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let file = PCWSTR(wide.as_ptr());
    // SAFETY: the terminated path lives through both calls. The buffer holds the
    // requested byte count and stays alive while we copy the fixed record.
    unsafe {
        let size = GetFileVersionInfoSizeW(file, None);
        if size == 0 || size > 1024 * 1024 {
            return None;
        }
        let mut data = vec![0u32; (size as usize).div_ceil(4)];
        GetFileVersionInfoW(file, None, size, data.as_mut_ptr().cast()).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0;
        if !VerQueryValueW(data.as_ptr().cast(), windows::core::w!("\\"), &mut ptr, &mut len)
            .as_bool()
            || ptr.is_null()
            || (len as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = ptr.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        (info.dwSignature == 0xfeef04bd).then_some(info.dwFileVersionMS >> 16)
    }
}

/// One audio session of a player on the default playback device.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSession {
    pub pid: u32,
    /// Identifies this session instance while it lives.
    pub key: String,
    pub volume: f32,
    pub muted: bool,
    /// The session is streaming right now.
    pub active: bool,
}

/// Keeps COM initialized on this thread for the length of a call.
struct ComScope(bool);

impl ComScope {
    fn enter() -> Self {
        // SAFETY: plain initialization of the calling thread. A thread that already has a
        // different apartment model returns an error, and COM is then usable as it stands.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: pairs the successful CoInitializeEx of `enter` on this same thread.
            unsafe { CoUninitialize() };
        }
    }
}

struct Session {
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    pid: u32,
    key: String,
}

fn exe_name(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed before returning. The buffer and its length are valid for the
    // call, and `size` says how much of it was written.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        let path = String::from_utf16_lossy(&buffer[..size as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_owned)
    }
}

/// Whether a process of this name plays the program's sound. TIDAL 2.48 plays through a helper
/// of its own, `TIDALPlayer.exe`, and has no session under `TIDAL.exe` any more. Found on
/// 2026-12-13, when the mixer listed no session for TIDAL while it played.
pub(super) fn plays_for(program: &str, name: &str) -> bool {
    name.eq_ignore_ascii_case(program)
        || (program.eq_ignore_ascii_case("TIDAL.exe")
            && name.eq_ignore_ascii_case("TIDALPlayer.exe"))
}

/// The sessions on the default playback device that belong to a process that plays this
/// program's sound, for example `Spotify.exe`.
fn sessions_of(program: &str) -> windows::core::Result<Vec<Session>> {
    // SAFETY: every call below is made with COM initialized by the caller's `ComScope`. The
    // interfaces are reference counted by the `windows` crate and released on drop.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let count = list.GetCount()?;
        let mut found = Vec::new();
        let mut names: HashMap<u32, Option<String>> = HashMap::new();
        for index in 0..count {
            let Ok(control) = list.GetSession(index) else { continue };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else { continue };
            let Ok(pid) = control2.GetProcessId() else { continue };
            if pid == 0 {
                continue;
            }
            let name = names.entry(pid).or_insert_with(|| exe_name(pid));
            if !name.as_deref().is_some_and(|n| plays_for(program, n)) {
                continue;
            }
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
            let key = match control2.GetSessionInstanceIdentifier() {
                Ok(text) => {
                    let key = text.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(text.0 as *const c_void));
                    key
                }
                Err(_) => format!("pid-{pid}-{index}"),
            };
            found.push(Session { control: control2, volume, pid, key });
        }
        Ok(found)
    }
}

fn describe(session: &Session) -> windows::core::Result<AudioSession> {
    // SAFETY: the interfaces are live for as long as `session` is.
    unsafe {
        Ok(AudioSession {
            pid: session.pid,
            key: session.key.clone(),
            volume: session.volume.GetMasterVolume()?,
            muted: session.volume.GetMute()?.as_bool(),
            active: session.control.GetState().is_ok_and(|state| state == AudioSessionStateActive),
        })
    }
}

/// Volume and mute of every session of the program.
pub fn audio_sessions(program: &str) -> windows::core::Result<Vec<AudioSession>> {
    let _com = ComScope::enter();
    sessions_of(program)?.iter().map(describe).collect()
}

/// Sets the session volume, 0.0 to 1.0. Returns how many sessions it reached.
pub fn set_volume(program: &str, level: f32) -> windows::core::Result<usize> {
    let _com = ComScope::enter();
    let sessions = sessions_of(program)?;
    for session in &sessions {
        // SAFETY: the interface is live; a null context means no event context.
        unsafe { session.volume.SetMasterVolume(level, std::ptr::null())? };
    }
    Ok(sessions.len())
}

/// Mutes every session of the program. The mute state each session had is put into `previous`
/// the first time it is seen, keyed by session instance. Returns how many sessions it reached.
pub fn mute(program: &str, previous: &mut HashMap<String, bool>) -> windows::core::Result<usize> {
    let _com = ComScope::enter();
    let sessions = sessions_of(program)?;
    for session in &sessions {
        // SAFETY: the interface is live; a null context means no event context.
        unsafe {
            if !previous.contains_key(&session.key) {
                previous.insert(session.key.clone(), session.volume.GetMute()?.as_bool());
            }
            session.volume.SetMute(true, std::ptr::null())?;
        }
    }
    Ok(sessions.len())
}

/// The programs the listener muted through Orca (`hold_mute`). Their sessions stay muted
/// whatever else in this crate takes a mute off: a load's own mute ends, but the listener's
/// does not end with it.
static HELD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Holds the program muted for the listener, or lets it go. Only the bookkeeping: the sessions
/// are muted or unmuted by `set_mute`.
pub fn hold_mute(program: &str, held: bool) {
    let Ok(mut list) = HELD.lock() else { return };
    list.retain(|one| !one.eq_ignore_ascii_case(program));
    if held {
        list.push(program.to_owned());
    }
}

/// Whether the listener holds the program muted.
pub fn mute_held(program: &str) -> bool {
    HELD.lock().is_ok_and(|list| list.iter().any(|one| one.eq_ignore_ascii_case(program)))
}

/// Mutes or unmutes every session of the program, whatever each was. Returns how many sessions
/// it reached.
pub fn set_mute(program: &str, muted: bool) -> windows::core::Result<usize> {
    let _com = ComScope::enter();
    let sessions = sessions_of(program)?;
    for session in &sessions {
        // SAFETY: the interface is live; a null context means no event context.
        unsafe { session.volume.SetMute(muted, std::ptr::null())? };
    }
    Ok(sessions.len())
}

/// Puts back the mute state `mute` recorded, for the sessions that still exist. A program the
/// listener holds muted stays muted.
pub fn restore_mute(program: &str, previous: &HashMap<String, bool>) -> windows::core::Result<()> {
    if mute_held(program) {
        return set_mute(program, true).map(|_| ());
    }
    let _com = ComScope::enter();
    let mut first_error = None;
    for session in sessions_of(program)? {
        if let Some(&was_muted) = previous.get(&session.key) {
            // SAFETY: the interface is live; a null context means no event context.
            if let Err(error) = unsafe { session.volume.SetMute(was_muted, std::ptr::null()) } {
                first_error.get_or_insert(error);
            }
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// Takes the mute off every session of the program. Returns how many sessions it reached. A
/// program the listener holds muted is left as it is, and reached counts none.
pub fn unmute(program: &str) -> windows::core::Result<usize> {
    if mute_held(program) {
        return Ok(0);
    }
    let _com = ComScope::enter();
    let sessions = sessions_of(program)?;
    for session in &sessions {
        // SAFETY: the interface is live; a null context means no event context.
        unsafe { session.volume.SetMute(false, std::ptr::null())? };
    }
    Ok(sessions.len())
}

/// Starts a program with Orca's own arguments and lets it go. The program gets none of this
/// process's handles: a player that kept, say, the pipe a test reads Orca through would hold it
/// open for as long as the player runs. It is asked to show its first window without making
/// it the active one, which a program is free to ignore. Returns the id of the process.
pub fn start_program(path: &Path, arguments: &[String]) -> windows::core::Result<u32> {
    let program: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // The command line names the program again, in quotes, as the convention has it. Each
    // argument is one of Orca's own and holds no quote. One with a space in it, a folder under a
    // user name with a space, is put in quotes.
    let mut line: Vec<u16> = vec![0x22];
    line.extend(path.as_os_str().encode_wide());
    line.push(0x22);
    for argument in arguments {
        if argument.contains('"') {
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG));
        }
        line.push(0x20);
        let quoted = argument.contains(' ');
        if quoted {
            line.push(0x22);
        }
        line.extend(argument.encode_utf16());
        if quoted {
            line.push(0x22);
        }
    }
    line.push(0);
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: SW_SHOWNOACTIVATE.0 as u16,
        ..Default::default()
    };
    let mut started = PROCESS_INFORMATION::default();
    // SAFETY: both strings end in a zero and outlive the call, the command line is writable as
    // the call asks, and the two structures are valid for it. No handle is inherited.
    unsafe {
        CreateProcessW(
            PCWSTR(program.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            PCWSTR::null(),
            &startup,
            &mut started,
        )?;
        // SAFETY: the call succeeded, so both handles are open and belong to this process.
        let _ = CloseHandle(started.hThread);
        let _ = CloseHandle(started.hProcess);
    }
    Ok(started.dwProcessId)
}

/// The window that has the keyboard focus, as a number. Zero when there is none.
pub fn foreground_window() -> isize {
    // SAFETY: takes no arguments and returns a handle value.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Gives the focus to a window, if it still exists. Windows refuses focus changes from a process
/// that is not in the foreground, so this joins the input queue of the thread that has focus for
/// the duration of the call, which is the documented way around that. Returns whether the window
/// has the focus afterwards.
pub fn focus_window(target: isize) -> bool {
    if target == 0 {
        return false;
    }
    let window = HWND(target as *mut c_void);
    // SAFETY: only window handles and thread ids are passed. A stale handle is checked first, and
    // the input queue is detached again whatever happens in between.
    unsafe {
        if !IsWindow(Some(window)).as_bool() {
            return false;
        }
        if GetForegroundWindow() == window {
            return true;
        }
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let current = GetForegroundWindow();
        let holder = GetWindowThreadProcessId(current, None);
        let mine = GetCurrentThreadId();
        let attached =
            holder != 0 && holder != mine && AttachThreadInput(mine, holder, true).as_bool();
        let set = SetForegroundWindow(window).as_bool();
        if !set {
            // Windows refused. This older call asks the shell to switch instead.
            SwitchToThisWindow(window, true);
        }
        if attached {
            let _ = AttachThreadInput(mine, holder, false);
        }
        log::debug!(target: "orca::players", "focus: joined the holder's queue {attached}, set {set}");
        GetForegroundWindow() == window
    }
}

/// Asks Windows to give the focus to a window, without joining anybody's input queue. Windows
/// decides, and does it a moment later when it does. It is the second try where
/// [`focus_window`] did not get through: joining the queue of a program that is busy starting
/// can leave the request waiting on that program.
pub fn ask_focus(target: isize) {
    let window = HWND(target as *mut c_void);
    // SAFETY: only a window handle is passed; a stale one is checked first.
    unsafe {
        if IsWindow(Some(window)).as_bool() {
            let _ = SetForegroundWindow(window);
        }
    }
}

/// A top-level window of the player with a title, on show or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerWindow {
    pub hwnd: isize,
    /// Not hidden. A minimized window is shown in this sense: it has its place on the taskbar.
    pub shown: bool,
    pub minimized: bool,
}

unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the address of the `Vec<isize>` that `player_windows` owns and keeps alive
    // for the whole EnumWindows call, which runs this callback on the calling thread.
    let list = unsafe { &mut *(list.0 as *mut Vec<isize>) };
    list.push(window.0 as isize);
    BOOL(1)
}

/// Whose windows are asked for: every process of a program, or one process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner<'a> {
    /// By the file name of the program.
    Program(&'a str),
    /// By the id of a process Orca started, with the processes that one started: a browser
    /// whose program name other windows share. The browser Orca starts hands over to a
    /// process of its own and ends (Edge 159, 2026-12-15), and the window is that one's.
    Process(u32),
}

/// The ids of `root` and of every process that descends from it, as Windows lists them now. A
/// process keeps the id of the one that started it after that one has ended.
fn process_tree(root: u32) -> Vec<u32> {
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    // SAFETY: the snapshot handle is checked and closed, and the entry is sized as the calls ask.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return vec![root];
        };
        let mut entry =
            PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    let mut tree = vec![root];
    let mut at = 0;
    while at < tree.len() {
        let parent = tree[at];
        for (process, started_by) in &pairs {
            if *started_by == parent && *process != 0 && !tree.contains(process) {
                tree.push(*process);
            }
        }
        at += 1;
    }
    tree
}

fn top_level() -> Vec<isize> {
    let mut all: Vec<isize> = Vec::new();
    // SAFETY: the callback only pushes into `all`, which outlives the call.
    unsafe {
        let _ = EnumWindows(Some(collect_window), LPARAM(&mut all as *mut Vec<isize> as isize));
    }
    all
}

pub(super) fn is_discord(name: &str) -> bool {
    ["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe"]
        .iter()
        .any(|s| name.eq_ignore_ascii_case(s))
}

/// Include owned popups (Call Debug) and the titled main window in the tray.
pub fn discord_windows() -> Vec<(isize, u32)> {
    let mut processes = HashMap::new();
    top_level()
        .into_iter()
        .filter_map(|handle| {
            let window = HWND(handle as *mut c_void);
            let mut pid = 0;
            // SAFETY: a stale window fails lookup. Check ownership before
            // asking anything else, including whether the window has a title.
            unsafe {
                GetWindowThreadProcessId(window, Some(&mut pid));
            }
            if pid == 0
                || !*processes
                    .entry(pid)
                    .or_insert_with(|| exe_name(pid).as_deref().is_some_and(is_discord))
            {
                return None;
            }
            // SAFETY: these calls retain nothing. UI Automation rechecks the PID.
            unsafe { IsWindowVisible(window).as_bool() || GetWindowTextLengthW(window) > 0 }
                .then_some((handle, pid))
        })
        .collect()
}

/// The top-level windows with a title that belong to a process of this program, hidden ones
/// too: a player closed to the notification area keeps its window and hides it.
pub fn player_windows(program: &str) -> Vec<PlayerWindow> {
    windows_of(Owner::Program(program))
}

/// The top-level windows with a title that belong to `owner`, hidden ones too.
pub fn windows_of(owner: Owner<'_>) -> Vec<PlayerWindow> {
    let mut names: HashMap<u32, Option<String>> = HashMap::new();
    let tree = match owner {
        Owner::Process(root) => process_tree(root),
        Owner::Program(_) => Vec::new(),
    };
    let mut found = Vec::new();
    for raw_handle in top_level() {
        let window = HWND(raw_handle as *mut c_void);
        // SAFETY: only window handles are passed. A handle that went stale in between makes the
        // calls fail or answer false, which skips it.
        let (pid, shown, minimized) = unsafe {
            if GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.0.is_null())
                || GetWindowTextLengthW(window) == 0
            {
                continue;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, Some(&mut pid));
            (pid, IsWindowVisible(window).as_bool(), IsIconic(window).as_bool())
        };
        let owned = match owner {
            Owner::Process(_) => tree.contains(&pid),
            Owner::Program(program) => names
                .entry(pid)
                .or_insert_with(|| exe_name(pid))
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(program)),
        };
        if owned {
            found.push(PlayerWindow { hwnd: raw_handle, shown, minimized });
        }
    }
    found
}

/// Puts a window right behind another one in the stacking order. Neither becomes the active
/// window, and neither is moved or resized. Returns whether Windows did it.
pub fn place_behind(target: isize, front: isize) -> bool {
    let (window, front) = (HWND(target as *mut c_void), HWND(front as *mut c_void));
    // SAFETY: only window handles are passed; stale ones are checked first.
    unsafe {
        IsWindow(Some(window)).as_bool()
            && IsWindow(Some(front)).as_bool()
            && SetWindowPos(
                window,
                Some(front),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
            .is_ok()
    }
}

/// Whether the window exists and is up: not hidden and not minimized.
pub fn is_up(target: isize) -> bool {
    let window = HWND(target as *mut c_void);
    // SAFETY: only a window handle is passed; a stale one answers false.
    unsafe {
        IsWindow(Some(window)).as_bool()
            && IsWindowVisible(window).as_bool()
            && !IsIconic(window).as_bool()
    }
}

/// For tests: a top-level window of this process with a title, hidden, one pixel large and
/// off every display.
#[cfg(test)]
pub fn test_window() -> isize {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;
    // SAFETY: a window of a system class, made on the calling thread with constant arguments.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("orca window test"),
            WS_OVERLAPPEDWINDOW,
            -32000,
            -32000,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    };
    window.expect("a window").0 as isize
}

/// For tests: shows a window without making it the active one.
#[cfg(test)]
pub fn show_quietly(target: isize) {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
    // SAFETY: only a window handle is passed.
    unsafe {
        let _ = ShowWindow(HWND(target as *mut c_void), SW_SHOWNOACTIVATE);
    }
}

/// For tests: whether the window is minimized, and then destroys it if asked.
#[cfg(test)]
pub fn is_minimized(target: isize, destroy: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
    let window = HWND(target as *mut c_void);
    // SAFETY: only a window handle is passed, and the window is the test's own.
    unsafe {
        let minimized = IsWindowVisible(window).as_bool() && IsIconic(window).as_bool();
        if destroy {
            let _ = DestroyWindow(window);
        }
        minimized
    }
}

/// Minimizes a window without making any window the active one.
pub fn minimize_quietly(target: isize) {
    let window = HWND(target as *mut c_void);
    // SAFETY: only a window handle is passed; a stale one is checked first.
    unsafe {
        if IsWindow(Some(window)).as_bool() {
            let _ = ShowWindow(window, SW_SHOWMINNOACTIVE);
        }
    }
}

/// Minimizes a window, which hands the focus to the next window in the stacking order.
pub fn minimize_window(target: isize) {
    let window = HWND(target as *mut c_void);
    // SAFETY: only a window handle is passed; a stale one is checked first.
    unsafe {
        if IsWindow(Some(window)).as_bool() {
            let _ = ShowWindow(window, SW_MINIMIZE);
        }
    }
}
