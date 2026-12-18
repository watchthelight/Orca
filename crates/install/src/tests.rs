// <wtl> project: orca | file: crates/install/src/tests.rs | author: watchthelight </wtl>
use super::*;
use std::process;
use tempfile::TempDir;

struct Sandbox {
    root: TempDir,
    key: String,
    user: Key,
}

impl Sandbox {
    fn new() -> Result<Self> {
        let root = tempfile::Builder::new().prefix("Orca test ").tempdir()?;
        let key = format!(
            r"Software\OrcaInstallTest-{}-{}",
            process::id(),
            root.path().file_name().expect("test folder").to_string_lossy()
        );
        let user = CURRENT_USER.create(&key)?;
        Ok(Self { root, key, user })
    }

    fn install(&self) -> Install<'_> {
        Install::new(self.root.path(), self.root.path(), &self.user)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.key);
    }
}

fn no_legacy(_: &Path, _: &Path) -> io::Result<()> {
    panic!("no older uninstaller was expected to run")
}

/// An older NSIS install as the 0.1.0 setup leaves it: a folder in the local data folder with
/// its program and uninstaller, an entry in Installed apps that names the uninstaller, a Start
/// menu link, and beside it a data folder that must survive everything.
struct Older {
    dir: PathBuf,
    uninstaller: PathBuf,
    link: PathBuf,
    data: PathBuf,
}

impl Older {
    fn make(sandbox: &Sandbox, version: &str) -> Result<Self> {
        let root = sandbox.root.path();
        let dir = root.join("Orca");
        fs::create_dir_all(&dir)?;
        let program = dir.join("Orca.exe");
        let uninstaller = dir.join("uninstall.exe");
        fs::write(&program, b"old program")?;
        fs::write(&uninstaller, b"old uninstaller")?;
        let link = root.join(LINK);
        native::shortcut(&link, &program, &dir)?;
        let data = root.join("org.watchthelight.orca");
        fs::create_dir_all(&data)?;
        fs::write(data.join("profile.json"), b"user settings")?;
        let entry = sandbox.user.create(ENTRY)?;
        entry.set_string("UninstallString", format!("\"{}\"", uninstaller.display()))?;
        entry.set_string("DisplayVersion", version)?;
        entry.set_string("DisplayName", "Orca")?;
        Ok(Self { dir, uninstaller, link, data })
    }

    /// What the old uninstaller does when it runs: its files, its link and its entry go.
    fn removes(&self, key: String) -> impl Fn(&Path, &Path) -> io::Result<()> {
        let (dir, link) = (self.dir.clone(), self.link.clone());
        move |uninstaller, folder| {
            assert_eq!(folder, dir);
            assert!(uninstaller.is_file());
            fs::remove_dir_all(&dir)?;
            fs::remove_file(&link)?;
            // The entry sits under the sandbox's key.
            let _ = CURRENT_USER.remove_tree(format!(
                r"{key}\Software\Microsoft\Windows\CurrentVersion\Uninstall\Orca"
            ));
            Ok(())
        }
    }
}

