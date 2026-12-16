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
const SCHEME: &str = r"Software\Classes\orca";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Install<'a> {
    program: PathBuf,
    shortcut: PathBuf,
    user: &'a Key,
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

    // A second download can manage a previous installation, but only at the
    // fixed per-user path. Never follow an executable named by the registry.
    fn installed(&self) -> Result<Option<(PathBuf, String)>> {
        if self.user.open(ENTRY).is_err() && !self.program.try_exists()? {
            return Ok(None);
        }
        if !self.owns_entry() || !self.program.is_file() || self.program.is_symlink() {
            return Err("Check the existing Orca installation in Installed apps.".into());
        }
        let version = self.user.open(ENTRY)?.get_string("DisplayVersion")?;
        Ok(Some((self.program.clone(), version)))
    }

    fn register(&self, dir: &Path) -> Result<()> {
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
        Ok(())
    }

    fn install(
        &self,
        source: &Path,
        keep_source: bool,
        launch: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<()> {
        let dir = self.program.parent().ok_or("Missing installation folder")?;
        if self.user.open(ENTRY).is_ok()
            || self.shortcut.try_exists()?
            || self.program.try_exists()?
        {
            return Err("Orca is already installed or its shortcut is in use. Check Installed apps before installing again.".into());
        }
        fs::create_dir_all(dir)?;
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
            self.register(dir)?;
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
    let entry = CURRENT_USER.open(ENTRY).ok()?;
    let command = entry.get_string("UninstallString").ok()?;
    (command == uninstall_command(program)).then_some(entry)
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
    for_user()?.install(&env::current_exe()?, true, launch)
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
        install.install(&source, false, |path| {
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
