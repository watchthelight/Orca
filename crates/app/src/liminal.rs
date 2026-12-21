// <wtl> project: orca | file: crates/app/src/liminal.rs | author: watchthelight </wtl>
//! Liminal sync (docs/decisions/0027-liminal-profile-sync.md): who is fronting in a Liminal
//! system, with the members' names, nicknames and pictures, read from the system's public
//! profile.
//!
//! The listener gives the address of their public profile (`liminaldid.com/public/<name>`).
//! Orca asks for what that page asks for, a few times an hour:
//!
//! - the profile row, the systems it holds, the members that are public and who is fronting,
//!   all four on connecting and every six hours;
//! - who is fronting alone, every five minutes after that.
//!
//! Public reads need no sign-in. If a public request fails the last good
//! snapshot stays marked as cached. A private snapshot is valid only while
//! the separate Liminal window keeps answering. A failed window refresh
//! drops it, even when the page held a previous successful answer.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub use orca_players::attach::liminal_window::chrome_supported;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Notify;

/// The site, as the pages of the public profile are served.
pub const ORIGIN: &str = "https://liminaldid.com";

/// How long between two readings of who is fronting.
pub const FRONT_EVERY: Duration = Duration::from_secs(5 * 60);
/// How long between two readings of everything.
pub const FULL_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// The wait after a failed reading, doubled for each one in a row, up to [`BACKOFF_MOST`].
pub const BACKOFF_FIRST: Duration = Duration::from_secs(10 * 60);
pub const BACKOFF_MOST: Duration = Duration::from_secs(60 * 60);

/// How long to wait before looking at Liminal's window again: it is a local port, so nothing is
/// asked of the site.
const WINDOW_CLOSED_WAIT: Duration =
    if cfg!(test) { Duration::from_millis(100) } else { Duration::from_secs(30) };
const WINDOW_WAITING_WAIT: Duration =
    if cfg!(test) { Duration::from_millis(100) } else { Duration::from_secs(15) };

/// The most a page or a script of the site may be before it is not read.
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
/// The most one answer of the data service may be.
const MAX_ANSWER_BYTES: usize = 2 * 1024 * 1024;
/// The most a picture may be before it is not taken.
pub const MAX_PICTURE_BYTES: usize = 2 * 1024 * 1024;
/// The most public members kept in the profile cache.
const MAX_MEMBERS: usize = 500;
/// The longest name or nickname that is kept, in characters.
const MAX_TEXT: usize = 80;

/// Names a profile address cannot be, because they are pages of the site.
const RESERVED: &[&str] = &[
    "public",
    "app",
    "about",
    "features",
    "faq",
    "import",
    "privacy",
    "terms",
    "delete-account",
    "sitemap.xml",
    "robots.txt",
    "manifest.json",
    "assets",
    "sb",
    "api",
];

/// The user name inside the address of a public profile, or in the name alone. `None` when the
/// text is not one: another host, another page of the site, or a name Liminal does not have.
///
/// Accepts `https://liminaldid.com/public/name/`, `liminaldid.com/name`, `www.` in front, a
/// query or a fragment after, and the bare name.
pub fn parse_profile_url(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > 200 {
        return None;
    }
    let lowered = text.to_ascii_lowercase();
    let rest = lowered
        .strip_prefix("https://")
        .or_else(|| lowered.strip_prefix("http://"))
        .unwrap_or(&lowered);
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..host_end];
    let ours = matches!(host, "liminaldid.com" | "www.liminaldid.com");
    let name = if host_end == rest.len() && !ours {
        // The bare name.
        rest
    } else {
        if !ours {
            return None;
        }
        let path = rest[host_end..].split(['?', '#']).next().unwrap_or("");
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        let first = parts.next()?;
        let name = if first == "public" { parts.next()? } else { first };
        if parts.next().is_some() {
            return None;
        }
        name
    };
    valid_name(name).then(|| name.to_owned())
}

/// Whether `name` can be a user name: what the site's addresses hold, and not one of its pages.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && !RESERVED.contains(&name)
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        && !name.starts_with('.')
}

/// One member of a system, as far as Orca reads it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    /// What the member is also called (Liminal's "aka", a list written with commas).
    pub nicknames: Vec<String>,
    /// The picture's address, on a host that [`picture_host_allowed`] knows.
    pub picture: Option<String>,
    /// `#rrggbb`.
    pub color: Option<String>,
}

// A delayed reply or a panic may format these after sign-out. Keep member data out of Debug.
impl std::fmt::Debug for Member {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Member").finish_non_exhaustive()
    }
}

/// One who is fronting now.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fronter {
    pub member: Member,
    /// When the member began to front, as the site writes it.
    pub since: Option<String>,
}

impl std::fmt::Debug for Fronter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fronter").finish_non_exhaustive()
    }
}

/// What Orca knows of a system.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub username: String,
    pub system_name: String,
    pub display_name: String,
    pub members: Vec<Member>,
    /// Those fronting, in the order the site gave them. Empty when nobody is, or when the
    /// system does not share who is.
    pub fronting: Vec<Fronter>,
    /// The system shares who is fronting.
    pub shares_front: bool,
    /// Read from the listener's own signed-in window, so that it may hold members that are not
    /// public. Never written to the disk.
    #[serde(default)]
    pub from_window: bool,
}

impl std::fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Snapshot").field("from_window", &self.from_window).finish_non_exhaustive()
    }
}