#[test]
fn version_text_is_read_and_compared() {
    assert_eq!(version("0.1.0"), Some((0, 1, 0)));
    assert_eq!(version(" 2.5.6-beta"), Some((2, 5, 6)));
    assert_eq!(version("3"), Some((3, 0, 0)));
    assert_eq!(version("later"), None);
    assert!(newer(Some("99.0.0")));
    assert!(!newer(Some("0.1.0")) && !newer(Some(env!("CARGO_PKG_VERSION"))));
    assert!(!newer(None) && !newer(Some("unknown")));
    let named = nsis_uninstaller(r#""C:\Users\a b\AppData\Local\Orca\uninstall.exe""#);
    assert_eq!(named, Some(PathBuf::from(r"C:\Users\a b\AppData\Local\Orca\uninstall.exe")));
    assert!(nsis_uninstaller(r"C:\x\Uninstall.EXE").is_some());
    assert!(nsis_uninstaller("msiexec /x {GUID}").is_none());
}

#[test]
fn an_older_nsis_install_is_uninstalled_and_replaced_and_the_data_stays() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let older = Older::make(&sandbox, "0.1.0")?;
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    let install = sandbox.install();
    // The old link owns the plain name now, so this install would be named apart from it.
    assert!(install.shortcut.ends_with(OTHER_LINK));
    let ran = std::cell::Cell::new(0);
    let uninstall = older.removes(sandbox.key.clone());
    let launched = std::cell::Cell::new(false);
    install.install(
        &source,
        &|uninstaller, dir| {
            ran.set(ran.get() + 1);
            uninstall(uninstaller, dir)
        },
        |_| {
            launched.set(true);
            Ok(())
        },
    )?;
    assert_eq!(ran.get(), 1);
    assert!(launched.get());
    let now = sandbox.install();
    assert!(now.owns_entry());
    assert!(now.shortcut.ends_with(LINK), "the plain name is free again and is used");
    assert!(native::points_to(&now.shortcut, &now.program)?);
    assert_eq!(fs::read(&now.program)?, b"new");
    assert!(!older.dir.exists());
    assert_eq!(fs::read(older.data.join("profile.json"))?, b"user settings");
    Ok(())
}

#[test]
fn an_older_install_that_cannot_be_uninstalled_is_taken_over() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let older = Older::make(&sandbox, "0.1.0")?;
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    let refuses = |_: &Path, _: &Path| Err(io::Error::other("in use"));
    sandbox.install().install(&source, &refuses, |_| Ok(()))?;
    let now = sandbox.install();
    assert!(now.owns_entry());
    assert!(now.shortcut.ends_with(LINK));
    assert!(native::points_to(&now.shortcut, &now.program)?, "the old link now points here");
    let shown = sandbox.user.open(ENTRY)?.get_string("DisplayVersion")?;
    assert_eq!(shown, env!("CARGO_PKG_VERSION"));
    assert!(!older.uninstaller.exists(), "the leftover old program is removed");
    assert!(!older.dir.join("Orca.exe").exists());
    assert!(!older.dir.exists(), "an empty old folder is removed");
    assert_eq!(fs::read(older.data.join("profile.json"))?, b"user settings");
    Ok(())
}

#[test]
fn an_older_install_whose_uninstaller_is_gone_is_taken_over_without_running_anything() -> Result<()>
{
    let sandbox = Sandbox::new()?;
    let older = Older::make(&sandbox, "0.1.0")?;
    fs::remove_file(&older.uninstaller)?;
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    sandbox.install().install(&source, &no_legacy, |_| Ok(()))?;
    assert!(sandbox.install().owns_entry());
    Ok(())
}

#[test]
fn a_takeover_removes_only_the_old_program_files_and_keeps_anything_else() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let older = Older::make(&sandbox, "0.1.0")?;
    fs::write(older.dir.join("uninstall-2.exe"), b"x")?;
    fs::write(older.dir.join("notes.txt"), b"mine")?;
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    let refuses = |_: &Path, _: &Path| Err(io::Error::other("in use"));
    sandbox.install().install(&source, &refuses, |_| Ok(()))?;
    assert!(!older.uninstaller.exists());
    assert!(!older.dir.join("Orca.exe").exists());
    assert!(!older.dir.join("uninstall-2.exe").exists());
    assert_eq!(fs::read(older.dir.join("notes.txt"))?, b"mine");
    assert_eq!(fs::read(older.data.join("profile.json"))?, b"user settings");
    Ok(())
}

#[test]
fn a_takeover_never_cleans_our_own_folder_or_a_data_folder() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let own = install.program.parent().expect("folder").to_path_buf();
    fs::create_dir_all(&own)?;
    fs::write(&install.program, b"ours")?;
    install.remove_leftovers(&own);
    assert!(install.program.exists());
    let data = sandbox.root.path().join(DATA_FOLDER);
    fs::create_dir_all(&data)?;
    fs::write(data.join("Orca.exe"), b"kept")?;
    fs::write(data.join("uninstall.exe"), b"kept")?;
    install.remove_leftovers(&data);
    assert!(data.join("Orca.exe").exists() && data.join("uninstall.exe").exists());
    Ok(())
}

