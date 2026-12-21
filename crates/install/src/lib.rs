// <wtl> project: orca | file: crates/install/src/lib.rs | author: watchthelight </wtl>
//! The named installer moves at startup. Installing from the first page copies
//! the running program and keeps the original portable download.
#![cfg(windows)]

mod native;
#[cfg(test)]
mod tests;

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use windows_registry::{CURRENT_USER, Key};

const SETUP: &str = "Orca-Install.exe";
const UNINSTALL: &str = "--uninstall";
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Orca";
const LINK: &str = "Orca.lnk";
const OTHER_LINK: &str = "Orca (current user).lnk";
/// The version of an older install this one replaced, kept until the program says so once.
const REPLACED: &str = "ReplacedVersion";
/// The program's data folder, under the local data folder. The installer never touches it.
const DATA_FOLDER: &str = "org.watchthelight.orca";
const SCHEME: &str = r"Software\Classes\orca";
const ALREADY: &str = "Orca is already installed or its shortcut is in use. Check Installed apps before installing again.";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Install<'a> {
    local: PathBuf,
    menu: PathBuf,
    program: PathBuf,
    shortcut: PathBuf,
    user: &'a Key,
}

/// Runs the uninstaller of an older install, silently: its path and the folder it sits in.
type Legacy<'f> = &'f dyn Fn(&Path, &Path) -> io::Result<()>;

/// Only the named installer may consume its download or replace an older install.
enum Placement<'a> {
    Portable,
    Installer { replaced: Option<&'a str> },
}

/// What the Installed apps entry named Orca says about who put it there.
enum Entry {
    /// There is none.
    Absent,
    /// This program's own, for the version it says.
    Ours(Option<String>),
    /// An older Orca installed by an NSIS setup: its uninstaller, its folder and its version.
    Nsis { uninstaller: PathBuf, dir: PathBuf, version: Option<String> },
    /// Something else: left alone.
    Other,
}

/// A version of up to three numbers, as `0.1.0` or `2.5.6`; what follows them is ignored.
fn version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().split('.').map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u64>().ok()
    });
    let major = parts.next()??;
    Some((major, parts.next().flatten().unwrap_or(0), parts.next().flatten().unwrap_or(0)))
}

/// Whether `found` is a later version than this program. What is not a version is not later.
fn newer(found: Option<&str>) -> bool {
    match (found.and_then(version), version(env!("CARGO_PKG_VERSION"))) {
        (Some(found), Some(own)) => found > own,
        _ => false,
    }
}

fn newer_message(found: Option<&str>) -> String {
    format!(
        "A newer version of Orca ({}) is installed. This installer is version {} and leaves it alone.",
        found.unwrap_or("unknown"),
        env!("CARGO_PKG_VERSION")
    )
}

