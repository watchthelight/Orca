// <wtl> project: orca | file: crates/app/src/liminal_tests.rs | author: watchthelight </wtl>
//! The tests of liminal.rs. The fixtures are what the site's data service answered on
//! 2026-12-17 for the two public test profiles, with the ids made up, the pictures' addresses
//! made up, and anything that is not ASCII, a biography and the pronouns taken out
//! (crates/app/fixtures/liminal).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

const A_PROFILE: &str = include_str!("../fixtures/liminal/sameoldshell.profile.json");
const A_SYSTEMS: &str = include_str!("../fixtures/liminal/sameoldshell.systems.json");
const A_MEMBERS: &str = include_str!("../fixtures/liminal/sameoldshell.members.json");
const A_FRONT: &str = include_str!("../fixtures/liminal/sameoldshell.front.json");
const B_PROFILE: &str = include_str!("../fixtures/liminal/geministarlights.profile.json");
const B_SYSTEMS: &str = include_str!("../fixtures/liminal/geministarlights.systems.json");
const B_MEMBERS: &str = include_str!("../fixtures/liminal/geministarlights.members.json");
const B_FRONT: &str = include_str!("../fixtures/liminal/geministarlights.front.json");

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).expect("a fixture is JSON")
}

#[test]
fn fixtures_are_ascii() {
    for text in [A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT, B_PROFILE, B_SYSTEMS, B_MEMBERS, B_FRONT]
    {
        assert!(text.is_ascii());
    }
}

#[test]
fn a_profile_address_gives_its_name() {
    let name = |text: &str| parse_profile_url(text);
    for good in [
        "https://liminaldid.com/public/geministarlights/",
        "https://liminaldid.com/public/geministarlights",
        "liminaldid.com/public/GeminiStarlights",
        "http://www.liminaldid.com/public/geministarlights?x=1#top",
        "https://liminaldid.com/geministarlights/",
        "  geministarlights ",
    ] {
        assert_eq!(name(good).as_deref(), Some("geministarlights"), "{good}");
    }
    assert_eq!(name("liminaldid.com/sameoldshell/").as_deref(), Some("sameoldshell"));
    assert_eq!(name("a.b_c-d").as_deref(), Some("a.b_c-d"));
    for bad in [
        "",
        "   ",
        "https://liminaldid.com/",
        "https://liminaldid.com/public/",
        "https://liminaldid.com/privacy",
        "https://liminaldid.com/public",
        "https://liminaldid.com/app/home",
        "https://liminaldid.com/public/a/b",
        "https://example.org/public/geministarlights",
        "https://liminaldid.com.evil.example/public/geministarlights",
        "https://evil.example/liminaldid.com/geministarlights",
        "https://liminaldid.com/public/a%20b",
        "two words",
        ".hidden",
        "https://liminaldid.com\u{40}evil.example/public/x",
        "javascript:alert(1)",
    ] {
        assert_eq!(name(bad), None, "{bad:?}");
    }
    assert_eq!(name(&"a".repeat(41)), None);
}

#[test]
fn nicknames_are_split_at_commas() {
    assert_eq!(nicknames("Ry, Ryan, Seb"), ["Ry", "Ryan", "Seb"]);
    assert_eq!(nicknames(" , ,"), Vec::<String>::new());
    assert_eq!(nicknames(""), Vec::<String>::new());
    assert_eq!(nicknames("Liu'Er"), ["Liu'Er"]);
}

#[test]
fn pictures_come_only_from_hosts_members_pictures_are_kept_at() {
    for yes in [
        "https://media.liminaldid.com/a.webp",
        "https://cdn.pluralkit.me/images/ko/x.png",
        "https://cdn1.pluralspace.app/banners/x.png",
    ] {
        assert!(picture_host_allowed(yes), "{yes}");
    }
    for no in [
        "http://media.liminaldid.com/a.webp",
        "https://liminaldid.com.evil.example/a.webp",
        "https://evil.example/liminaldid.com/a.webp",
        "https://user\u{40}media.liminaldid.com/a.webp",
        "https://media.liminaldid.com:8443/a.webp",
        "https://127.0.0.1/a.webp",
        "https://notpluralkit.me/a.png",
        "file:///c:/x.png",
        "",
    ] {
        assert!(!picture_host_allowed(no), "{no}");
    }
}