impl Snapshot {
    /// First member in the order used for the name and picture.
    pub fn first_fronter(&self) -> Option<&Fronter> {
        self.fronting.first()
    }

    /// Use the same active members and order as the picture. Keep whole names
    /// when possible and count any that do not fit in a Pod display name.
    pub fn front_name(&self) -> Option<String> {
        use orca_protocol::validate::{MAX_NAME_BYTES, MAX_NAME_CHARS, display_name};

        let names: Vec<_> = self
            .fronting
            .iter()
            .map(|front| front.member.name.trim())
            .filter(|name| !name.is_empty())
            .collect();
        let first = *names.first()?;
        // Even one-character names need three characters between them.
        let max = names.len().min(MAX_NAME_CHARS.div_ceil(4));
        for shown in (2..=max).rev() {
            let joined = names[..shown].join(" + ");
            let label = if shown == names.len() {
                joined
            } else {
                format!("{joined} +{}", names.len() - shown)
            };
            if display_name(&label, "name").is_ok() {
                return Some(label);
            }
        }

        // Leave room for the count, even when the first name alone is too long.
        let suffix = if names.len() > 1 { format!(" +{}", names.len() - 1) } else { String::new() };
        let mut short = String::new();
        for c in first.chars().take(MAX_NAME_CHARS - suffix.len()) {
            if short.len() + c.len_utf8() + suffix.len() > MAX_NAME_BYTES {
                break;
            }
            short.push(c);
        }
        short.truncate(short.trim_end().len());
        short.push_str(&suffix);
        display_name(&short, "name").ok().map(|()| short)
    }
}

/// Why a reading did not give a picture of the system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// There is no public profile of that name. The listener can mend this.
    NotPublic,
    /// The site did not answer, or answered with an error.
    Network,
    /// The site answered with something that is not what this file knows.
    Shape(&'static str),
}

// ---- Reading the answers ------------------------------------------------------------------

fn text_of(value: &Value, key: &str) -> Option<String> {
    let text = value.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.chars().take(MAX_TEXT).collect())
}

fn color_of(value: &Value) -> Option<String> {
    let text = value.get("color")?.as_str()?;
    let digits = text.strip_prefix('#')?;
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| text.to_owned())
}

/// Whether a picture may be taken from this address: https, and a host Liminal's members'
/// pictures come from (its own storage, and PluralKit's and PluralSpace's, which a member's
/// picture may be kept at).
pub fn picture_host_allowed(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.contains('@') || host.contains(':') {
        return false;
    }
    let host = host.to_ascii_lowercase();
    let under = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    under("liminaldid.com") || under("pluralkit.me") || under("pluralspace.app")
}

fn picture_of(value: &Value) -> Option<String> {
    let text = value.get("avatar_url")?.as_str()?.trim();
    (text.len() <= 500 && picture_host_allowed(text)).then(|| text.to_owned())
}

/// The nicknames in an "aka" text: split at commas, trimmed, the empty ones dropped.
pub fn nicknames(aka: &str) -> Vec<String> {
    aka.split(',')
        .map(str::trim)
        .filter(|each| !each.is_empty())
        .map(|each| each.chars().take(MAX_TEXT).collect())
        .collect()
}

fn member_of(value: &Value) -> Option<Member> {
    let id = value.get("id")?.as_str().filter(|id| !id.trim().is_empty())?.to_owned();
    let name = text_of(value, "name")?;
    let nicknames = value.get("aka").and_then(Value::as_str).map(nicknames).unwrap_or_default();
    Some(Member { id, name, nicknames, picture: picture_of(value), color: color_of(value) })
}

/// What the profile row says: the system's id and its names.
#[derive(Debug, PartialEq, Eq)]
pub struct ProfileRow {
    pub system_id: String,
    pub system_name: String,
    pub display_name: String,
}