/// Removes a file that something else may hold open for a moment (a scanner reading a link
/// that was just written): a few tries over half a second, then it is left and said.
fn remove_soon(path: &Path) {
    for attempt in 0..10 {
        match fs::remove_file(path) {
            Ok(()) => return,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) if attempt == 9 => {
                eprintln!("orca install: could not remove {}: {error}", path.display());
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Whether a path lies in a folder, whichever form each is written in: a short `RUNNER~1`
/// form and the long name are the same folder.
fn inside(path: &Path, dir: &Path) -> bool {
    if path.starts_with(dir) {
        return true;
    }
    match (fs::canonicalize(path), fs::canonicalize(dir)) {
        (Ok(path), Ok(dir)) => path.starts_with(dir),
        _ => false,
    }
}

/// The uninstaller an NSIS entry names: `"C:\...\uninstall.exe"`, quoted or not.
fn nsis_uninstaller(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let path = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => command,
    };
    let path = PathBuf::from(path);
    path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("uninstall.exe")).then_some(path)
}

impl<'a> Install<'a> {
    fn new(local: &Path, menu: &Path, user: &'a Key) -> Self {
        // An older machine-wide install can own the plain Start menu name.
        // Remember the choice so removing that copy later cannot change our target.
        let alternate = user
            .open(ENTRY)
            .and_then(|key| key.get_u32("AlternateShortcut"))
            .map(|value| value == 1)
            .unwrap_or_else(|_| menu.join(LINK).exists());
        Self {
            local: local.to_path_buf(),
            menu: menu.to_path_buf(),
            program: local.join(r"Programs\Orca\Orca.exe"),
            shortcut: menu.join(if alternate { OTHER_LINK } else { LINK }),
            user,
        }
    }

    fn owns_entry(&self) -> bool {
        self.user
            .open(ENTRY)
            .and_then(|key| key.get_string("UninstallString"))
            .is_ok_and(|value| value == uninstall_command(&self.program))
    }

    fn register(&self, dir: &Path, replaced: Option<&str>) -> Result<()> {
        let entry = self.user.create(ENTRY)?;
        entry.set_string("UninstallString", uninstall_command(&self.program))?;
        entry.set_string("DisplayIcon", format!("\"{}\",0", self.program.display()))?;
        entry.set_string("InstallLocation", dir.to_string_lossy())?;
        entry.set_string("Publisher", "watchthelight")?;
        entry.set_string("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
        entry.set_u32("NoModify", 1)?;
        entry.set_u32("NoRepair", 1)?;
        let alternate = self.shortcut.ends_with(OTHER_LINK);
        entry.set_u32("AlternateShortcut", u32::from(alternate))?;
        entry.set_string("DisplayName", if alternate { "Orca (current user)" } else { "Orca" })?;
        if let Some(version) = replaced {
            entry.set_string(REPLACED, version)?;
        }
        Ok(())
    }

    /// Who the Installed apps entry belongs to.
    fn entry(&self) -> Entry {
        let Ok(key) = self.user.open(ENTRY) else { return Entry::Absent };
        let version = key.get_string("DisplayVersion").ok();
        let Ok(command) = key.get_string("UninstallString") else { return Entry::Other };
        if command == uninstall_command(&self.program) {
            return Entry::Ours(version);
        }
        match nsis_uninstaller(&command) {
            Some(uninstaller) => match uninstaller.parent() {
                Some(dir) => Entry::Nsis { dir: dir.to_path_buf(), uninstaller, version },
                None => Entry::Other,
            },
            None => Entry::Other,
        }
    }

    // The page can manage only the registered program at our fixed per-user path.
    fn installed(&self) -> Result<Option<(PathBuf, String)>> {
        match self.entry() {
            Entry::Absent if !self.program.try_exists()? => Ok(None),
            Entry::Ours(Some(version)) if self.program.is_file() && !self.program.is_symlink() => {
                Ok(Some((self.program.clone(), version)))
            }
            _ => Err("Check the existing Orca installation in Installed apps.".into()),
        }
    }

    /// Installs, or replaces an older Orca. This program's own install is updated in place; an
    /// older NSIS install is uninstalled silently (its data folder is never touched) or, if that
    /// does not work, taken over; a newer version and any other install are left alone.
    fn install(
        &self,
        source: &Path,
        legacy: Legacy<'_>,
        launch: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<()> {
        match self.entry() {
            Entry::Absent => self.place(source, launch, Placement::Installer { replaced: None }),
            Entry::Ours(found) => {
                if newer(found.as_deref()) {
                    return Err(newer_message(found.as_deref()).into());
                }
                self.update(source, found, launch)
            }
            Entry::Nsis { uninstaller, dir, version } => {
                if newer(version.as_deref()) {
                    return Err(newer_message(version.as_deref()).into());
                }
                self.clear_older(&uninstaller, &dir, legacy);
                // The Start menu name may be free now: it is chosen again.
                // The version is kept for the first start, which says what was replaced.
                let replaced = version.as_deref().unwrap_or("");
                Install::new(&self.local, &self.menu, self.user).place(
                    source,
                    launch,
                    Placement::Installer { replaced: Some(replaced) },
                )
            }
            Entry::Other => Err(ALREADY.into()),
        }
    }

    /// Takes an older NSIS install out of the way: its uninstaller runs silently, then what it
    /// leaves is removed: a Start menu link still pointing into its folder, and its entry.
    fn clear_older(&self, uninstaller: &Path, dir: &Path, legacy: Legacy<'_>) {
        if uninstaller.is_file()
            && let Err(error) = legacy(uninstaller, dir)
        {
            eprintln!("orca install: the older uninstaller did not finish: {error}");
        }
        for name in [LINK, OTHER_LINK] {
            let link = self.menu.join(name);
            if link.is_file() && native::link_target(&link).is_ok_and(|target| inside(&target, dir))
            {
                remove_soon(&link);
            }
        }
        if matches!(self.entry(), Entry::Nsis { dir: found, .. } if found == dir) {
            let _ = self.user.remove_tree(ENTRY);
        }
        self.remove_leftovers(dir);
    }

    /// What a failed or missing uninstaller leaves in the old install's folder: its program and
    /// uninstaller files, by name, and the folder itself if that leaves it empty. Never this
    /// program's own folder, never a data folder, nothing else in the folder. A failure is
    /// logged and ignored.
    fn remove_leftovers(&self, dir: &Path) {
        let own = self.program.parent();
        let data = self.local.join(DATA_FOLDER);
        let named_data = dir.file_name().is_some_and(|name| name.eq_ignore_ascii_case(DATA_FOLDER));
        if own.is_some_and(|own| same_dir(own, dir)) || same_dir(&data, dir) || named_data {
            return;
        }
        let Ok(files) = fs::read_dir(dir) else { return };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().to_ascii_lowercase();
            let old =
                name == "orca.exe" || (name.starts_with("uninstall") && name.ends_with(".exe"));
            if old
                && file.file_type().is_ok_and(|kind| kind.is_file())
                && let Err(error) = fs::remove_file(file.path())
            {
                eprintln!("orca install: could not remove {}: {error}", file.path().display());
            }
        }
        // Fails, and is left, when anything else is in the folder.
        let _ = fs::remove_dir(dir);
    }

    /// This program's own install, of an older or the same version: the program file is
    /// replaced where it stands, the entry is written again, a missing link is made. The old
    /// program is moved aside (a running one allows that) and removed at the end.
    fn update(
        &self,
        source: &Path,
        was: Option<String>,
        launch: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<()> {
        let dir = self.program.parent().ok_or("Missing installation folder")?;
        fs::create_dir_all(dir)?;
        let aside = dir.join(format!("Orca.exe.old-{}", std::process::id()));
        let had = self.program.try_exists()?;
        if had {
            native::rename(&self.program, &aside)?;
        }
        let back = || {
            if had {
                let _ = native::rename(&aside, &self.program);
            }
        };
        let copied = match native::rename(source, &self.program) {
            Ok(()) => false,
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
                if let Err(error) = native::copy(source, &self.program) {
                    back();
                    return Err(error.into());
                }
                true
            }
            Err(e) => {
                back();
                return Err(e.into());
            }
        };
        let mut linked = false;
        let result = (|| -> Result<()> {
            if !self.shortcut.try_exists()? {
                make_link(&self.shortcut, &self.program)?;
                linked = true;
            }
            self.register(dir, None)?;
            launch(&self.program)?;
            Ok(())
        })();
        if let Err(error) = result {
            if linked {
                let _ = fs::remove_file(&self.shortcut);
            }
            if copied {
                let _ = fs::remove_file(&self.program);
            } else {
                let _ = native::rename(&self.program, source);
            }
            back();
            if let (Some(version), Ok(key)) = (was, self.user.options().write().open(ENTRY)) {
                let _ = key.set_string("DisplayVersion", version);
            }
            return Err(error);
        }
        let _ = fs::remove_file(&aside);
        if copied && let Err(error) = self_replace::self_delete() {
            return Err(format!("Orca is updated. Could not remove the download: {error}").into());
        }
        Ok(())
    }

    /// A first install: nothing of Orca's may be in the way.
    fn place(
        &self,
        source: &Path,
        launch: impl FnOnce(&Path) -> io::Result<()>,
        placement: Placement<'_>,
    ) -> Result<()> {
        let dir = self.program.parent().ok_or("Missing installation folder")?;
        if self.user.open(ENTRY).is_ok()
            || self.shortcut.try_exists()?
            || self.program.try_exists()?
        {
            return Err(ALREADY.into());
        }
        fs::create_dir_all(dir)?;
        let (keep_source, replaced) = match placement {
            Placement::Portable => (true, None),
            Placement::Installer { replaced } => (false, replaced),
        };
        let copied = if keep_source {
            native::copy(source, &self.program)?;
            true
        } else {
            match native::rename(source, &self.program) {
                Ok(()) => false,
                Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
                    native::copy(source, &self.program)?;
                    true
                }
                Err(e) => return Err(e.into()),
            }
        };
        let mut linked = false;
        let result = (|| -> Result<()> {
            make_link(&self.shortcut, &self.program)?;
            linked = true;
            self.register(dir, replaced)?;
            launch(&self.program)?;
            Ok(())
        })();
        if let Err(error) = result {
            if self.owns_entry() {
                let _ = self.user.remove_tree(ENTRY);
            }
            if linked {
                let _ = fs::remove_file(&self.shortcut);
            }
            if copied {
                fs::remove_file(&self.program)?;
            } else {
                native::rename(&self.program, source)?;
            }
            return Err(error);
        }
        // The portable copy registered its own link on startup. Hand only that
        // association to the installed program before the waiting child starts.
        if let Ok(key) =
            self.user.options().read().write().open(format!(r"{SCHEME}\shell\open\command"))
            && key.get_string("").is_ok_and(|cmd| cmd == format!("\"{}\" \"%1\"", source.display()))
        {
            let _ = key.set_string("", format!("\"{}\" \"%1\"", self.program.display()));
        }
        if copied
            && !keep_source
            && let Err(error) = self_replace::self_delete()
        {
            return Err(format!("Orca is installed. Could not remove the download: {error}").into());
        }
        Ok(())
    }

    fn uninstall(&self, running: &Path, desktop: &Path) -> Result<()> {
        if running != self.program || !self.owns_entry() {
            return Err("This copy does not own the Orca installation.".into());
        }
        self.remove(desktop, true)
    }

    fn remove(&self, desktop: &Path, running_here: bool) -> Result<()> {
        if self.installed()?.is_none() {
            return Err("Orca is not installed.".into());
        }
        let running = &self.program;
        let remove_link =
            self.shortcut.try_exists()? && native::points_to(&self.shortcut, running)?;
        let command = self
            .user
            .open(format!(r"{SCHEME}\shell\open\command"))
            .and_then(|key| key.get_string(""));
        let owns_scheme =
            command.is_ok_and(|value| value == format!("\"{}\" \"%1\"", running.display()));
        let dir = running.parent().ok_or("Missing installation folder")?;
        desktop_link(self.user, running, desktop, Some(false))?;
        if running_here {
            self_replace::self_delete_outside_path(dir)?;
        } else {
            fs::remove_file(running)?;
        }
        if remove_link {
            fs::remove_file(&self.shortcut)?;
        }
        if owns_scheme {
            self.user.remove_tree(SCHEME)?;
        }
        self.user.remove_tree(ENTRY)?;
        // Never remove the profile or any files the user put beside Orca.
        let _ = fs::remove_dir(dir);
        Ok(())
    }
}

// Publish the completed link without replacing an existing shortcut.
fn make_link(path: &Path, program: &Path) -> Result<()> {
    let dir = program.parent().ok_or("Missing installation folder")?;
    let pending = path.with_file_name(format!("Orca-{}.lnk", std::process::id()));
    if pending.try_exists()? {
        return Err("Temporary shortcut already exists".into());
    }
    native::shortcut(&pending, program, dir)?;
    if let Err(e) = native::rename(&pending, path) {
        let _ = fs::remove_file(&pending);
        return Err(e.into());
    }
    Ok(())
}

/// Only remove a link this installation created and which still points here.
/// A redirected desktop can be unavailable, so a state read never creates it.
fn desktop_link(user: &Key, program: &Path, folder: &Path, enabled: Option<bool>) -> Result<bool> {
    let entry = user.open(ENTRY)?;
    let saved =
        entry.get_string("DesktopShortcut").ok().filter(|name| name == LINK || name == OTHER_LINK);
    let owned = saved.as_ref().map(|name| folder.join(name));
    let exists = match &owned {
        Some(path) => path.try_exists()? && native::points_to(path, program)?,
        None => false,
    };
    match enabled {
        Some(true) if !exists => {
            let name = if folder.join(LINK).try_exists()? { OTHER_LINK } else { LINK };
            let path = folder.join(name);
            if path.try_exists()? {
                return Err("Desktop shortcut name in use".into());
            }
            let key = user.options().write().open(ENTRY)?;
            make_link(&path, program)?;
            if let Err(error) = key.set_string("DesktopShortcut", name) {
                let _ = fs::remove_file(&path);
                return Err(error.into());
            }
            Ok(true)
        }
        Some(false) if exists => {
            if let Some(path) = owned {
                fs::remove_file(path)?;
            }
            user.options().write().open(ENTRY)?.remove_value("DesktopShortcut")?;
            Ok(false)
        }
        _ => Ok(exists),
    }
}

/// The webview can ask for one fixed shortcut. It cannot supply a path or command.
pub fn desktop_shortcut(enabled: Option<bool>) -> Result<Option<bool>> {
    let program = env::current_exe()?;
    if registration(&program).is_none() {
        return Ok(None);
    }
    desktop_link(CURRENT_USER, &program, &native::desktop()?, enabled).map(Some)
}

fn installer(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name.eq_ignore_ascii_case(SETUP))
}

