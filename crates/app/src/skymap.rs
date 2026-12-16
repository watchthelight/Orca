// <wtl> project: orca | file: crates/app/src/skymap.rs | author: watchthelight </wtl>
//! The night sky's finer maps (docs/design/milky-way.md). They do not ship in the program.
//!
//! Right after launch, before the window is shown, a thread of its own picks the level the
//! largest display would need for a window filling it, and makes sure that map and every finer
//! level under it are on disk: kept from before and checked, or fetched whole from Orca's own
//! service, checked against the hash they were built with, and kept in the program's data folder.
//! So the maps are there before anyone can turn the sky to night, and no night waits for them.
//! The page asks for the one its window needs with `sky_map` and gets the bytes, as it gets a
//! cover: its own browser can reach no other computer (`NO_NAMES` in
//! lib.rs), and this does not change that.
//!
//! The request is always for the whole file, never for the part of the sky in view, which would
//! tell the place and the hour. It carries no cookie and nothing about the listener.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::app::App;
use sha2::{Digest, Sha256};

/// The service's address for the maps, version 1 of the files (services/reports).
const BASE: &str = "https://api.orca.watchthelight.org/v1/sky/1";

/// Each level that does not ship: its file, its size and its SHA-256, from
/// scripts/sky/milkyway.py's output.
const MAPS: [(u32, &str, u64, &str); 2] = [
    (
        8192,
        "glow-8k.bin",
        17_537_837,
        "e1fe8377222da4bf4b431312839833aa9a58eaf0f3e51d135a003be82bb91f48",
    ),
    (
        16384,
        "glow-16k.bin",
        60_782_200,
        "78d1ab1f275df4b529285ff7e8709e13e974d6bf3262d1da3eed717b7017b583",
    ),
];

/// The level that ships in the program.
const SHIPPED: u32 = 4096;

/// How far the window's corners reach from the zenith, in degrees (lib/heavens.ts, `REACH`).
const REACH: f64 = 70.0;

/// The map a window of `width` by `height` device pixels needs: the first whose texels are no
/// wider than the window's pixels at its corners. The same rule as `levelFor` in lib/heavens.ts.
pub fn level_for(width: u32, height: u32) -> u32 {
    let half = (REACH / 2.0).to_radians();
    let scale = f64::from(width).hypot(f64::from(height)) / 2.0 / (2.0 * half.tan());
    let per_degree = scale * 1f64.to_radians() / half.cos().powi(2);
    for level in [SHIPPED, MAPS[0].0, MAPS[1].0] {
        if f64::from(level) / 360.0 >= per_degree {
            return level;
        }
    }
    MAPS[1].0
}

/// Where the background work stands.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    /// Still being made sure of.
    Coming,
    /// On disk and checked: each level that could be had, smallest first.
    Ready(Vec<(u32, PathBuf)>),
    /// No display needs more than the level that ships.
    NotNeeded,
    /// It could not be had this time. The sky stays at the level that ships.
    Failed(String),
}

/// The state the command reads, shared with the background thread.
#[derive(Clone)]
pub struct SkyMaps(Arc<(Mutex<Held>, Condvar)>);

impl std::fmt::Debug for SkyMaps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkyMaps").finish_non_exhaustive()
    }
}

impl Default for SkyMaps {
    fn default() -> Self {
        Self(Arc::new((Mutex::new(Held::Coming), Condvar::new())))
    }
}

impl SkyMaps {
    fn set(&self, held: Held) {
        let (lock, done) = &*self.0;
        *lock.lock().unwrap_or_else(|e| e.into_inner()) = held;
        done.notify_all();
    }

    fn wait(&self) -> Held {
        let (lock, done) = &*self.0;
        let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
        while *held == Held::Coming {
            held = done.wait(held).unwrap_or_else(|e| e.into_inner());
        }
        held.clone()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sound(bytes: &[u8], size: u64, sha256: &str) -> bool {
    bytes.len() as u64 == size && hex(&Sha256::digest(bytes)) == sha256
}

/// The folder the maps are kept in. A debug build may be given another with `ORCA_DEV_SKY_DIR`,
/// so a measurement can start from an empty one (scripts/probes/sky-ahead.mjs).
fn folder(app: &App) -> Result<PathBuf, String> {
    let dev = if cfg!(debug_assertions) {
        std::env::var_os("ORCA_DEV_SKY_DIR").map(PathBuf::from)
    } else {
        None
    };
    let folder = match dev {
        Some(folder) => folder,
        None => app
            .host()
            .data_dir()
            .ok_or_else(|| "no data folder: the host has none".to_owned())?
            .join("sky"),
    };
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("could not make {}: {e}", folder.display()))?;
    Ok(folder)
}

fn client() -> Result<reqwest::Client, String> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // As in webcontrol.rs: the ring provider, to match the rest of Orca.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // Sixty megabytes on a slow line.
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|e| format!("could not make a client: {e}"))
}