/// The profile row of `username`. `Ok(None)` when the answer says there is none.
pub fn read_profile(value: &Value, username: &str) -> Result<Option<ProfileRow>, Failure> {
    if value.is_null() {
        return Ok(None);
    }
    let Some(found) = value.get("username").and_then(Value::as_str) else {
        return Err(Failure::Shape("profile has no username"));
    };
    // The lookup is by `ilike`, where `_` stands for any one character: the name must be it.
    if !found.eq_ignore_ascii_case(username) {
        return Ok(None);
    }
    if value.get("public_profile_enabled").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    let system_id = value
        .get("system_id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or(Failure::Shape("profile has no system_id"))?
        .to_owned();
    Ok(Some(ProfileRow {
        system_id,
        system_name: text_of(value, "system_name").unwrap_or_default(),
        display_name: text_of(value, "display_name").unwrap_or_default(),
    }))
}

/// The ids of the systems a public profile holds.
pub fn read_systems(value: &Value) -> Result<Vec<String>, Failure> {
    let list = value.as_array().ok_or(Failure::Shape("systems is not a list"))?;
    Ok(list
        .iter()
        .filter_map(|each| each.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect())
}

/// The public members. A member that is deleted, or is not public, is left out.
pub fn read_members(value: &Value) -> Result<Vec<Member>, Failure> {
    let list = value.as_array().ok_or(Failure::Shape("members is not a list"))?;
    let mut members = Vec::new();
    for each in list.iter().take(MAX_MEMBERS) {
        if !each.get("deleted_at").is_none_or(Value::is_null) {
            continue;
        }
        if each.get("visibility").and_then(Value::as_str) != Some("public") {
            continue;
        }
        if let Some(member) = member_of(each) {
            members.push(member);
        }
    }
    if !list.is_empty() && members.is_empty() && list.iter().all(|each| each.get("id").is_none()) {
        return Err(Failure::Shape("members have no id"));
    }
    Ok(members)
}

/// Who is fronting, and whether the system shares it.
#[derive(Debug, PartialEq, Eq)]
pub struct Front {
    pub shared: bool,
    pub fronters: Vec<Fronter>,
}

/// The answer to `get_public_fronting`. A system that does not share is `shared: false`.
pub fn read_front(value: &Value) -> Result<Front, Failure> {
    if value.is_null() {
        return Ok(Front { shared: false, fronters: Vec::new() });
    }
    let enabled = value
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or(Failure::Shape("front has no enabled"))?;
    if !enabled {
        return Ok(Front { shared: false, fronters: Vec::new() });
    }
    let list = value
        .get("fronters")
        .and_then(Value::as_array)
        .ok_or(Failure::Shape("front has no fronters"))?;
    let mut fronters = Vec::new();
    for each in list {
        let Some(member) = member_of(each) else { continue };
        // The site names a kind for each: those that front are first, then those near it.
        let kind = each.get("presence_type").and_then(Value::as_str).unwrap_or("fronting");
        let since = text_of(each, "since");
        fronters.push((kind == "fronting", Fronter { member, since }));
    }
    // A stable sort keeps the site's order among those of one kind.
    fronters.sort_by_key(|(fronting, _)| !*fronting);
    Ok(Front { shared: true, fronters: fronters.into_iter().map(|(_, each)| each).collect() })
}

/// Puts the nicknames the member list knows into those fronting (the front answer has none).
pub fn join(profile: &ProfileRow, username: &str, members: Vec<Member>, front: Front) -> Snapshot {
    let by_id: HashMap<&str, &Member> = members.iter().map(|m| (m.id.as_str(), m)).collect();
    let fronting = front
        .fronters
        .into_iter()
        .map(|mut each| {
            if let Some(known) = by_id.get(each.member.id.as_str()) {
                each.member.nicknames.clone_from(&known.nicknames);
                if each.member.picture.is_none() {
                    each.member.picture.clone_from(&known.picture);
                }
            }
            each
        })
        .collect();
    Snapshot {
        username: username.to_owned(),
        system_name: profile.system_name.clone(),
        display_name: profile.display_name.clone(),
        members,
        fronting,
        shares_front: front.shared,
        from_window: false,
    }
}

/// The listener's own system, as their window's page gave it: every member that is not deleted,
/// whatever it is shared as. Either an active front row or a current member flag counts,
/// those that front before those near it, and in the order they began.
pub fn snapshot_from_window(
    members: &Value,
    front: &Value,
    username: &str,
) -> Result<Snapshot, Failure> {
    let rows = members.as_array().ok_or(Failure::Shape("window members is not a list"))?;
    let started: HashMap<&str, Option<&str>> = front
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some((
                        row.get("member_id")?.as_str()?,
                        row.get("started_at").and_then(Value::as_str),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut all = Vec::new();
    let mut fronting = Vec::new();
    for row in rows {
        if !row.get("deleted_at").is_none_or(Value::is_null) {
            continue;
        }
        let member = member_of(row).ok_or(Failure::Shape("window member has no id or name"))?;
        let active = started.get(member.id.as_str());
        if active.is_some() || row.get("currently_fronting").and_then(Value::as_bool) == Some(true)
        {
            let kind = row.get("presence_type").and_then(Value::as_str).unwrap_or("fronting");
            let since = active.copied().flatten().map(str::to_owned);
            fronting.push((
                kind != "fronting",
                (since.is_none(), since.clone()),
                Fronter { member: member.clone(), since },
            ));
        }
        all.push(member);
    }
    // Stable: the page's order among those that began together.
    fronting.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    Ok(Snapshot {
        username: username.to_owned(),
        system_name: String::new(),
        display_name: String::new(),
        members: all,
        fronting: fronting.into_iter().map(|(_, _, each)| each).collect(),
        shares_front: true,
        from_window: true,
    })
}

// ---- Finding the data service -------------------------------------------------------------

/// Where the site keeps its data and the key its own pages send with a request. The key is not
/// a secret: every visitor's browser gets it with the page. It is read from the page when Orca
/// needs it and kept in the data folder, so that it is not in this repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Service {
    pub api: String,
    pub key: String,
}

/// The address of the site's script in its front page.
pub fn script_in(page: &str) -> Option<String> {
    let at = page.find("src=\"/assets/")?;
    let rest = &page[at + 5..];
    let end = rest.find('"')?;
    let path = &rest[..end];
    (path.ends_with(".js") && path.len() < 200 && !path.contains("..")).then(|| path.to_owned())
}

/// The data service's address and key in the site's script.
pub fn service_in(script: &str) -> Option<Service> {
    let key = {
        let at = script.find("sb_publishable_")?;
        let rest = &script[at..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(rest.len());
        rest[..end].to_owned()
    };
    let api = {
        let mut from = 0;
        loop {
            let at = from + script[from..].find("https://")?;
            let rest = &script[at..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '/')))
                .unwrap_or(rest.len());
            let found = &rest[..end];
            if found.ends_with(".supabase.co") && found.len() < 80 {
                break found.to_owned();
            }
            from = at + 8;
        }
    };
    (key.len() > 20 && key.len() < 120).then_some(Service { api, key })
}

// ---- The requests -------------------------------------------------------------------------

fn http() -> Result<reqwest::Client, Failure> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // As in webcontrol.rs: the ring provider, to match the rest of Orca.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent(concat!("Orca/", env!("CARGO_PKG_VERSION"), " (Liminal profile sync)"))
        .build()
        .map_err(|_| Failure::Network)
}

async fn read_limited(answer: reqwest::Response, most: usize) -> Result<Vec<u8>, Failure> {
    if answer.content_length().is_some_and(|length| length > most as u64) {
        return Err(Failure::Shape("answer too large"));
    }
    let bytes = answer.bytes().await.map_err(|_| Failure::Network)?;
    if bytes.len() > most {
        return Err(Failure::Shape("answer too large"));
    }
    Ok(bytes.to_vec())
}

/// The reader of one site.
#[derive(Clone)]
pub struct Reader {
    origin: String,
    /// The data service, when it is known or given.
    service: Arc<Mutex<Option<Service>>>,
    /// Where the service is kept between runs.
    folder: Option<PathBuf>,
    client: reqwest::Client,
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader").field("origin", &self.origin).finish_non_exhaustive()
    }
}