#[test]
fn the_fixtures_read_as_the_two_systems() {
    let row = read_profile(&json_of(A_PROFILE), "sameoldshell").expect("read").expect("public");
    assert_eq!(row.system_name, "Silly Goose Squad");
    assert!(!row.system_id.is_empty());
    let members = read_members(&json_of(A_MEMBERS)).expect("members");
    assert_eq!(members.len(), 6);
    let colt = members.iter().find(|m| m.name == "Colt").expect("Colt");
    assert_eq!(colt.nicknames, ["Ry", "Ryan", "Seb", "March", "Driver"]);
    let blurry = members.iter().find(|m| m.name == "Blurry").expect("Blurry");
    assert!(blurry.nicknames.is_empty() && blurry.picture.is_none());
    let front = read_front(&json_of(A_FRONT)).expect("front");
    assert!(front.shared);
    assert_eq!(front.fronters.len(), 1);
    assert_eq!(front.fronters[0].member.name, "Mihou");
    let snapshot = join(&row, "sameoldshell", members, front);
    let now = snapshot.first_fronter().expect("somebody fronts");
    assert_eq!(now.member.name, "Mihou");
    // The front answer has no nicknames: they come from the member list.
    assert_eq!(now.member.nicknames, ["Macaque"]);
    assert!(now.member.picture.is_some());

    let row = read_profile(&json_of(B_PROFILE), "geministarlights").expect("read").expect("public");
    assert_eq!(row.display_name, "Gemini");
    let members = read_members(&json_of(B_MEMBERS)).expect("members");
    assert_eq!(members.len(), 4);
    let front = read_front(&json_of(B_FRONT)).expect("front");
    let snapshot = join(&row, "geministarlights", members, front);
    let now = snapshot.first_fronter().expect("somebody fronts");
    assert_eq!(now.member.name, "Sage");
    assert_eq!(now.member.nicknames.len(), 5);
}

#[test]
fn what_is_not_public_is_not_read() {
    let mut row = json_of(A_PROFILE);
    assert!(read_profile(&row, "someone-else").expect("read").is_none());
    row["public_profile_enabled"] = json!(false);
    assert!(read_profile(&row, "sameoldshell").expect("read").is_none());
    assert!(read_profile(&Value::Null, "x").expect("read").is_none());
    let mut members = json_of(A_MEMBERS);
    members[0]["visibility"] = json!("friends");
    members[1]["deleted_at"] = json!("2026-12-01T00:00:00+00:00");
    assert_eq!(read_members(&members).expect("members").len(), 4);
    let off = json!({"enabled": false, "fronters": [{"id": "x", "name": "Hidden"}]});
    let front = read_front(&off).expect("front");
    assert!(!front.shared && front.fronters.is_empty());
}

#[test]
fn those_fronting_come_before_those_near_the_front() {
    let value = json!({"enabled": true, "fronters": [
        {"id": "1", "name": "Near", "presence_type": "near-front"},
        {"id": "2", "name": "Front", "presence_type": "fronting"},
        {"id": "3", "name": "Also", "presence_type": "fronting"},
        {"name": "No id"},
    ]});
    let names: Vec<_> =
        read_front(&value).expect("front").fronters.into_iter().map(|f| f.member.name).collect();
    assert_eq!(names, ["Front", "Also", "Near"]);
}

#[test]
fn a_changed_shape_is_a_failure_and_not_a_guess() {
    assert!(matches!(read_front(&json!({"fronters": []})), Err(Failure::Shape(_))));
    assert!(matches!(read_front(&json!({"enabled": true})), Err(Failure::Shape(_))));
    assert!(matches!(read_members(&json!({"rows": []})), Err(Failure::Shape(_))));
    assert!(matches!(read_systems(&json!("no")), Err(Failure::Shape(_))));
    assert!(matches!(read_profile(&json!({"id": 1}), "x"), Err(Failure::Shape(_))));
    let no_system = json!({"username": "x", "public_profile_enabled": true});
    assert!(matches!(read_profile(&no_system, "x"), Err(Failure::Shape(_))));
}

#[test]
fn the_data_service_is_found_in_the_sites_own_script() {
    let page = r#"<html><script type="module" crossorigin src="/assets/index-AbC123.js"></script>"#;
    assert_eq!(script_in(page).as_deref(), Some("/assets/index-AbC123.js"));
    assert_eq!(script_in("<html></html>"), None);
    assert_eq!(script_in(r#"src="/assets/../x.js""#), None);
    let script = "a=`https://example.org/x`,b=`https://abcdefgh.supabase.co`,k=`sb_publishable_ABCDEFGHIJKLMNOPQRSTUV-_x`;";
    let service = service_in(script).expect("found");
    assert_eq!(service.api, "https://abcdefgh.supabase.co");
    assert_eq!(service.key, "sb_publishable_ABCDEFGHIJKLMNOPQRSTUV-_x");
    assert_eq!(service_in("nothing here"), None);
    assert_eq!(service_in("sb_publishable_ABCDEFGHIJKLMNOPQRSTUV only the key"), None);
}

// ---- A site made up on the loopback address ------------------------------------------------

#[derive(Default)]
struct Site {
    answers: HashMap<String, (u16, String)>,
    hits: Vec<String>,
    keyless: usize,
}

type Shared = Arc<Mutex<Site>>;

async fn serve(listener: TcpListener, site: Shared) {
    loop {
        let Ok((mut socket, _)) = listener.accept().await else { return };
        let site = Arc::clone(&site);
        tokio::spawn(async move {
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];
            let head_end = loop {
                let Ok(count) = socket.read(&mut chunk).await else { return };
                if count == 0 {
                    return;
                }
                raw.extend_from_slice(&chunk[..count]);
                if let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    break at + 4;
                }
            };
            let head = String::from_utf8_lossy(&raw[..head_end]).to_string();
            let length = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase().strip_prefix("content-length:").map(str::to_owned)
                })
                .and_then(|n| n.trim().parse::<usize>().ok())
                .unwrap_or(0);
            while raw.len() < head_end + length {
                let Ok(count) = socket.read(&mut chunk).await else { return };
                if count == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..count]);
            }
            let mut words = head.split_whitespace();
            let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
            let path = target.split('?').next().unwrap_or("");
            let has_key = head.to_ascii_lowercase().contains("\r\napikey: ");
            let key = format!("{method} {path}");
            let (status, body) = {
                let mut site = site.lock().expect("lock");
                site.hits.push(key.clone());
                if path.starts_with("/rest/") && !has_key {
                    site.keyless += 1;
                }
                site.answers.get(&key).cloned().unwrap_or((404, "{}".to_owned()))
            };
            let text = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(text.as_bytes()).await;
            let _ = socket.shutdown().await;
        });
    }
}

