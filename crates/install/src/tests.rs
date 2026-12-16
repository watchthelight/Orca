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
    let result = install.install(&source, false, |_| {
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
        assert!(install.install(&source, false, |_| panic!("launch")).is_err());
        assert_eq!(fs::read(target)?, b"existing");
        assert!(native::rename(&source, target).is_err());
        assert!(native::copy(&source, target).is_err());
        fs::remove_file(target)?;
    }
    sandbox.user.create(ENTRY)?.set_string("UninstallString", "existing installer")?;
    assert!(install.install(&source, false, |_| panic!("launch")).is_err());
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
    install.install(&source, false, |_| Ok(()))?;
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
            let keep = !installer(&path);
            install.install(&path, keep, |program| {
                let status = Command::new(program)
                    .args(["--exact", "tests::child_process"])
                    .env("ORCA_TEST_STAGE", "installed")
                    .status()?;
                assert!(status.success());
                Ok(())
            })?;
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
    assert!(install.install(&download, true, |_| Err(io::Error::other("launch"))).is_err());
    assert!(install.installed()?.is_none());
    assert_eq!(fs::read(&download)?, b"portable");
    install.install(&download, true, |program| {
        assert_eq!(fs::read(program)?, b"portable");
        Ok(())
    })?;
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