const SERVICE_FILE: &str = "service.json";

impl Reader {
    /// A reader of the real site, keeping what it learns in `folder`.
    pub fn new(folder: Option<PathBuf>) -> Result<Self, Failure> {
        Self::at(ORIGIN, folder, None)
    }

    /// A reader of `origin`, with the data service given when it is already known.
    pub fn at(
        origin: &str,
        folder: Option<PathBuf>,
        service: Option<Service>,
    ) -> Result<Self, Failure> {
        let kept = service.or_else(|| {
            let raw = std::fs::read(folder.as_ref()?.join(SERVICE_FILE)).ok()?;
            serde_json::from_slice::<Service>(&raw).ok()
        });
        Ok(Self {
            origin: origin.trim_end_matches('/').to_owned(),
            service: Arc::new(Mutex::new(kept)),
            folder,
            client: http()?,
        })
    }

    fn service(&self) -> Option<Service> {
        self.service.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    async fn page(&self, path: &str) -> Result<String, Failure> {
        let answer = self
            .client
            .get(format!("{}{path}", self.origin))
            .send()
            .await
            .map_err(|_| Failure::Network)?;
        if !answer.status().is_success() {
            return Err(Failure::Network);
        }
        let bytes = read_limited(answer, MAX_PAGE_BYTES).await?;
        String::from_utf8(bytes).map_err(|_| Failure::Shape("page is not text"))
    }

    /// Reads the front page and its script for the data service, and keeps what it finds.
    async fn discover(&self) -> Result<Service, Failure> {
        // The front page is a plain landing page since 2026-12-17 (checked live); the
        // application's own page carries the script. `/` stays as the second try, for a site
        // that serves the application there.
        let mut script = None;
        let mut failure = Failure::Shape("no script in the application page");
        for path in ["/app", "/"] {
            match self.page(path).await {
                Ok(page) => {
                    script = script_in(&page);
                    if script.is_some() {
                        break;
                    }
                }
                Err(error) => failure = error,
            }
        }
        let script = script.ok_or(failure)?;
        let body = self.page(&script).await?;
        let found = service_in(&body).ok_or(Failure::Shape("no data service in the script"))?;
        if let Some(folder) = &self.folder {
            let _ = std::fs::create_dir_all(folder);
            if let Ok(raw) = serde_json::to_vec(&found) {
                let _ = std::fs::write(folder.join(SERVICE_FILE), raw);
            }
        }
        *self.service.lock().unwrap_or_else(PoisonError::into_inner) = Some(found.clone());
        Ok(found)
    }

    fn forget_service(&self) {
        *self.service.lock().unwrap_or_else(PoisonError::into_inner) = None;
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_file(folder.join(SERVICE_FILE));
        }
    }

    /// One request to the data service, answered with its JSON. The key is looked for again
    /// once if the service refuses the one kept.
    async fn ask(&self, path: &str, body: Option<&Value>, single: bool) -> Result<Value, Failure> {
        for attempt in 0..2 {
            let service = match self.service() {
                Some(service) => service,
                None => self.discover().await?,
            };
            let url = format!("{}/rest/v1/{path}", service.api);
            let mut request = match body {
                Some(body) => self.client.post(&url).json(body),
                None => self.client.get(&url),
            }
            .header("apikey", &service.key);
            if single {
                request = request.header("Accept", "application/vnd.pgrst.object+json");
            }
            let answer = request.send().await.map_err(|_| Failure::Network)?;
            let status = answer.status().as_u16();
            if matches!(status, 401 | 403) && attempt == 0 {
                self.forget_service();
                continue;
            }
            // A single row that is not there is a 406.
            if single && status == 406 {
                return Ok(Value::Null);
            }
            if !(200..300).contains(&status) {
                return Err(Failure::Network);
            }
            let bytes = read_limited(answer, MAX_ANSWER_BYTES).await?;
            return serde_json::from_slice(&bytes)
                .map_err(|_| Failure::Shape("answer is not JSON"));
        }
        Err(Failure::Network)
    }

    async fn profile(&self, username: &str) -> Result<ProfileRow, Failure> {
        let path = format!(
            "profiles?select=id,system_id,system_name,display_name,avatar_url,username,\
             public_profile_enabled&username=ilike.{username}&public_profile_enabled=eq.true"
        );
        let value = self.ask(&path, None, true).await?;
        read_profile(&value, username)?.ok_or(Failure::NotPublic)
    }