/// Makes sure the map of `level` is on disk, from `folder`, or fetched and kept there. Says
/// whether it was fetched.
fn make_sure(
    folder: &std::path::Path,
    level: u32,
    runtime: &tokio::runtime::Handle,
) -> Result<(PathBuf, bool), String> {
    let (_, name, size, sha256) = MAPS
        .iter()
        .copied()
        .find(|m| m.0 == level)
        .ok_or_else(|| format!("no sky map of {level}"))?;
    let path = folder.join(name);
    if let Ok(bytes) = std::fs::read(&path) {
        if sound(&bytes, size, sha256) {
            return Ok((path, false));
        }
        let _ = std::fs::remove_file(&path);
    }
    let bytes = runtime.block_on(async {
        let answer = client()?
            .get(format!("{BASE}/{name}"))
            .send()
            .await
            .map_err(|e| format!("{name}: {e}"))?;
        if !answer.status().is_success() {
            return Err(format!("{name}: {}", answer.status()));
        }
        if answer.content_length().is_some_and(|length| length != size) {
            return Err(format!("{name}: not the file it should be"));
        }
        answer.bytes().await.map_err(|e| format!("{name}: {e}"))
    })?;
    if !sound(&bytes, size, sha256) {
        return Err(format!("{name}: not the file it should be"));
    }
    // Written beside and then put in place, so a half-written file is never read as the map.
    let part = path.with_extension("part");
    std::fs::write(&part, &bytes).map_err(|e| format!("could not keep {name}: {e}"))?;
    std::fs::rename(&part, &path).map_err(|e| format!("could not keep {name}: {e}"))?;
    Ok((path, true))
}

/// How long a first start waits for the finer map before the window is shown anyway. Under the
/// loading window's stall notice (`startup::STALL_NOTICE`), so a slow line never brings up the
/// offer to close Orca. A fetch still running then goes on, and the map fades in when it comes.
pub const FIRST_START_WAIT: Duration = Duration::from_secs(9);

/// Starts making sure of the finer maps, on a thread of low priority. Called from setup, before
/// any window is shown; `launched` is when the program started, for the log line a measurement
/// reads. `settled` is called once: when the maps are on disk, when they cannot be had, when no
/// display needs them, or after [`FIRST_START_WAIT`], whichever is first.
pub fn start(app: &App, monitors: &[(u32, u32)], settled: impl FnOnce() + Send + 'static) {
    let launched = app.launched();
    let runtime = app.runtime().clone();
    let maps = app.skymaps().clone();
    let settled = Settled::new(settled);
    // The largest display, by its pixels: a window may be made to fill any of them.
    let level =
        monitors.iter().map(|&(width, height)| level_for(width, height)).max().unwrap_or(SHIPPED);
    if level == SHIPPED {
        maps.set(Held::NotNeeded);
        settled.call();
        return;
    }
    let folder = folder(app);
    let late = settled.clone();
    let timer = std::thread::Builder::new().name("orca-sky-wait".into()).spawn(move || {
        std::thread::sleep(FIRST_START_WAIT);
        if late.call() {
            log::info!(target: "orca::sky", "sky map {level} still coming: the window is shown without it");
        }
    });
    if timer.is_err() {
        // Without the timer a stuck fetch would hold the window: do not wait for it at all.
        settled.call();
    }
    let done = settled.clone();
    let spawned = std::thread::Builder::new().name("orca-sky-map".into()).spawn(move || {
        // Checking maps kept from before is done behind everything else. A fetch is not: on a
        // first start the loading window waits for it.
        let kept = folder.as_ref().is_ok_and(|folder| {
            MAPS.iter().filter(|m| m.0 <= level).all(|(_, name, size, _)| {
                std::fs::metadata(folder.join(name)).is_ok_and(|meta| meta.len() == *size)
            })
        });
        if kept {
            orca_diag::behind_everything();
        }
        let held = match folder {
            Err(error) => {
                log::warn!(target: "orca::sky", "sky maps: {error}");
                Held::Failed(error)
            }
            Ok(folder) => {
                // Every finer level up to the largest display's, so a window of any size gets
                // the one it needs and holds no more than that (Stars.svelte).
                // Side by side: one connection to the service ran at 22.7 MB/s in one try and at
                // about 6 MB/s in another seconds later, so two at once finish sooner than in turn.
                let work: Vec<_> = MAPS
                    .iter()
                    .map(|m| m.0)
                    .filter(|&l| l <= level)
                    .map(|wanted| {
                        let folder = folder.clone();
                        (wanted, {
                            let runtime = runtime.clone();
                            std::thread::spawn(move || make_sure(&folder, wanted, &runtime))
                        })
                    })
                    .collect();
                let mut ready = Vec::new();
                let mut last = String::new();
                for (wanted, thread) in work {
                    let done =
                        thread.join().unwrap_or_else(|_| Err("the fetch stopped".to_owned()));
                    match done {
                        Ok((path, fetched)) => {
                            log::info!(
                                target: "orca::sky",
                                "sky map {wanted} on disk at {} ms after launch ({})",
                                launched.elapsed().as_millis(),
                                if fetched { "fetched" } else { "kept from before" }
                            );
                            ready.push((wanted, path));
                        }
                        Err(error) => {
                            log::warn!(target: "orca::sky", "sky map {wanted}: {error}");
                            last = error;
                        }
                    }
                }
                if ready.is_empty() { Held::Failed(last) } else { Held::Ready(ready) }
            }
        };
        maps.set(held);
        done.call();
    });
    if let Err(error) = spawned {
        app.skymaps().set(Held::Failed(format!("no thread: {error}")));
        settled.call();
    }
}