fn uninstall_command(program: &Path) -> String {
    format!("\"{}\" {UNINSTALL}", program.display())
}

fn registration(program: &Path) -> Option<Key> {
    registration_in(CURRENT_USER, program)
}

fn registration_in(user: &Key, program: &Path) -> Option<Key> {
    let entry = user.open(ENTRY).ok()?;
    let command = entry.get_string("UninstallString").ok()?;
    (command == uninstall_command(program)).then_some(entry)
}

/// What the installer replaced, once: the version of the older install (empty when it did not
/// say), or nothing. It reads the entry of the running program only, and clears the record
/// before it answers, so the first start after a replace says it and no other start does.
pub fn take_replaced() -> Option<String> {
    take_replaced_from(CURRENT_USER, &env::current_exe().ok()?)
}

fn take_replaced_from(user: &Key, program: &Path) -> Option<String> {
    registration_in(user, program)?;
    let entry = user.options().read().write().open(ENTRY).ok()?;
    let version = entry.get_string(REPLACED).ok()?;
    entry.remove_value(REPLACED).ok()?;
    Some(version)
}

/// Leave an existing handler alone when installing beside another copy.
pub fn preserve_handler(program: &Path) -> bool {
    if let Ok(Some((installed, _))) = installed()
        && !native::same_file(&installed, program)
    {
        // Opening a download to manage an installation must not take its links.
        return true;
    }
    registration(program).is_some()
        && CURRENT_USER
            .open(format!(r"{SCHEME}\shell\open\command"))
            .and_then(|key| key.get_string(""))
            .is_ok_and(|command| command != format!("\"{}\" \"%1\"", program.display()))
}