    async fn front(&self, username: &str) -> Result<Front, Failure> {
        let value = self
            .ask(
                "rpc/get_public_fronting",
                Some(&serde_json::json!({"p_username": username})),
                false,
            )
            .await?;
        read_front(&value)
    }

    /// Everything: the profile, its systems, their public members and who is fronting.
    pub async fn read_all(&self, username: &str) -> Result<Snapshot, Failure> {
        if !valid_name(username) {
            return Err(Failure::NotPublic);
        }
        let row = self.profile(username).await?;
        let systems = self
            .ask(
                "rpc/public_profile_systems",
                Some(&serde_json::json!({"p_username": username})),
                false,
            )
            .await
            .and_then(|value| read_systems(&value))
            .unwrap_or_default();
        let systems = if systems.is_empty() { vec![row.system_id.clone()] } else { systems };
        let value = self
            .ask(
                "rpc/get_shared_members",
                Some(&serde_json::json!({"p_system_ids": systems, "p_member_ids": null})),
                false,
            )
            .await?;
        let members = read_members(&value)?;
        let front = self.front(username).await?;
        Ok(join(&row, username, members, front))
    }

    /// Who is fronting, in a system already read.
    pub async fn read_front(&self, before: &Snapshot) -> Result<Snapshot, Failure> {
        let front = self.front(&before.username).await?;
        let row = ProfileRow {
            system_id: String::new(),
            system_name: before.system_name.clone(),
            display_name: before.display_name.clone(),
        };
        Ok(join(&row, &before.username, before.members.clone(), front))
    }

    /// The bytes of a member's picture, from an address [`picture_host_allowed`] accepts.
    pub async fn picture(&self, address: &str) -> Result<Vec<u8>, Failure> {
        fetch_picture(&self.client, address, !self.origin.starts_with("https://")).await
    }
}

async fn fetch_picture(
    client: &reqwest::Client,
    address: &str,
    testing: bool,
) -> Result<Vec<u8>, Failure> {
    if !testing && !picture_host_allowed(address) {
        return Err(Failure::Shape("picture host"));
    }
    let answer = client.get(address).send().await.map_err(|_| Failure::Network)?;
    if !answer.status().is_success() {
        return Err(Failure::Network);
    }
    read_limited(answer, MAX_PICTURE_BYTES).await
}

// ---- What the shell keeps and tells --------------------------------------------------------

/// How the last reading came out, as far as the listener is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// No profile is connected.
    Off,
    /// Connected, and no reading has come yet.
    Waiting,
    /// The last reading worked.
    Synced,
    /// The profile address names no public profile.
    NotPublic,
    /// A reading failed. Nothing is said of it; the last good picture stays.
    Quiet,
}

/// What the interface asks of the sync.
#[derive(Clone, PartialEq, Eq)]
pub struct State {
    pub status: Status,
    pub username: Option<String>,
    pub snapshot: Option<Snapshot>,
    /// Bumped at every change the listener could see, so that a front end knows to look.
    pub version: u64,
    /// How the listener's own window stands.
    pub sign: Sign,
    /// Per-run choice. A closed Chrome connection requires another explicit press.
    pub chrome: bool,
    /// A new consent boundary when the window opens or switches systems.
    pub window_session: u64,
    // Only the current source may stand in for the listener. Never cached.
    shared_name: Option<String>,
    // Only the current window may supply a private avatar. Never part of the cache.
    window_picture: Option<Arc<[u8]>>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State")
            .field("status", &self.status)
            .field("sign", &self.sign)
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

impl State {
    fn leave_window(&mut self, sign: Sign) {
        self.sign = sign;
        self.window_picture = None;
        if self.snapshot.as_ref().is_some_and(|snapshot| snapshot.from_window) {
            self.shared_name = None;
            self.snapshot = None;
            self.status = if self.username.is_some() { Status::Waiting } else { Status::Off };
        }
        self.version += 1;
    }

    // The page exposes member ids, not a verified public username. Do not
    // carry consent across a sign-in or a completely different membership.
    fn observe_window(&mut self, next: &Snapshot) {
        let same = self.snapshot.as_ref().is_some_and(|old| {
            let ids: HashSet<_> = old.members.iter().map(|m| &m.id).collect();
            old.from_window && next.members.iter().any(|m| ids.contains(&m.id))
        });
        if !same {
            self.shared_name = None;
            self.window_picture = None;
            self.window_session += 1;
        }
    }
}

/// How Liminal's own window stands (liminal_window.rs in the players crate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// Not asked for: only the public profile is read.
    Off,
    /// Asked for, and the window is not open.
    Closed,
    /// The window is open and the listener has not signed in yet.
    Waiting,
    /// The window is signed in and its members are what Orca shows.
    On,
}

/// What a reading of the window came to.
#[derive(Clone, PartialEq)]
pub enum WindowAnswer {
    Signed { members: Value, front: Value },
    NotYet,
    Closed,
}

impl std::fmt::Debug for WindowAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Signed { .. } => "Signed { .. }",
            Self::NotYet => "NotYet",
            Self::Closed => "Closed",
        })
    }
}