#[test]
fn a_newer_version_is_never_touched() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let older = Older::make(&sandbox, "99.0.0")?;
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    let error =
        sandbox.install().install(&source, &no_legacy, |_| panic!("launch")).expect_err("newer");
    assert!(error.to_string().contains("newer version of Orca (99.0.0)"), "{error}");
    assert!(older.uninstaller.exists() && older.link.exists());
    assert_eq!(fs::read(&source)?, b"new");
    assert_eq!(sandbox.user.open(ENTRY)?.get_string("DisplayVersion")?, "99.0.0");
    // The same for this program's own entry, written by a newer build.
    let ours = sandbox.install();
    let entry = sandbox.user.create(ENTRY)?;
    entry.set_string("UninstallString", uninstall_command(&ours.program))?;
    entry.set_string("DisplayVersion", "99.0.0")?;
    fs::create_dir_all(ours.program.parent().expect("folder"))?;
    fs::write(&ours.program, b"newer program")?;
    assert!(ours.install(&source, &no_legacy, |_| panic!("launch")).is_err());
    assert_eq!(fs::read(&ours.program)?, b"newer program");
    Ok(())
}

#[test]
fn this_programs_own_install_is_updated_in_place() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let first = sandbox.root.path().join(SETUP);
    fs::write(&first, b"first")?;
    install.install(&first, &no_legacy, |_| Ok(()))?;
    sandbox.user.options().write().open(ENTRY)?.set_string("DisplayVersion", "0.0.1")?;
    let data = sandbox.root.path().join("org.watchthelight.orca");
    fs::create_dir_all(&data)?;
    fs::write(data.join("profile.json"), b"user settings")?;
    let second = sandbox.root.path().join(SETUP);
    fs::write(&second, b"second")?;
    let launched = std::cell::Cell::new(false);
    sandbox.install().install(&second, &no_legacy, |program| {
        assert_eq!(fs::read(program)?, b"second");
        launched.set(true);
        Ok(())
    })?;
    assert!(launched.get());
    let now = sandbox.install();
    assert_eq!(fs::read(&now.program)?, b"second");
    assert!(now.owns_entry());
    let shown = sandbox.user.open(ENTRY)?.get_string("DisplayVersion")?;
    assert_eq!(shown, env!("CARGO_PKG_VERSION"));
    assert!(native::points_to(&now.shortcut, &now.program)?);
    let beside = fs::read_dir(now.program.parent().expect("folder"))?.count();
    assert_eq!(beside, 1, "the program moved aside is gone");
    assert_eq!(fs::read(data.join("profile.json"))?, b"user settings");
    Ok(())
}

#[test]
fn a_failed_launch_during_an_update_puts_the_old_program_back() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let first = sandbox.root.path().join(SETUP);
    fs::write(&first, b"first")?;
    install.install(&first, &no_legacy, |_| Ok(()))?;
    sandbox.user.options().write().open(ENTRY)?.set_string("DisplayVersion", "0.0.1")?;
    let second = sandbox.root.path().join(SETUP);
    fs::write(&second, b"second")?;
    let result =
        sandbox.install().install(&second, &no_legacy, |_| Err(io::Error::other("launch failed")));
    assert_eq!(result.expect_err("launch").to_string(), "launch failed");
    assert_eq!(fs::read(&install.program)?, b"first");
    assert_eq!(fs::read(&second)?, b"second", "the download is back where it was");
    assert!(install.owns_entry());
    assert_eq!(sandbox.user.open(ENTRY)?.get_string("DisplayVersion")?, "0.0.1");
    assert!(native::points_to(&install.shortcut, &install.program)?);
    Ok(())
}

fn recorded(sandbox: &Sandbox) -> Option<String> {
    sandbox.user.open(ENTRY).ok()?.get_string(REPLACED).ok()
}