async fn made_up_site(
    profile: &str,
    systems: &str,
    members: &str,
    front: &str,
) -> (String, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let origin = format!("http://{}", listener.local_addr().expect("address"));
    let site: Shared = Arc::default();
    {
        let mut site = site.lock().expect("lock");
        let mut put = |key: &str, body: &str| {
            site.answers.insert(key.to_owned(), (200, body.to_owned()));
        };
        put("GET /rest/v1/profiles", profile);
        put("POST /rest/v1/rpc/public_profile_systems", systems);
        put("POST /rest/v1/rpc/get_shared_members", members);
        put("POST /rest/v1/rpc/get_public_fronting", front);
    }
    tokio::spawn(serve(listener, Arc::clone(&site)));
    (origin, site)
}

fn reader_of(origin: &str) -> Reader {
    let service =
        Service { api: origin.to_owned(), key: "sb_publishable_made_up_for_a_test".to_owned() };
    Reader::at(origin, None, Some(service)).expect("a reader")
}

fn count(site: &Shared, what: &str) -> usize {
    site.lock().expect("lock").hits.iter().filter(|hit| hit.ends_with(what)).count()
}

#[tokio::test]
async fn a_whole_reading_asks_four_things_and_a_front_reading_one() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    let reader = reader_of(&origin);
    let snapshot = reader.read_all("sameoldshell").await.expect("read");
    assert_eq!(snapshot.system_name, "Silly Goose Squad");
    assert_eq!(snapshot.members.len(), 6);
    assert_eq!(snapshot.first_fronter().expect("front").member.name, "Mihou");
    assert_eq!(site.lock().expect("lock").hits.len(), 4);
    assert_eq!(site.lock().expect("lock").keyless, 0, "every request carries the page's key");

    // Somebody else steps forward: only the front is asked.
    let mut other = json_of(A_FRONT);
    other["fronters"][0]["id"] = json!(snapshot.members[0].id);
    other["fronters"][0]["name"] = json!(snapshot.members[0].name);
    site.lock()
        .expect("lock")
        .answers
        .insert("POST /rest/v1/rpc/get_public_fronting".into(), (200, other.to_string()));
    let again = reader.read_front(&snapshot).await.expect("front");
    assert_eq!(again.first_fronter().expect("front").member.name, snapshot.members[0].name);
    assert_eq!(again.members, snapshot.members);
    assert_eq!(site.lock().expect("lock").hits.len(), 5);
}

#[tokio::test]
async fn a_name_with_no_public_profile_is_said_to_be_so() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    site.lock()
        .expect("lock")
        .answers
        .insert("GET /rest/v1/profiles".into(), (406, "{\"code\":\"PGRST116\"}".into()));
    let reader = reader_of(&origin);
    assert_eq!(reader.read_all("nobody").await, Err(Failure::NotPublic));
    // A name that cannot be one is not even asked for.
    let before = site.lock().expect("lock").hits.len();
    assert_eq!(reader.read_all("../x").await, Err(Failure::NotPublic));
    assert_eq!(site.lock().expect("lock").hits.len(), before);
}

#[tokio::test]
async fn a_site_that_changed_gives_a_failure_and_the_last_picture_stays() {
    let (origin, site) = made_up_site(B_PROFILE, B_SYSTEMS, B_MEMBERS, B_FRONT).await;
    let reader = reader_of(&origin);
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let liminal = Liminal::new(move || {
        seen.fetch_add(1, Ordering::Relaxed);
    });
    liminal.connect(Some("geministarlights"));
    assert_eq!(liminal.state().status, Status::Waiting);
    let first = reader.read_all("geministarlights").await;
    assert!(liminal.record("geministarlights", liminal.state().version, first));
    let good = liminal.state();
    assert_eq!(good.status, Status::Synced);
    let told = calls.load(Ordering::Relaxed);

    // Liminal renames a field. The answer is read for what it holds and nothing else.
    site.lock().expect("lock").answers.insert(
        "POST /rest/v1/rpc/get_public_fronting".into(),
        (200, json!({"on": true, "who": []}).to_string()),
    );
    let snapshot = good.snapshot.clone().expect("a picture");
    let second = reader.read_front(&snapshot).await;
    assert!(matches!(second, Err(Failure::Shape(_))));
    assert!(!liminal.record("geministarlights", liminal.state().version, second.clone()));
    // The first failure marks the snapshot as cached. Repeats do not notify again.
    assert!(!liminal.record("geministarlights", liminal.state().version, second));
    let after = liminal.state();
    assert_eq!(after.snapshot, good.snapshot);
    assert_eq!(after.status, Status::Quiet);
    assert_eq!(after.version, good.version + 1);
    assert_eq!(calls.load(Ordering::Relaxed), told + 1);
    assert!(liminal.0.logged[1].load(Ordering::Relaxed));

    // The service goes away: the same.
    assert!(!liminal.record("geministarlights", liminal.state().version, Err(Failure::Network)));
    assert_eq!(liminal.state().snapshot, good.snapshot);
    assert_eq!(calls.load(Ordering::Relaxed), told + 1);
}