/// Liminal's window, as the worker asks it. The real one is the Edge window of Orca's
/// ([`OrcaWindow`]); a test has a made-up one.
pub trait Window: Send + Sync {
    fn read(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = WindowAnswer> + Send + '_>>;

    /// The listener has just been found signed in: the window may be put out of the way.
    fn signed_in(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }
}

/// The Edge window of Orca's, through its debugging port.
#[derive(Debug, Default)]
pub struct OrcaWindow;

impl Window for OrcaWindow {
    fn read(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = WindowAnswer> + Send + '_>> {
        use orca_players::attach::liminal_window::{self, Reading};
        Box::pin(async {
            match liminal_window::read().await {
                Ok(Reading::Signed { members, front }) => WindowAnswer::Signed { members, front },
                Ok(Reading::NotYet) => WindowAnswer::NotYet,
                Err(_) => WindowAnswer::Closed,
            }
        })
    }

    fn signed_in(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            let _ = orca_players::attach::liminal_window::minimize().await;
        })
    }
}

struct Shared {
    state: Mutex<State>,
    wake: Notify,
    changed: Box<dyn Fn() + Send + Sync>,
    /// Where the service's address and the last picture of the system are kept.
    folder: Mutex<Option<PathBuf>>,
    reader: Mutex<Option<Reader>>,
    /// A fault of each kind is written to the log once per run.
    logged: [AtomicBool; 3],
    /// A test's own interval between readings of the front, so that it need not wait five minutes.
    #[cfg(test)]
    every: Mutex<Option<Duration>>,
}

/// The Liminal sync: a handle to a worker that reads a public profile now and then.
#[derive(Clone)]
pub struct Liminal(Arc<Shared>);

impl std::fmt::Debug for Liminal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Liminal").finish_non_exhaustive()
    }
}

const CACHE_FILE: &str = "snapshot.json";

#[derive(Serialize, Deserialize)]
struct Cached {
    snapshot: Snapshot,
}

fn read_cache(folder: &Path) -> Option<Snapshot> {
    let raw = std::fs::read(folder.join(CACHE_FILE)).ok()?;
    serde_json::from_slice::<Cached>(&raw).ok().map(|cached| cached.snapshot)
}

fn write_cache(folder: &Path, snapshot: Option<&Snapshot>) {
    let place = folder.join(CACHE_FILE);
    match snapshot {
        None => {
            let _ = std::fs::remove_file(place);
        }
        Some(snapshot) if snapshot.from_window => {}
        Some(snapshot) => {
            let _ = std::fs::create_dir_all(folder);
            let part = place.with_extension("part");
            if let Ok(raw) = serde_json::to_vec(&Cached { snapshot: snapshot.clone() })
                && std::fs::write(&part, raw).is_ok()
                && std::fs::rename(&part, &place).is_err()
            {
                let _ = std::fs::remove_file(&part);
            }
        }
    }
}