#[test]
fn the_record_is_written_on_a_replace_and_a_takeover_and_read_once() -> Result<()> {
    for refuse in [false, true] {
        let sandbox = Sandbox::new()?;
        let older = Older::make(&sandbox, "0.1.0")?;
        let source = sandbox.root.path().join(SETUP);
        fs::write(&source, b"new")?;
        let uninstall = older.removes(sandbox.key.clone());
        let legacy = move |uninstaller: &Path, dir: &Path| {
            if refuse { Err(io::Error::other("in use")) } else { uninstall(uninstaller, dir) }
        };
        sandbox.install().install(&source, &legacy, |_| Ok(()))?;
        assert_eq!(recorded(&sandbox).as_deref(), Some("0.1.0"), "refuse: {refuse}");
        let program = sandbox.install().program;
        assert_eq!(take_replaced_from(&sandbox.user, &program).as_deref(), Some("0.1.0"));
        assert_eq!(recorded(&sandbox), None);
        assert_eq!(take_replaced_from(&sandbox.user, &program), None, "said once");
        assert!(sandbox.install().owns_entry());
    }
    Ok(())
}

#[test]
fn an_older_install_that_names_no_version_is_recorded_as_empty() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let older = Older::make(&sandbox, "0.1.0")?;
    sandbox.user.options().write().open(ENTRY)?.remove_value("DisplayVersion")?;
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    sandbox.install().install(&source, &older.removes(sandbox.key.clone()), |_| Ok(()))?;
    let program = sandbox.install().program;
    assert_eq!(take_replaced_from(&sandbox.user, &program).as_deref(), Some(""));
    Ok(())
}

#[test]
fn no_record_on_a_first_install_or_an_update_or_for_another_program() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let first = sandbox.root.path().join(SETUP);
    fs::write(&first, b"first")?;
    install.install(&first, &no_legacy, |_| Ok(()))?;
    assert_eq!(recorded(&sandbox), None, "first install");
    sandbox.user.options().write().open(ENTRY)?.set_string("DisplayVersion", "0.0.1")?;
    let second = sandbox.root.path().join(SETUP);
    fs::write(&second, b"second")?;
    sandbox.install().install(&second, &no_legacy, |_| Ok(()))?;
    assert_eq!(recorded(&sandbox), None, "update in place");
    // A record that is there is not handed to a copy the entry does not belong to.
    sandbox.user.options().write().open(ENTRY)?.set_string(REPLACED, "0.1.0")?;
    let other = sandbox.root.path().join("elsewhere").join("Orca.exe");
    assert_eq!(take_replaced_from(&sandbox.user, &other), None);
    assert_eq!(recorded(&sandbox).as_deref(), Some("0.1.0"));
    Ok(())
}

#[test]
fn only_the_install_download_moves() {
    assert!(installer(Path::new("orca-install.EXE")));
    for name in ["Orca.exe", "Orca-Portable.exe", "Orca.exe.old", "Orca-install.exe.tmp"] {
        assert!(!installer(Path::new(name)));
    }
}

#[test]
fn failed_launch_restores_download_and_registration() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"original")?;
    let result = install.install(&source, &no_legacy, |_| {
        assert!(install.owns_entry());
        assert!(install.shortcut.exists());
        Err(io::Error::other("launch failed"))
    });
    assert_eq!(result.expect_err("launch").to_string(), "launch failed");
    assert_eq!(fs::read(&source)?, b"original");
    assert!(!install.program.exists() && !install.shortcut.exists());
    assert!(sandbox.user.open(ENTRY).is_err());
    Ok(())
}