fn for_user() -> Result<Install<'static>> {
    let local = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Missing LocalAppData")?);
    if !local.is_absolute() {
        return Err("Invalid LocalAppData folder".into());
    }
    Ok(Install::new(&local, &native::programs()?, CURRENT_USER))
}

/// The registered version and fixed destination, also when running a new download.
pub fn installed() -> Result<Option<(PathBuf, String)>> {
    for_user()?.installed()
}

/// Keep a portable download intact. The caller starts the installed program
/// with the same handoff used when replacing a running copy during an update.
pub fn install_current(launch: impl FnOnce(&Path) -> io::Result<()>) -> Result<()> {
    for_user()?.place(&env::current_exe()?, launch, Placement::Portable)
}

/// Remove the registered installation, never the portable copy asking for it.
pub fn uninstall_current() -> Result<()> {
    let install = for_user()?;
    install.remove(&native::desktop()?, native::same_file(&env::current_exe()?, &install.program))
}

fn dispatch() -> Result<bool> {
    let source = env::current_exe()?;
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let uninstall = args.len() == 1 && args[0] == OsStr::new(UNINSTALL);
    if !installer(&source) && !uninstall {
        if let Some(entry) = registration(&source)
            && entry
                .get_string("DisplayVersion")
                .is_ok_and(|version| version != env!("CARGO_PKG_VERSION"))
            && let Ok(writable) = CURRENT_USER.options().write().open(ENTRY)
        {
            let _ = writable.set_string("DisplayVersion", env!("CARGO_PKG_VERSION"));
        }
        return Ok(false);
    }
    let install = for_user()?;
    if uninstall {
        install.uninstall(&source, &native::desktop()?)?;
    } else {
        install.install(&source, &native::run_uninstaller, |path| {
            let mut command = Command::new(path);
            command.args(args);
            if let Some(dir) = path.parent() {
                command.current_dir(dir);
            }
            command.spawn().map(drop)
        })?;
    }
    Ok(true)
}

/// Called before opening any profile, registering links or starting the single-instance plugin.
pub fn run() -> Option<ExitCode> {
    match dispatch() {
        Ok(false) => None,
        Ok(true) => Some(ExitCode::SUCCESS),
        Err(error) => {
            native::report(&error.to_string());
            Some(ExitCode::FAILURE)
        }
    }
}