impl Liminal {
    /// A sync with nothing connected. `changed` is called when what the listener sees changes.
    pub fn new(changed: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(Shared {
            state: Mutex::new(State {
                status: Status::Off,
                username: None,
                snapshot: None,
                version: 0,
                sign: Sign::Off,
                chrome: false,
                window_session: 0,
                shared_name: None,
                window_picture: None,
            }),
            wake: Notify::new(),
            changed: Box::new(changed),
            folder: Mutex::new(None),
            reader: Mutex::new(None),
            logged: [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)],
            #[cfg(test)]
            every: Mutex::new(None),
        }))
    }

    /// How long to wait before the next reading of the front: five minutes, and in a test whatever
    /// the test asked for.
    fn front_every(&self) -> Duration {
        #[cfg(test)]
        if let Some(every) = *self.0.every.lock().unwrap_or_else(PoisonError::into_inner) {
            return every;
        }
        FRONT_EVERY
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn state(&self) -> State {
        self.lock().clone()
    }

    pub(crate) fn shared_name(&self) -> Option<String> {
        self.lock().shared_name.clone()
    }

    /// A delayed update cannot grant consent for a different reading.
    pub(crate) fn set_shared_name(&self, version: Option<u64>) -> bool {
        let mut state = self.lock();
        if version.is_some_and(|v| v != state.version) {
            return false;
        }
        let name = version.and(state.snapshot.as_ref()).and_then(Snapshot::front_name);
        if state.shared_name == name {
            return false;
        }
        state.shared_name = name;
        true
    }

    pub(crate) fn window_picture(&self) -> Option<Arc<[u8]>> {
        self.lock().window_picture.clone()
    }

    pub(crate) fn clear_window_picture(&self) {
        self.lock().window_picture = None;
    }

    pub(crate) fn set_window_picture(&self, session: u64, picture: Option<&[u8]>) -> bool {
        let mut state = self.lock();
        if state.sign != Sign::On || state.window_session != session {
            return false;
        }
        state.window_picture = picture.map(Arc::from);
        true
    }

    /// Starts the worker on `runtime`, reading with `reader` and keeping what it learns in
    /// `folder`. Called once.
    pub fn start(
        &self,
        runtime: &tokio::runtime::Handle,
        reader: Reader,
        folder: Option<PathBuf>,
        window: Arc<dyn Window>,
    ) {
        *self.0.folder.lock().unwrap_or_else(PoisonError::into_inner) = folder;
        *self.0.reader.lock().unwrap_or_else(PoisonError::into_inner) = Some(reader.clone());
        runtime.spawn(self.clone().run(reader, window));
    }

    /// The listener asked for the window: it is read from now on. The window itself is opened by
    /// the caller. Nothing of the window is kept when this is asked again.
    pub fn sign_in(&self) {
        {
            let mut state = self.lock();
            if state.chrome {
                state.chrome = false;
                state.leave_window(Sign::Closed);
            } else if state.sign == Sign::Off {
                state.sign = Sign::Closed;
                state.version += 1;
            }
        }
        (self.0.changed)();
        self.0.wake.notify_one();
    }

    /// Request Chrome once. A refusal never authorizes the separate browser.
    pub fn use_chrome(&self) {
        {
            let mut state = self.lock();
            state.chrome = true;
            state.leave_window(Sign::Waiting);
        }
        (self.0.changed)();
        self.0.wake.notify_one();
    }

    /// Sign out: Orca stops reading the window and lets go of what it took from it. The window,
    /// its profile and the listener's sign-in in it are not touched.
    pub fn sign_out(&self) {
        {
            let mut state = self.lock();
            state.chrome = false;
            state.leave_window(Sign::Off);
        }
        (self.0.changed)();
        self.0.wake.notify_one();
    }

    /// The window stands as `sign` now. A snapshot taken from it is let go of when it no longer
    /// shows a signed-in page.
    fn set_sign(&self, version: u64, sign: Sign) {
        let mut state = self.lock();
        if state.version != version || state.sign == Sign::Off || state.sign == sign {
            return;
        }
        state.leave_window(sign);
        drop(state);
        (self.0.changed)();
    }

    /// None means the listener changed the source while this read was in flight.
    fn accept_window(&self, version: u64, snapshot: Snapshot) -> Option<bool> {
        let (changed, first) = {
            let mut state = self.lock();
            if state.version != version || state.sign == Sign::Off {
                return None;
            }
            let before = (state.sign, state.snapshot.clone());
            let first = state.sign != Sign::On;
            state.observe_window(&snapshot);
            state.sign = Sign::On;
            state.snapshot = Some(snapshot);
            state.status = Status::Synced;
            let changed = before != (state.sign, state.snapshot.clone());
            if changed {
                state.version += 1;
            }
            (changed, first)
        };
        if changed {
            (self.0.changed)();
        }
        Some(first)
    }

    /// Keep the same approved socket until the listener stops or the tab goes away.
    async fn chrome_session(&self, mut version: u64) {
        use orca_players::attach::liminal_window::{ChromeTab, Reading};
        if let Ok(mut tab) = ChromeTab::request().await {
            while let Ok(reading) = tab.read().await {
                let Reading::Signed { members, front } = reading else {
                    // Initial sign-in can take longer than a page load. Once
                    // signed in, an empty response immediately ends sharing.
                    if self.lock().sign != Sign::Waiting {
                        break;
                    }
                    tokio::time::sleep(WINDOW_WAITING_WAIT).await;
                    continue;
                };
                let Ok(snapshot) = snapshot_from_window(&members, &front, "") else { break };
                if snapshot.members.is_empty() || self.accept_window(version, snapshot).is_none() {
                    break;
                }
                let state = self.state();
                if !state.chrome || state.sign != Sign::On {
                    return;
                }
                version = state.version;
                if tab.wait(self.front_every()).await.is_err() {
                    break;
                }
            }
        }
        self.set_sign(version, Sign::Closed);
    }

    /// One reading of the window. Says how long to wait before the next.
    async fn window_step(&self, window: &dyn Window, version: u64) -> Duration {
        match window.read().await {
            WindowAnswer::Closed => {
                self.set_sign(version, Sign::Closed);
                WINDOW_CLOSED_WAIT
            }
            WindowAnswer::NotYet => {
                self.set_sign(version, Sign::Waiting);
                WINDOW_WAITING_WAIT
            }
            WindowAnswer::Signed { members, front } => {
                match snapshot_from_window(&members, &front, "") {
                    // The page can return rows but no members after filtering deletions.
                    Ok(snapshot) if snapshot.members.is_empty() => {
                        self.set_sign(version, Sign::Waiting);
                        WINDOW_WAITING_WAIT
                    }
                    Ok(snapshot) => {
                        let Some(first) = self.accept_window(version, snapshot) else {
                            return FRONT_EVERY;
                        };
                        if first {
                            // Found signed in: the window goes out of the way, once.
                            window.signed_in().await;
                        }
                        FRONT_EVERY
                    }
                    Err(Failure::Shape(what)) => {
                        self.set_sign(version, Sign::Waiting);
                        self.log_once(
                            2,
                            &format!("the Liminal window answered with a shape not known: {what}"),
                        );
                        BACKOFF_FIRST
                    }
                    Err(_) => {
                        self.set_sign(version, Sign::Waiting);
                        BACKOFF_FIRST
                    }
                }
            }
        }
    }

    fn folder(&self) -> Option<PathBuf> {
        self.0.folder.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The bytes of a member's picture. Refused for an address that is not on a host a member's
    /// picture is kept at.
    pub async fn picture(&self, address: &str) -> Result<Vec<u8>, Failure> {
        let reader = self.0.reader.lock().unwrap_or_else(PoisonError::into_inner).clone();
        reader.ok_or(Failure::Network)?.picture(address).await
    }

    /// Connects the profile named by `username` (or disconnects with `None`). The cached
    /// picture of it, if there is one, shows at once; a reading is asked for now.
    pub fn connect(&self, username: Option<&str>) {
        let folder = self.folder();
        let folder = folder.as_deref();
        {
            let mut state = self.lock();
            state.window_picture = None;
            state.shared_name = None;
            state.username = username.map(str::to_owned);
            match username {
                None => {
                    state.status = Status::Off;
                    state.snapshot = None;
                    if let Some(folder) = folder {
                        write_cache(folder, None);
                    }
                }
                Some(name) => {
                    state.status = Status::Waiting;
                    let cached = folder.and_then(read_cache).filter(|each| each.username == name);
                    state.snapshot = cached;
                }
            }
            state.version += 1;
        }
        (self.0.changed)();
        self.0.wake.notify_one();
    }

    /// Holds `snapshot` as if it had just been read, with no request. For tests and the
    /// laboratory, which have no network.
    pub fn hold(&self, snapshot: Snapshot) {
        {
            let mut state = self.lock();
            if snapshot.from_window {
                state.observe_window(&snapshot);
                state.sign = Sign::On;
            } else {
                state.username = Some(snapshot.username.clone());
            }
            state.snapshot = Some(snapshot);
            state.status = Status::Synced;
            state.version += 1;
        }
        (self.0.changed)();
    }

    fn log_once(&self, which: usize, what: &str) {
        if !self.0.logged[which].swap(true, Ordering::Relaxed) {
            log::warn!(target: "orca::liminal", "{what}");
        }
    }

    fn record(&self, name: &str, version: u64, result: Result<Snapshot, Failure>) -> bool {
        let folder = self.folder();
        let folder = folder.as_deref();
        let mut state = self.lock();
        // The listener moved on to another profile while this was being read.
        if state.version != version || state.username.as_deref() != Some(name) {
            return false;
        }
        let before = (state.status.clone(), state.snapshot.clone());
        let ok = match result {
            Ok(snapshot) => {
                if let Some(folder) = folder {
                    write_cache(folder, Some(&snapshot));
                }
                state.snapshot = Some(snapshot);
                state.status = Status::Synced;
                true
            }
            Err(Failure::NotPublic) => {
                state.snapshot = None;
                state.status = Status::NotPublic;
                if let Some(folder) = folder {
                    write_cache(folder, None);
                }
                false
            }
            Err(Failure::Network) => {
                self.log_once(0, "Liminal did not answer; the last picture stays");
                if matches!(state.status, Status::Waiting | Status::Synced) {
                    state.status = Status::Quiet;
                }
                false
            }
            Err(Failure::Shape(what)) => {
                self.log_once(1, &format!("Liminal answered with a shape not known: {what}"));
                if matches!(state.status, Status::Waiting | Status::Synced) {
                    state.status = Status::Quiet;
                }
                false
            }
        };
        if before != (state.status.clone(), state.snapshot.clone()) {
            state.version += 1;
            drop(state);
            (self.0.changed)();
        }
        ok
    }

    /// The worker: reads when asked and when its time comes, for as long as the program runs.
    async fn run(self, reader: Reader, window: Arc<dyn Window>) {
        let mut full_at: Option<tokio::time::Instant> = None;
        let mut public_at = tokio::time::Instant::now();
        let mut misses: u32 = 0;
        let mut wait = Duration::from_secs(3600);
        loop {
            let asked = tokio::select! {
                () = self.0.wake.notified() => true,
                () = tokio::time::sleep(wait) => false,
            };
            let (sign, version, chrome) = {
                let state = self.lock();
                (state.sign, state.version, state.chrome)
            };
            if asked {
                public_at = tokio::time::Instant::now();
                full_at = None;
                misses = 0;
            }
            let mut next = Duration::from_secs(3600);
            if chrome && sign == Sign::Waiting {
                // A new choice also cancels a pending Chrome permission dialog.
                tokio::select! {
                    biased;
                    () = self.0.wake.notified() => {
                        self.0.wake.notify_one();
                        continue;
                    }
                    () = self.chrome_session(version) => {}
                }
            } else if !chrome && sign != Sign::Off {
                next = next.min(self.window_step(window.as_ref(), version).await);
            }
            if self.lock().sign == Sign::On {
                // Resume with a complete public read when the window closes.
                public_at = tokio::time::Instant::now();
                full_at = None;
                misses = 0;
                wait = next;
                continue;
            }
            let remaining = public_at.saturating_duration_since(tokio::time::Instant::now());
            if !remaining.is_zero() {
                wait = next.min(remaining);
                continue;
            }
            // The window's answer is the picture while it is signed in: the site is not asked
            // for the public one besides.
            let (name, held, version) = {
                let state = self.lock();
                let Some(name) = state.username.clone().filter(|_| state.sign != Sign::On) else {
                    wait = next;
                    continue;
                };
                (name, state.snapshot.clone().filter(|s| !s.from_window), state.version)
            };
            let now = tokio::time::Instant::now();
            let full = full_at.is_none_or(|at| now >= at) || held.is_none();
            let result = match (&held, full) {
                (Some(before), false) => reader.read_front(before).await,
                _ => reader.read_all(&name).await,
            };
            let kept = self.record(&name, version, result);
            if kept {
                misses = 0;
                if full {
                    full_at = Some(now + FULL_EVERY);
                }
                wait = self.front_every();
            } else {
                misses = misses.saturating_add(1);
                let doubled = BACKOFF_FIRST.saturating_mul(1 << (misses - 1).min(4));
                wait = doubled.min(BACKOFF_MOST);
            }
            public_at = tokio::time::Instant::now() + wait;
            wait = wait.min(next);
        }
    }
}

#[cfg(test)]
#[path = "liminal_tests.rs"]
mod tests;