#[test]
fn previous_install_or_shortcut_is_left_alone() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    for target in [&install.shortcut, &install.program] {
        fs::create_dir_all(target.parent().expect("folder"))?;
        fs::write(target, b"existing")?;
        assert!(install.install(&source, &no_legacy, |_| panic!("launch")).is_err());
        assert_eq!(fs::read(target)?, b"existing");
        assert!(native::rename(&source, target).is_err());
        assert!(native::copy(&source, target).is_err());
        fs::remove_file(target)?;
    }
    sandbox.user.create(ENTRY)?.set_string("UninstallString", "existing installer")?;
    assert!(install.install(&source, &no_legacy, |_| panic!("launch")).is_err());
    assert!(install.uninstall(&install.program, sandbox.root.path()).is_err());
    assert_eq!(sandbox.user.open(ENTRY)?.get_string("UninstallString")?, "existing installer");
    assert_eq!(fs::read(source)?, b"new");
    Ok(())
}

// Run the test executable itself in the same roles as the release binary. No
// process here can touch the real Start menu or the Installed apps key.
#[test]
fn running_download_moves_relaunches_and_uninstalls() -> Result<()> {
    exercise_download(SETUP)
}

#[test]
fn running_portable_copy_installs_relaunches_and_uninstalls() -> Result<()> {
    exercise_download("Orca.exe")
}

fn exercise_download(name: &str) -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let source = sandbox.root.path().join(name);
    fs::copy(env::current_exe()?, &source)?;
    let run = |program: &Path, stage: &str| -> Result<()> {
        let output = Command::new(program)
            .args(["--exact", "tests::child_process", "--nocapture"])
            .env("ORCA_TEST_ROOT", sandbox.root.path())
            .env("ORCA_TEST_KEY", &sandbox.key)
            .env("ORCA_TEST_STAGE", stage)
            .output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(())
    };
    run(&source, "setup")?;
    assert_eq!(source.exists(), name != SETUP);
    assert!(install.owns_entry());
    assert!(native::points_to(&install.shortcut, &install.program)?);
    assert!(sandbox.root.path().join("launched").is_file());
    let data = sandbox.root.path().join("profile");
    fs::write(&data, b"user settings")?;
    sandbox.user.create(format!(r"{SCHEME}\shell\open\command"))?.set_string("", "another copy")?;
    let desktop = sandbox.root.path().join("Desktop");
    fs::create_dir(&desktop)?;
    let change = |enabled| desktop_link(&sandbox.user, &install.program, &desktop, enabled);
    assert!(!change(None)?);
    assert!(change(Some(true))?);
    assert!(native::points_to(&desktop.join(LINK), &install.program)?);
    assert!(change(None)?);
    assert!(!change(Some(false))?);
    assert!(!desktop.join(LINK).exists());
    fs::write(desktop.join(LINK), b"other shortcut")?;
    assert!(change(Some(true))?);
    assert!(native::points_to(&desktop.join(OTHER_LINK), &install.program)?);
    run(&install.program, "remove")?;
    assert_eq!(fs::read(desktop.join(LINK))?, b"other shortcut");
    assert!(!desktop.join(OTHER_LINK).exists());
    assert!(!install.shortcut.exists() && !install.program.exists());
    assert!(sandbox.user.open(ENTRY).is_err());
    assert!(sandbox.user.open(SCHEME).is_ok());
    assert_eq!(fs::read(data)?, b"user settings");
    assert_eq!(source.exists(), name != SETUP);
    Ok(())
}

#[test]
fn another_shortcut_is_preserved() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let first = sandbox.root.path().join(LINK);
    fs::write(&first, b"older installation")?;
    let install = sandbox.install();
    assert!(install.shortcut.ends_with(OTHER_LINK));
    let source = sandbox.root.path().join(SETUP);
    fs::write(&source, b"new")?;
    install.install(&source, &no_legacy, |_| Ok(()))?;
    assert_eq!(fs::read(&first)?, b"older installation");
    fs::remove_file(first)?;
    assert_eq!(sandbox.install().shortcut, install.shortcut);
    Ok(())
}

