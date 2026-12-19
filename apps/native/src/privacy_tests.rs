// <wtl> project: orca | file: apps/native/src/privacy_tests.rs | author: watchthelight </wtl>
//! Exercise the actual file logger and panic hook away from the listener's data.

use std::sync::Arc;
use std::time::Instant;

use orca_app::{App, Config, diag, liminal};
use orca_interface::screens::settings::liminal::keys;
use orca_ui::window::Command;
use serde_json::json;

use crate::store::{self, Store};

#[tokio::test]
async fn local_data_after_sign_out() {
    // The panic hook and the log belong to the process, so run this test alone in a child.
    const CHILD: &str = "ORCA_TEST_LOCAL_DATA";
    if std::env::var_os(CHILD).is_none() {
        let root = std::env::temp_dir().join(format!(
            "orca-local-{}-{}",
            std::process::id(),
            orca_diag::unix_ms()
        ));
        std::fs::create_dir(&root).expect("fresh folder");
        let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args(["--exact", "scenes::privacy_tests::local_data_after_sign_out"])
            .env(CHILD, &root)
            .env("LOCALAPPDATA", &root)
            .env_remove("ORCA_DEV_DATA_DIR")
            .output()
            .expect("isolated test");
        let ran = root.join(orca_diag::IDENTIFIER).join("profile.json").is_file();
        std::fs::remove_dir_all(root).expect("clean up");
        assert!(ran && output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        return;
    }
    let folder = crate::host::data_folder().expect("profile folder");
    assert_eq!(
        folder,
        std::path::PathBuf::from(std::env::var_os(CHILD).expect("child"))
            .join(orca_diag::IDENTIFIER)
    );
    diag::start();
    let mut profile = Store::open(Some(&folder));
    profile.set(store::NAME, "Listener");
    profile.set_flag(store::LIMINAL_SIGN, true);
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let core = App::new(
        Arc::new(crate::host::NativeHost::default()),
        tokio::runtime::Handle::current(),
        config,
    );
    let mut shell = crate::shell::Shell::new(
        core,
        Arc::default(),
        profile,
        Default::default(),
        Arc::new(crate::marks::Marks::new(Instant::now())),
    );
    let members = json!([{"id":"local-id", "name":"PrivateFront", "aka":"HiddenNick", "currently_fronting":true}]);
    let signed = liminal::snapshot_from_window(&members, &json!([]), "").expect("window");
    shell.core.liminal_hold(signed);
    shell.liminal_changed();
    assert!(shell.liminal_key(keys::FOLLOW));
    assert_eq!(shell.pod_name(), "PrivateFront");
    let held = shell.core.liminal_state();
    let mut view = orca_interface::lab::fixture("playing");
    view.host.as_mut().expect("host").name = shell.pod_name();
    view.invitation = Some(orca_interface::pod::Invitation {
        link: Some("orca://join/K7VX4P".into()),
        code: Some("K7VX4P".into()),
        ..Default::default()
    });
    orca_diag::logfile::page("warn", "before sign-out: Bearer small.key orca://join/K7VX4P");
    assert!(shell.liminal_key(keys::SIGN_OUT));
    assert_eq!(shell.pod_name(), "Listener");
    assert!(shell.core.liminal_state().snapshot.is_none());
    log::debug!(target: "orca::liminal", "delayed update: {held:?}");
    let reopened = Store::open(Some(&folder));
    assert_eq!(reopened.name(), "Listener");
    assert!(!reopened.flag(store::LIMINAL_SIGN, true));
    assert!(!reopened.flag(store::LIMINAL_FOLLOW, false));
    assert!(!folder.join("profile.json.tmp").exists());
    assert!(!folder.join("liminal/snapshot.json").exists());
    assert!(!folder.join("liminal/snapshot.part").exists());

    // A view already queued before sign-out can still have the old name.
    shell.telemetry_json =
        serde_json::from_str(include_str!("../../desktop/fixtures/pod/telemetry-host.json"))
            .expect("telemetry");
    assert!(shell.sync_keys(super::sync_panel::keys::EXPORT, &view));
    let Some(Command::Copy(export)) = shell.out.last() else { panic!("missing export") };
    assert!(export.contains("rtt_us"));
    // Trigger the hook and let the test process continue to inspect the note.
    let panic = std::thread::Builder::new()
        .name("orca://join/K7VX4P".into())
        .spawn(|| {
            panic!("after sign-out: access_token=tiny.value https://example.org/j#Ab3dE9xYz012")
        })
        .expect("panic thread");
    assert!(panic.join().is_err());
    let note = diag::crash_pending().expect("crash preview");
    assert!(note.text.contains("after sign-out"));
    let crash = orca_diag::crash::read(&note.id).expect("crash report");
    let raw = std::fs::read_to_string(orca_diag::crash::folder().expect("crashes").join(note.id))
        .expect("note on disk");
    let log = std::fs::read_to_string(orca_diag::logfile::folder().expect("logs").join("orca.log"))
        .expect("log on disk");
    assert!(log.contains("before sign-out") && log.contains("after sign-out"));
    let profile = std::fs::read_to_string(folder.join("profile.json")).expect("profile");
    let preview = diag::logs_preview();
    assert!(preview.log.contains("before sign-out"));
    for (kind, text) in [
        ("profile", &profile),
        ("export", export),
        ("crash file", &raw),
        ("crash preview", &note.text),
        ("crash report", &crash.text),
        ("log", &log),
        ("log preview", &preview.log),
    ] {
        for marker in [
            "PrivateFront",
            "HiddenNick",
            "local-id",
            "K7VX4P",
            "Ab3dE9xYz012",
            "small.key",
            "tiny.value",
        ] {
            assert!(!text.contains(marker), "private test marker in {kind}");
        }
    }
}
