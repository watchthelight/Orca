// <wtl> project: orca | file: crates/app/src/friends_live.rs | author: watchthelight </wtl>
//! Run with ORCA_DEV_ACCOUNTS=off and ORCA_DEV_FRIENDS_AT set explicitly.
//! Each copy uses its own data folder. No player, Pod, or personal account is involved.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{App, Config, Host};

#[derive(Debug)]
struct Folder(PathBuf);

impl Host for Folder {
    fn data_dir(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }

    fn resource_dir(&self) -> Option<PathBuf> {
        None
    }

    fn exit(&self, _: i32) {}
}

fn open(folder: &Arc<Folder>) -> App {
    let config = Config { launched: Instant::now(), quiet_accounts: true };
    let app = App::new(folder.clone(), tokio::runtime::Handle::current(), config);
    app.friends().open(&app);
    app
}

async fn publish(app: &App, name: &str, online: bool) -> Result<String, String> {
    app.friends_set(true, online, false, Some(false), name.into(), 120)
        .await?
        .id
        .ok_or_else(|| "missing test id".into())
}

async fn check(viewer: &App, id: &str, online: Option<bool>, picture: &[u8]) -> Result<(), String> {
    let page = viewer.friends_list().await?;
    let visible = match page.friends.as_slice() {
        [] => None,
        [row]
            if row.friend.person.id == id
                && row.friend.person.has_picture != picture.is_empty() =>
        {
            Some(row.friend.online)
        }
        _ => return Err("unexpected friend or picture flag".into()),
    };
    if visible != online || !page.incoming.is_empty() || !page.outgoing.is_empty() {
        return Err("wrong presence or stale request".into());
    }
    if viewer.friends_picture(id.into()).await? != picture {
        return Err("wrong picture access or bytes".into());
    }
    Ok(())
}

async fn exercise(kai: &App, ren_dir: &Arc<Folder>, sam: &App) -> Result<(), String> {
    // The same 1x1 WebP as services/reports/test/friends.mjs.
    let image = data_encoding::BASE64
        .decode(b"UklGRiQAAABXRUJQVlA4IBgAAAAwAQCdASoBAAEAAwA0JaQAA3AA/vuUAAA=")
        .expect("fixture");
    let ren = open(ren_dir);
    kai.avatar_save("discord", &image)?;
    ren.avatar_save("discord", &image)?;
    let a = publish(kai, "Kai", true).await?;
    let b = publish(&ren, "Ren", true).await?;
    publish(sam, "Sam", false).await?;
    ren.friends_ask(Some(kai.friends_code().await?.code), None).await?;
    if !matches!(kai.friends_list().await?.incoming.as_slice(), [request] if request.id == b) {
        return Err("missing request".into());
    }
    kai.friends_answer(b.clone(), true).await?;
    check(kai, &b, Some(true), &image).await?;
    check(&ren, &a, Some(true), &image).await?;
    check(sam, &b, None, &[]).await?;
    println!("Accepted. Waiting for the disconnected client's heartbeat to expire.");
    drop(ren);
    tokio::time::sleep(Duration::from_secs(151)).await;
    check(kai, &b, Some(false), &image).await?;

    let ren = open(ren_dir);
    if ren.friends_state().id.as_ref() != Some(&b) {
        return Err("identity changed on reconnect".into());
    }
    ren.avatar_clear()?;
    publish(&ren, "Ren", true).await?;
    check(kai, &b, Some(true), &[]).await?;
    check(&ren, &a, Some(true), &image).await?;
    ren.avatar_save("discord", &image)?;
    publish(&ren, "Ren", false).await?;
    check(kai, &b, Some(false), &image).await?;
    check(sam, &b, None, &[]).await?;
    println!("Reconnected. Cleared and restored picture, then hid presence.");

    drop(ren);
    kai.friends_remove(b.clone()).await?;
    let ren = open(ren_dir);
    publish(&ren, "Ren", true).await?;
    check(kai, &b, None, &[]).await?;
    check(&ren, &a, None, &[]).await?;
    check(sam, &b, None, &[]).await?;
    println!("Both former friends and the stranger have no access after reconnect.");
    Ok(())
}

#[tokio::test]
#[ignore = "needs the Friends service and 151 seconds for presence to expire"]
async fn friends_reconnect() -> Result<(), String> {
    assert_eq!(std::env::var("ORCA_DEV_ACCOUNTS").as_deref(), Ok("off"));
    assert!(std::env::var_os("ORCA_DEV_FRIENDS_DIR").is_none());
    assert!(std::env::var_os("ORCA_DEV_DATA_DIR").is_none());
    let at = std::env::var("ORCA_DEV_FRIENDS_AT").expect("choose the service");
    assert!(at == format!("https://{}", orca_friends::HOST) || at.starts_with("http://127.0.0.1:"));
    let root = std::env::temp_dir().join(format!("orca-friends-{}", std::process::id()));
    std::fs::create_dir(&root).expect("new test directory");
    let [a, b, c] = ["a", "b", "c"].map(|name| Arc::new(Folder(root.join(name))));
    let kai = open(&a);
    let sam = open(&c);
    let heartbeat = tokio::spawn(crate::friends::run(kai.clone()));
    let result = exercise(&kai, &b, &sam).await;
    heartbeat.abort();
    let mut cleanup = Ok(());
    for app in [kai, open(&b), sam] {
        if let Err(why) = app.friends_forget().await {
            cleanup = Err(format!("test profile cleanup failed: {why}"));
        }
    }
    cleanup?;
    std::fs::remove_dir_all(root).expect("remove temporary profiles");
    result
}