#[test]
fn child_process() -> Result<()> {
    let Some(root) = env::var_os("ORCA_TEST_ROOT") else {
        return Ok(());
    };
    let root = PathBuf::from(root);
    let key = env::var("ORCA_TEST_KEY")?;
    assert!(key.starts_with(r"Software\OrcaInstallTest-"));
    let user = CURRENT_USER.create(key)?;
    let install = Install::new(&root, &root, &user);
    let path = env::current_exe()?;
    match env::var("ORCA_TEST_STAGE")?.as_str() {
        "setup" => {
            let launch = |program: &Path| -> io::Result<()> {
                let status = Command::new(program)
                    .args(["--exact", "tests::child_process"])
                    .env("ORCA_TEST_STAGE", "installed")
                    .status()?;
                assert!(status.success());
                Ok(())
            };
            if installer(&path) {
                assert_eq!(path, root.join(SETUP));
                install.install(&path, &no_legacy, launch)?;
            } else {
                assert_eq!(path, root.join("Orca.exe"));
                install.place(&path, launch, Placement::Portable)?;
            }
        }
        "installed" => {
            assert_eq!(path, install.program);
            fs::write(root.join("launched"), b"ok")?;
        }
        "remove" => {
            assert_eq!(path, install.program);
            install.uninstall(&path, &root.join("Desktop"))?;
        }
        _ => panic!("unexpected child"),
    }
    Ok(())
}

#[test]
fn portable_copy_can_install_and_remove_only_its_registered_copy() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    let download = sandbox.root.path().join("Orca.exe");
    let desktop = sandbox.root.path().join("Desktop");
    fs::create_dir(&desktop)?;
    fs::write(&download, b"portable")?;
    let handler = sandbox.user.create(format!(r"{SCHEME}\shell\open\command"))?;
    handler.set_string("", format!("\"{}\" \"%1\"", download.display()))?;
    assert!(install.installed()?.is_none());
    assert!(
        install.place(&download, |_| Err(io::Error::other("launch")), Placement::Portable).is_err()
    );
    assert!(install.installed()?.is_none());
    assert_eq!(fs::read(&download)?, b"portable");
    install.place(
        &download,
        |program| {
            assert_eq!(fs::read(program)?, b"portable");
            Ok(())
        },
        Placement::Portable,
    )?;
    assert_eq!(
        install.installed()?,
        Some((install.program.clone(), env!("CARGO_PKG_VERSION").into()))
    );
    assert_eq!(handler.get_string("")?, format!("\"{}\" \"%1\"", install.program.display()));
    assert!(native::points_to(&install.shortcut, &install.program)?);
    desktop_link(&sandbox.user, &install.program, &desktop, Some(true))?;
    install.remove(&desktop, false)?;
    assert!(install.installed()?.is_none());
    assert!(!desktop.join(LINK).exists() && !install.shortcut.exists());
    assert_eq!(fs::read(&download)?, b"portable");
    Ok(())
}

#[test]
fn registration_for_another_program_is_not_managed() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let install = sandbox.install();
    fs::create_dir_all(install.program.parent().expect("directory"))?;
    fs::write(&install.program, b"unregistered")?;
    sandbox.user.create(ENTRY)?.set_string("UninstallString", "other")?;
    assert!(install.installed().is_err());
    assert!(install.remove(sandbox.root.path(), false).is_err());
    assert_eq!(fs::read(&install.program)?, b"unregistered");
    Ok(())
}

#[test]
fn portable_install_cannot_take_over_a_legacy_install() -> Result<()> {
    let sandbox = Sandbox::new()?;
    let download = sandbox.root.path().join("Orca.exe");
    fs::write(&download, b"portable")?;
    let install = sandbox.install();
    // The entry can change between drawing the button and pressing it.
    assert!(install.installed()?.is_none());
    let older = Older::make(&sandbox, "0.1.0")?;
    assert!(install.installed().is_err());
    assert!(install.place(&download, |_| panic!("launch"), Placement::Portable).is_err());
    assert!(matches!(install.entry(), Entry::Nsis { .. }));
    assert!(older.uninstaller.is_file() && older.link.is_file());
    assert_eq!(fs::read(older.dir.join("Orca.exe"))?, b"old program");
    assert_eq!(fs::read(download)?, b"portable");
    Ok(())
}