#[tokio::test]
async fn a_first_reading_that_fails_says_nothing_either() {
    let liminal = Liminal::new(|| {});
    liminal.connect(Some("sameoldshell"));
    assert!(!liminal.record("sameoldshell", liminal.state().version, Err(Failure::Shape("x"))));
    let state = liminal.state();
    assert_eq!(state.status, Status::Quiet);
    assert!(state.snapshot.is_none());
    // A reading for a profile that was left meanwhile is dropped.
    liminal.connect(Some("other"));
    let snapshot = join(
        &ProfileRow { system_id: "s".into(), system_name: "S".into(), display_name: "D".into() },
        "sameoldshell",
        Vec::new(),
        Front { shared: false, fronters: Vec::new() },
    );
    assert!(!liminal.record("sameoldshell", liminal.state().version, Ok(snapshot)));
    assert!(liminal.state().snapshot.is_none());
}

#[tokio::test]
async fn the_worker_reads_when_connected_and_keeps_a_cache() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    let folder = std::env::temp_dir().join(format!("orca-liminal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let liminal = Liminal::new(|| {});
    liminal.start(
        &tokio::runtime::Handle::current(),
        reader_of(&origin),
        Some(folder.clone()),
        Arc::new(Made::new(Vec::new())),
    );
    liminal.connect(Some("sameoldshell"));
    let mut waited = 0;
    while liminal.state().status != Status::Synced {
        tokio::time::sleep(Duration::from_millis(25)).await;
        waited += 1;
        assert!(waited < 400, "the worker did not read");
    }
    assert_eq!(
        liminal.state().snapshot.expect("read").first_fronter().expect("front").member.name,
        "Mihou"
    );
    assert_eq!(count(&site, "get_public_fronting"), 1);

    // Another start: the cache shows before anything is asked.
    let again = Liminal::new(|| {});
    *again.0.folder.lock().expect("lock") = Some(folder.clone());
    again.connect(Some("sameoldshell"));
    assert_eq!(again.state().status, Status::Waiting);
    assert!(again.state().snapshot.is_some());
    let previous = again.state().version;
    again.connect(Some("sameoldshell"));
    assert!(!again.record("sameoldshell", previous, Err(Failure::NotPublic)));
    assert!(again.state().snapshot.is_some());
    assert!(!again.record("sameoldshell", again.state().version, Err(Failure::NotPublic)));
    assert!(read_cache(&folder).is_none());
    again.connect(Some("sameoldshell"));
    assert!(again.state().snapshot.is_none());
    write_cache(&folder, liminal.state().snapshot.as_ref());
    // The cache of another profile does not show.
    again.connect(Some("geministarlights"));
    assert!(again.state().snapshot.is_none());
    // Disconnecting forgets it.
    again.connect(None);
    assert_eq!(again.state().status, Status::Off);
    assert!(read_cache(&folder).is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[tokio::test]
async fn discovery_distinguishes_unavailable_pages_from_a_missing_script() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    let reader = Reader::at(&origin, None, None).expect("reader");
    for (app, home, expected) in [
        (503, 503, Failure::Network),
        (503, 200, Failure::Network),
        (200, 503, Failure::Network),
        (200, 200, Failure::Shape("no script in the application page")),
    ] {
        {
            let mut site = site.lock().expect("lock");
            for (path, status) in [("GET /app", app), ("GET /", home)] {
                site.answers.insert(path.into(), (status, "<html></html>".into()));
            }
        }
        assert_eq!(reader.discover().await.err(), Some(expected));
    }
}

#[tokio::test]
async fn the_service_is_found_through_the_application_page_when_the_front_page_is_plain() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    {
        let mut site = site.lock().expect("lock");
        let mut put = |key: &str, body: &str| {
            site.answers.insert(key.to_owned(), (200, body.to_owned()));
        };
        // Shaped like the live site on 2026-12-17: a landing page with no application script
        // at `/`, the script on `/app`. Names, address and key are made up.
        put("GET /", "<html><script src=\"/site.js\"></script></html>");
        put(
            "GET /app",
            "<html><script type=\"module\" crossorigin src=\"/assets/index-Made1.js\"></script>",
        );
        put(
            "GET /assets/index-Made1.js",
            "var a=\"https://madeupproject.supabase.co\",k=\"sb_publishable_MadeUpKey_123456789\";",
        );
    }
    let reader = Reader::at(&origin, None, None).expect("reader");
    let found = reader.discover().await.expect("found");
    assert_eq!(found.api, "https://madeupproject.supabase.co");
    assert_eq!(found.key, "sb_publishable_MadeUpKey_123456789");
}

/// A window that answers from a list, the last answer for ever.
struct Made(Mutex<Vec<WindowAnswer>>, Arc<AtomicUsize>);

impl Made {
    fn new(answers: Vec<WindowAnswer>) -> Self {
        Self(Mutex::new(answers), Arc::default())
    }
}

impl Window for Made {
    fn signed_in(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        self.1.fetch_add(1, Ordering::Relaxed);
        Box::pin(async {})
    }

    fn read(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = WindowAnswer> + Send + '_>> {
        let mut list = self.0.lock().expect("lock");
        let answer = if list.len() > 1 {
            list.remove(0)
        } else {
            list.first().cloned().unwrap_or(WindowAnswer::Closed)
        };
        Box::pin(async move { answer })
    }
}

fn own_members() -> Value {
    json!([
        {"id": "m1", "name": "Sage", "aka": "Kitty, Nebula", "avatar_url": null,
         "color": "#d9b9f9", "currently_fronting": true, "presence_type": "fronting",
         "deleted_at": null},
        {"id": "m2", "name": "Private One", "aka": "", "avatar_url": null, "color": null,
         "currently_fronting": true, "presence_type": "co-conscious", "deleted_at": null},
        {"id": "m3", "name": "Gone", "aka": null, "avatar_url": null, "color": null,
         "currently_fronting": true, "presence_type": "fronting",
         "deleted_at": "2026-12-01T00:00:00+00:00"},
        {"id": "m4", "name": "Alex", "aka": "", "avatar_url": null, "color": null,
         "currently_fronting": false, "presence_type": null, "deleted_at": null}
    ])
}

fn own_front() -> Value {
    json!([{"member_id": "m1", "started_at": "2026-12-17T10:00:00+00:00"},
           {"member_id": "m2", "started_at": "2026-12-17T09:00:00+00:00"}])
}

#[test]
fn the_window_gives_every_member_that_is_not_deleted_and_those_fronting_in_order() {
    let snapshot =
        snapshot_from_window(&own_members(), &own_front(), "geministarlights").expect("read");
    assert!(snapshot.from_window && snapshot.shares_front);
    let names: Vec<_> = snapshot.members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Sage", "Private One", "Alex"]);
    // The one that fronts comes before the one near the front, though that began earlier.
    let fronting: Vec<_> = snapshot.fronting.iter().map(|f| f.member.name.as_str()).collect();
    assert_eq!(fronting, ["Sage", "Private One"]);
    assert_eq!(snapshot.first_fronter().expect("front").member.nicknames, ["Kitty", "Nebula"]);
    assert!(matches!(snapshot_from_window(&json!("no"), &json!([]), "x"), Err(Failure::Shape(_))));
    assert!(matches!(
        snapshot_from_window(&json!([{"x": 1}]), &json!([]), "x"),
        Err(Failure::Shape(_))
    ));
    assert!(snapshot_from_window(&json!([]), &Value::Null, "x").expect("empty").members.is_empty());
}

async fn until(liminal: &Liminal, what: impl Fn(&State) -> bool) {
    let mut waited = 0;
    while !what(&liminal.state()) {
        tokio::time::sleep(Duration::from_millis(25)).await;
        waited += 1;
        assert!(waited < 400, "the worker did not get there: {:?}", liminal.state().sign);
    }
}

#[test]
fn window_details_stay_out_of_debug_messages_even_on_a_late_reply() {
    let members = own_members();
    let front = own_front();
    let snapshot = snapshot_from_window(&members, &front, "PrivateSystem").expect("snapshot");
    let answer = WindowAnswer::Signed { members, front };
    let liminal = Liminal::new(|| {});
    liminal.hold(snapshot.clone());
    let version = liminal.state().version;
    assert!(liminal.set_shared_name(Some(version)));
    let before = liminal.state();
    assert!(liminal.set_window_picture(before.window_session, Some(b"abc")));
    let held = liminal.state();
    liminal.sign_out();
    let member = snapshot.first_fronter().expect("front");
    for text in [
        format!("{answer:?}"),
        format!("{snapshot:?}"),
        format!("{held:?}"),
        format!("{member:?}"),
        format!("{:?}", member.member),
    ] {
        for private in ["PrivateSystem", "Sage", "Private One", "Kitty", "97, 98, 99"] {
            assert!(!text.contains(private), "private field in diagnostic text");
        }
    }
}

#[tokio::test]
async fn a_signed_in_window_gives_the_whole_system_and_the_site_is_not_asked() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    let window = Made::new(vec![
        WindowAnswer::Closed,
        WindowAnswer::NotYet,
        WindowAnswer::Signed { members: own_members(), front: own_front() },
    ]);
    let minimized = Arc::clone(&window.1);
    let liminal = Liminal::new(|| {});
    let folder = std::env::temp_dir().join(format!("orca-window-cache-{}", std::process::id()));
    std::fs::create_dir(&folder).expect("fresh cache folder");
    liminal.start(
        &tokio::runtime::Handle::current(),
        reader_of(&origin),
        Some(folder.clone()),
        Arc::new(window),
    );
    liminal.sign_in();
    assert_eq!(liminal.state().sign, Sign::Closed);
    until(&liminal, |state| state.sign == Sign::On).await;
    // Found signed in: the window is told once, to go out of the way.
    for _ in 0..100 {
        if minimized.load(Ordering::Relaxed) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(minimized.load(Ordering::Relaxed), 1);
    let state = liminal.state();
    assert_eq!(state.status, Status::Synced);
    let snapshot = state.snapshot.expect("a picture");
    assert!(snapshot.from_window);
    assert_eq!(snapshot.members.len(), 3, "a member that is not public is there");
    assert!(!folder.join(CACHE_FILE).exists());
    assert_eq!(site.lock().expect("lock").hits.len(), 0, "Orca asked the site nothing");

    // Sign out lets go of what came from the window and leaves it at that.
    liminal.sign_out();
    let after = liminal.state();
    assert_eq!(after.sign, Sign::Off);
    assert!(after.snapshot.is_none());
    assert_eq!(after.status, Status::Off);
    std::fs::remove_dir(folder).expect("sign-out left the cache folder empty");
}

#[tokio::test]
async fn a_window_that_closes_takes_its_members_with_it_and_the_public_profile_stays() {
    let (origin, _site) = made_up_site(B_PROFILE, B_SYSTEMS, B_MEMBERS, B_FRONT).await;
    let window = Made::new(vec![
        WindowAnswer::Signed { members: own_members(), front: own_front() },
        WindowAnswer::Closed,
    ]);
    let liminal = Liminal::new(|| {});
    liminal.start(&tokio::runtime::Handle::current(), reader_of(&origin), None, Arc::new(window));
    liminal.sign_in();
    until(&liminal, |state| state.sign == Sign::On).await;
    // The window answers "closed" at its next reading, a wake later.
    liminal.connect(Some("geministarlights"));
    until(&liminal, |state| state.sign == Sign::Closed).await;
    until(&liminal, |state| state.snapshot.as_ref().is_some_and(|s| !s.from_window)).await;
    let state = liminal.state();
    assert_eq!(state.snapshot.expect("public").members.len(), 4);
}

#[tokio::test]
async fn asking_for_the_window_twice_changes_nothing() {
    let liminal = Liminal::new(|| {});
    liminal.sign_in();
    let version = liminal.state().version;
    liminal.sign_in();
    assert_eq!(liminal.state().version, version);
    assert_eq!(liminal.state().sign, Sign::Closed);
}

#[tokio::test]
async fn a_picture_over_the_limit_is_not_taken() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = format!("http://{}/big.webp", listener.local_addr().expect("address"));
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else { return };
            tokio::spawn(async move {
                let mut buffer = [0u8; 1024];
                let _ = socket.read(&mut buffer).await;
                let body = vec![0u8; MAX_PICTURE_BYTES + 1];
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    let reader = Reader::at(&address, None, None).expect("reader");
    assert!(matches!(reader.picture(&address).await, Err(Failure::Shape(_))));
    // On the real site's origin the host list holds: a loopback address is refused outright.
    let real = Reader::at(ORIGIN, None, None).expect("reader");
    assert!(matches!(real.picture(&address).await, Err(Failure::Shape("picture host"))));
}

/// A front answer shaped like the site's, for the members of the first fixture by number.
fn front_of(members: &[(u8, &str)]) -> String {
    let each: Vec<Value> = members
        .iter()
        .map(|(n, name)| {
            json!({
                "id": format!("00000000-0000-4000-8000-a3000000000{n}"),
                "name": name,
                "color": "#7f26ac",
                "since": "2026-12-16T16:01:28.561+00:00",
                "avatar_url": format!("https://media.liminaldid.com/fixture-00{n}.webp"),
                "presence_type": "fronting",
            })
        })
        .collect();
    json!({"enabled": true, "fronters": each}).to_string()
}

#[tokio::test]
async fn the_worker_follows_a_front_that_changes_in_one_reading_each() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    let first = front_of(&[(2, "Mihou"), (1, "Colt")]);
    site.lock()
        .expect("lock")
        .answers
        .insert("POST /rest/v1/rpc/get_public_fronting".to_owned(), (200, first));
    let liminal = Liminal::new(|| {});
    *liminal.0.every.lock().expect("lock") = Some(Duration::from_millis(150));
    liminal.start(
        &tokio::runtime::Handle::current(),
        reader_of(&origin),
        None,
        Arc::new(Made::new(Vec::new())),
    );
    liminal.connect(Some("sameoldshell"));
    let names = |state: &State| -> Vec<String> {
        state
            .snapshot
            .as_ref()
            .map(|s| s.fronting.iter().map(|f| f.member.name.clone()).collect())
            .unwrap_or_default()
    };
    until(&liminal, |state| names(state) == ["Mihou", "Colt"]).await;
    let version = liminal.state().version;
    assert!(liminal.set_shared_name(Some(version)));
    assert_eq!(liminal.shared_name().as_deref(), Some("Mihou + Colt"));
    assert!(!liminal.set_shared_name(Some(version)));
    // The same answer again and again: nothing changes for the listener.
    let reads = count(&site, "get_public_fronting");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(count(&site, "get_public_fronting") > reads, "the front was read again");
    assert_eq!(liminal.state().version, version, "an unchanged reading is not a change");

    // Somebody leaves, then somebody joins: each is seen by the next reading of the front, and
    // that reading asks for the front only (no members, no profile).
    let others = |site: &Shared| count(site, "get_shared_members") + count(site, "profiles");
    let others_before = others(&site);
    for (answer, expected) in [
        (front_of(&[(2, "Mihou")]), vec!["Mihou"]),
        (front_of(&[(2, "Mihou"), (3, "Simon")]), vec!["Mihou", "Simon"]),
        (front_of(&[(3, "Simon"), (2, "Mihou"), (4, "Six")]), vec!["Simon", "Mihou", "Six"]),
    ] {
        site.lock()
            .expect("lock")
            .answers
            .insert("POST /rest/v1/rpc/get_public_fronting".to_owned(), (200, answer));
        until(&liminal, |state| names(state) == expected).await;
        let current = liminal.state().version;
        assert!(current > version);
        assert!(liminal.set_shared_name(Some(current)));
        assert_eq!(liminal.shared_name(), Some(expected.join(" + ")));
        assert!(!liminal.set_shared_name(Some(version)));
    }
    assert_eq!(others(&site), others_before, "a change of front is one call");
}

#[test]
fn a_live_front_log_includes_members_with_stale_flags_once() {
    let mut rows = own_members();
    rows[1]["currently_fronting"] = json!(false);
    let front = json!([
        {"member_id":"m1","started_at":"2026-12-17T10:00:00Z"},
        {"member_id":"m1","started_at":"2026-12-17T10:00:00Z"},
        {"member_id":"m2"},
        {"member_id":"m3"},
        {"member_id":"unknown"}
    ]);
    let held = snapshot_from_window(&rows, &front, "").expect("snapshot");
    let ids: Vec<_> = held.fronting.iter().map(|f| f.member.id.as_str()).collect();
    assert_eq!(ids, ["m1", "m2"]);
}

#[test]
fn an_active_member_on_a_later_page_is_seen() {
    let rows: Vec<_> = (0..=1000).map(|i| json!({"id":i.to_string(),"name":"Test"})).collect();
    let held =
        snapshot_from_window(&json!(rows), &json!([{"member_id":"1000"}]), "").expect("snapshot");
    assert_eq!(held.first_fronter().expect("active").member.id, "1000");
}

#[tokio::test]
async fn an_expired_window_rejects_late_pictures_even_after_the_same_members_return() {
    let liminal = Liminal::new(|| {});
    liminal.connect(Some("public"));
    liminal.sign_in();
    let signed = WindowAnswer::Signed { members: own_members(), front: own_front() };
    let window = Made::new(vec![signed.clone(), WindowAnswer::NotYet, signed]);
    liminal.window_step(&window, liminal.state().version).await;
    let session = liminal.state().window_session;
    let version = liminal.state().version;
    assert!(liminal.set_shared_name(Some(version)));
    assert_eq!(liminal.shared_name().as_deref(), Some("Sage + Private One"));
    assert!(liminal.set_window_picture(session, Some(b"temporary")));
    assert!(liminal.window_picture().is_some());

    liminal.window_step(&window, liminal.state().version).await;
    let expired = liminal.state();
    assert_eq!(expired.sign, Sign::Waiting);
    assert_eq!(expired.username.as_deref(), Some("public"));
    assert!(expired.snapshot.is_none());
    assert!(liminal.shared_name().is_none());
    assert!(liminal.window_picture().is_none());
    assert!(!liminal.set_window_picture(session, Some(b"late")));

    liminal.window_step(&window, expired.version).await;
    let renewed = liminal.state();
    assert_eq!(renewed.sign, Sign::On);
    assert_ne!(renewed.window_session, session);
    assert!(!liminal.set_shared_name(Some(version)));
    assert!(liminal.shared_name().is_none());
    assert!(!liminal.set_window_picture(session, Some(b"late")));
    assert!(liminal.window_picture().is_none());
}

/// Check the label in memory only. No Pod, Friends, files or member data in test output.
#[tokio::test]
#[ignore = "needs two members fronting in the dedicated Liminal window"]
async fn live_liminal_cofront_name() {
    let liminal = Liminal::new(|| {});
    liminal.sign_in();
    liminal.window_step(&OrcaWindow, liminal.state().version).await;
    let state = liminal.state();
    assert_eq!(state.sign, Sign::On, "no signed-in window");
    let snapshot = state.snapshot.expect("signed-in snapshot");
    let [first, second] = snapshot.fronting.as_slice() else {
        panic!("requires exactly two active members");
    };
    let expected = format!("{} + {}", first.member.name.trim(), second.member.name.trim());
    assert!(expected.chars().count() <= orca_protocol::validate::MAX_NAME_CHARS);
    assert!(expected.len() <= orca_protocol::validate::MAX_NAME_BYTES);
    assert!(liminal.shared_name().is_none());
    assert!(liminal.set_shared_name(Some(state.version)));
    assert!(liminal.shared_name().as_deref() == Some(expected.as_str()), "wrong co-front name");
    liminal.sign_out();
    assert!(liminal.shared_name().is_none());
}

/// Only the dedicated Orca window. No member data in the output or on disk.
#[tokio::test]
#[ignore = "opens the Liminal window and needs an existing test sign-in"]
async fn live_liminal_window_sign_in() {
    use orca_players::attach::liminal_window;
    let already_open = liminal_window::reachable().await;
    if !already_open {
        orca_players::open_liminal_window().await.expect("open Liminal");
        for _ in 0..40 {
            if liminal_window::reachable().await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
    let liminal = Liminal::new(|| {});
    liminal.sign_in();
    liminal.window_step(&OrcaWindow, liminal.state().version).await;
    if !already_open && liminal_window::reachable().await {
        liminal_window::close().await.expect("close the test window");
    }
    let state = liminal.state();
    assert_eq!(state.sign, Sign::On, "no signed-in system available");
    assert!(state.snapshot.is_some_and(|s| s.from_window && !s.members.is_empty()));
    liminal.sign_out();
    assert!(liminal.state().snapshot.is_none());
    assert_eq!(liminal.state().sign, Sign::Off);
}

#[tokio::test]
async fn a_window_with_only_deleted_members_is_no_longer_signed_in() {
    let liminal = Liminal::new(|| {});
    liminal.sign_in();
    let window = Made::new(vec![
        WindowAnswer::Signed { members: own_members(), front: own_front() },
        WindowAnswer::Signed {
            members: json!([{"id":"m1", "name":"Removed", "deleted_at":"2026-12-01"}]),
            front: own_front(),
        },
    ]);
    liminal.window_step(&window, liminal.state().version).await;
    let session = liminal.state().window_session;
    assert!(liminal.set_window_picture(session, Some(b"temporary")));
    liminal.window_step(&window, liminal.state().version).await;
    let state = liminal.state();
    assert_eq!(state.sign, Sign::Waiting);
    assert!(state.snapshot.is_none());
    assert!(liminal.window_picture().is_none());
    assert!(!liminal.set_window_picture(session, Some(b"late")));
}

#[tokio::test]
async fn a_bad_window_read_drops_the_signed_in_identity() {
    let liminal = Liminal::new(|| {});
    liminal.connect(Some("public"));
    liminal.sign_in();
    let window = Made::new(vec![
        WindowAnswer::Signed { members: own_members(), front: own_front() },
        WindowAnswer::Signed { members: json!([{}]), front: json!([]) },
    ]);
    liminal.window_step(&window, liminal.state().version).await;
    let state = liminal.state();
    assert_eq!(state.sign, Sign::On);
    assert_eq!(state.snapshot.expect("signed in").username, "");
    liminal.window_step(&window, state.version).await;
    assert!(liminal.state().snapshot.is_none());
    assert_ne!(liminal.state().sign, Sign::On);
}

#[tokio::test]
async fn a_closed_window_does_not_accelerate_public_polling() {
    let (origin, site) = made_up_site(A_PROFILE, A_SYSTEMS, A_MEMBERS, A_FRONT).await;
    let liminal = Liminal::new(|| {});
    liminal.connect(Some("sameoldshell"));
    liminal.sign_in();
    liminal.start(
        &tokio::runtime::Handle::current(),
        reader_of(&origin),
        None,
        Arc::new(Made::new(vec![WindowAnswer::Closed, WindowAnswer::NotYet])),
    );
    until(&liminal, |s| s.status == Status::Synced && s.sign == Sign::Waiting).await;
    tokio::time::sleep(WINDOW_WAITING_WAIT * 2).await;
    assert_eq!(count(&site, "get_public_fronting"), 1);
}

#[test]
fn cancelled_chrome_cannot_accept_a_late_read_or_revive_consent() {
    let liminal = Liminal::new(|| {});
    liminal.use_chrome();
    let cancelled = liminal.state().version;
    liminal.sign_out();
    liminal.use_chrome();
    let snapshot = snapshot_from_window(&own_members(), &own_front(), "").expect("window");
    assert!(liminal.accept_window(cancelled, snapshot.clone()).is_none());
    assert!(liminal.state().snapshot.is_none());
    let version = liminal.state().version;
    assert_eq!(liminal.accept_window(version, snapshot.clone()), Some(true));
    let signed = liminal.state();
    assert!(liminal.set_shared_name(Some(signed.version)));
    assert!(liminal.set_window_picture(signed.window_session, Some(b"picture")));
    liminal.set_sign(signed.version, Sign::Closed);
    assert!(liminal.shared_name().is_none() && liminal.window_picture().is_none());
    assert!(liminal.state().snapshot.is_none());
    liminal.use_chrome();
    let version = liminal.state().version;
    assert_eq!(liminal.accept_window(version, snapshot), Some(true));
    assert!(!liminal.set_window_picture(signed.window_session, Some(b"late")));
    assert!(liminal.shared_name().is_none());
    liminal.sign_in();
    assert!(!liminal.state().chrome);
    assert!(liminal.state().snapshot.is_none());
}