/// A callback that runs once, from whichever thread gets to it first.
#[derive(Clone)]
struct Settled(Arc<Mutex<Option<Callback>>>);

type Callback = Box<dyn FnOnce() + Send>;

impl Settled {
    fn new(f: impl FnOnce() + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Some(Box::new(f)))))
    }

    /// Runs the callback if no one has. Returns whether this call ran it.
    fn call(&self) -> bool {
        let f = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        let ran = f.is_some();
        if let Some(f) = f {
            f();
        }
        ran
    }
}

/// Which of the maps on disk to give for a window that needs `level`: that one, or else the
/// finest one under it, or else the coarsest there is.
fn pick(ready: &[(u32, PathBuf)], level: u32) -> Option<PathBuf> {
    ready
        .iter()
        .rev()
        .find(|(held, _)| *held <= level)
        .or_else(|| ready.first())
        .map(|(_, path)| path.clone())
}

/// The bytes of the finer map for a window that needs `level`, once the maps are on disk. Empty
/// when no display needs more than the level that ships, or `level` is that level.
pub async fn map(maps: SkyMaps, level: u32) -> Result<Vec<u8>, String> {
    if level <= SHIPPED {
        return Ok(Vec::new());
    }
    let held = tokio::task::spawn_blocking(move || maps.wait()).await.map_err(|e| e.to_string())?;
    match held {
        Held::Ready(ready) => match pick(&ready, level) {
            Some(path) => {
                tokio::fs::read(&path).await.map_err(|e| format!("could not read the sky map: {e}"))
            }
            None => Ok(Vec::new()),
        },
        Held::NotNeeded => Ok(Vec::new()),
        Held::Failed(error) => Err(error),
        Held::Coming => unreachable!("wait returns once the work is done"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_as_sha256sum_does() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(hex(&Sha256::digest(b"")), empty);
        assert!(sound(b"", 0, empty));
        assert!(!sound(b"x", 0, empty));
    }

    #[test]
    fn asks_only_orcas_own_service_for_whole_files() {
        assert!(BASE.starts_with("https://api.orca.watchthelight.org/"));
        assert_eq!(MAPS.map(|m| m.0), [8192, 16384]);
    }

    /// The same answers as `levelFor` in lib/heavens.test.ts.
    #[test]
    fn picks_the_level_as_the_page_does() {
        assert_eq!(level_for(800, 500), 4096);
        assert_eq!(level_for(3840, 2160), 16384);
        assert_eq!(level_for(1650, 1110), 8192);
        assert_eq!(level_for(2560, 1440), 16384);
    }

    #[test]
    fn gives_the_map_the_window_needs() {
        let both = [(8192, PathBuf::from("8")), (16384, PathBuf::from("16"))];
        assert_eq!(pick(&both, 8192), Some(PathBuf::from("8")));
        assert_eq!(pick(&both, 16384), Some(PathBuf::from("16")));
        let eight = [(8192, PathBuf::from("8"))];
        assert_eq!(pick(&eight, 16384), Some(PathBuf::from("8")), "the finest under it");
        let sixteen = [(16384, PathBuf::from("16"))];
        assert_eq!(pick(&sixteen, 8192), Some(PathBuf::from("16")), "else what there is");
        assert_eq!(pick(&[], 8192), None);
    }

    #[test]
    fn the_command_waits_for_the_work() {
        let maps = SkyMaps::default();
        let other = maps.clone();
        let waiter = std::thread::spawn(move || other.wait());
        std::thread::sleep(Duration::from_millis(20));
        maps.set(Held::NotNeeded);
        assert_eq!(waiter.join().expect("the waiting thread ends"), Held::NotNeeded);
    }
}
