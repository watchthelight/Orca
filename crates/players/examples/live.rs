// <wtl> project: orca | file: crates/players/examples/live.rs | author: watchthelight </wtl>
//! Drives the real players from the command line, for the live checks.
//!
//! ```text
//! live discover
//! live launch <spotify|tidal|youtube-music|qobuz|apple-music|soundcloud>
//! live restart <provider>               close it, start it with its debugging port
//! live attached <provider>              does its page answer on the port
//! live search <provider> <text>        ask the player's own catalog, through its page
//! live liked spotify <id>...            which tracks are in Liked Songs, through the app
//! live like spotify <id> <on|off>       likes a track or takes the like back, through the app
//! live library spotify <op> [json]       any request of spotify-library.js, the answer in short
//! live observe <provider> [seconds]
//! live play|pause <provider>
//! live seek <provider> <ms>
//! live volume <provider> [level]
//! live press <provider>                own volume to 0 first, then play, seek, pause, seek back
//! live load <provider> <id> <steps> <start_ms> [--title T] [--artist A] [--duration MS] [--runs N]
//!                                       [--volume L]  choose a level first, as the app does
//!                                       [--stay S]  for a page player: watch on for S seconds
//! live playwatch <provider> [seconds]     play, count the publications, pause
//! live levels <provider> <seconds> <id>...  for each track: load, play, and print with the time
//!                                       of day the state and the player's own level every 50 ms,
//!                                       then pause. Run scripts/probes/session-watch.ps1 next to
//!                                       it for the mixer sessions.
//! ```
//!
//!
//! YouTube Music (`youtube-music` or `ytm`) knows observe, play, pause, seek, volume, mute and
//! load, through its page alone, and the commands above `observe`.
//!
//! Anything audible: set both players to 1 percent first (scripts/probes/app-audio.ps1), keep it
//! short, and put volume, track, position and window back afterwards.

#[cfg(not(windows))]
fn main() {
    eprintln!("This example drives the Windows players.");
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    runtime.block_on(windows_main())
}

#[cfg(windows)]
type Failure = Box<dyn std::error::Error>;

/// The time of day in UTC to the millisecond, as scripts/probes/session-watch.ps1 prints it.
#[cfg(windows)]
fn clock() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
        % 86_400_000;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// Prints what the players crate logs, with the same clock, for `levels`.
#[cfg(windows)]
struct Lines;

#[cfg(windows)]
impl log::Log for Lines {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.target().starts_with("orca")
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            println!("{} log {}", clock(), record.args());
        }
    }
    fn flush(&self) {}
}

#[cfg(windows)]
static LINES: Lines = Lines;

#[cfg(windows)]
fn parse_provider(text: &str) -> Result<orca_protocol::ProviderKind, Failure> {
    match text.to_ascii_lowercase().as_str() {
        "spotify" => Ok(orca_protocol::ProviderKind::Spotify),
        "tidal" => Ok(orca_protocol::ProviderKind::Tidal),
        "youtube-music" | "ytm" => Ok(orca_protocol::ProviderKind::YoutubeMusic),
        "qobuz" => Ok(orca_protocol::ProviderKind::Qobuz),
        "apple-music" | "apple" => Ok(orca_protocol::ProviderKind::AppleMusic),
        "soundcloud" | "sc" => Ok(orca_protocol::ProviderKind::SoundCloud),
        other => Err(format!(
            "unknown provider {other:?}, use spotify, tidal, youtube-music, qobuz, apple-music or soundcloud"
        )
        .into()),
    }
}

#[cfg(windows)]
fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

#[cfg(windows)]
async fn windows_main() -> Result<(), Failure> {
    use orca_players::{
        Expect, LoadRequest, Player, WinMediaPlayer, discover, foreground_window, launch,
    };
    use std::time::Duration;
    use tokio::time::{Instant, sleep};

    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("discover");
    if command == "discover" {
        for presence in discover().await {
            println!("{presence:?}");
        }
        return Ok(());
    }
    let provider = parse_provider(args.get(1).ok_or("a provider is needed")?)?;
    if command == "launch" {
        launch(provider).await?;
        println!("opened {provider:?}");
        return Ok(());
    }
    if command == "restart" {
        let started = Instant::now();
        orca_players::restart(provider).await?;
        for _ in 0..80 {
            if orca_players::attach::reachable(provider).await {
                break;
            }
            sleep(Duration::from_millis(250)).await;
        }
        println!(
            "restarted {provider:?}; its page answers: {} after {} ms",
            orca_players::attach::reachable(provider).await,
            started.elapsed().as_millis()
        );
        return Ok(());
    }
    if command == "search" {
        // The player's own catalog, through its page: what the Pod screen's search asks.
        let text = args.get(2).ok_or("a search text is needed")?;
        let question = orca_players::attach::Question::Search(text, 5);
        for row in orca_players::attach::lookup(provider, question).await? {
            println!(
                "{} | {} | {} | {} ms",
                row["id"], row["title"], row["artists"], row["durationMs"]
            );
        }
        return Ok(());
    }
    if command == "starting" {
        // The same search asked four times a second while the player starts, for as many
        // seconds as the third argument says: what a lookup gets in that time, and whether it
        // counts as no answer (asked again) or as an answer (docs/evidence/e2e/
        // lookup-while-starting.md). Start the player right before, or right after.
        let text = args.get(2).ok_or("a search text is needed")?;
        let seconds: u64 = args.get(3).and_then(|n| n.parse().ok()).unwrap_or(30);
        let began = std::time::Instant::now();
        let mut last = String::new();
        while began.elapsed() < Duration::from_secs(seconds) {
            let question = orca_players::attach::Question::Search(text, 5);
            let said = match orca_players::attach::lookup(provider, question).await {
                Ok(rows) => format!(
                    "answered: {} tracks, first {}",
                    rows.len(),
                    rows.first().map_or("none".to_owned(), |row| row["title"].to_string())
                ),
                Err(error) => format!(
                    "{}: {error}",
                    if error.unanswered() {
                        "no answer, asked again"
                    } else {
                        "an answer, the end"
                    }
                ),
            };
            if said != last {
                println!("+{:.1} s  {said}", began.elapsed().as_secs_f32());
                last = said;
            }
            sleep(Duration::from_millis(250)).await;
        }
        return Ok(());
    }
    if command == "liked" || command == "like" {
        // Spotify's Liked Songs, through the app's own library service (decision 0015).
        let ids: Vec<String> = if command == "like" {
            vec![args.get(2).ok_or("a track id is needed")?.clone()]
        } else {
            args.iter().skip(2).cloned().collect()
        };
        let like = match (command, args.get(3).map(String::as_str)) {
            ("like", Some("on")) => Some(true),
            ("like", Some("off")) => Some(false),
            ("like", _) => return Err("say on or off".into()),
            _ => None,
        };
        println!("{:?}", orca_players::attach::spotify_liked(&ids, like).await?);
        return Ok(());
    }
    if command == "library" {
        let op = args.get(2).ok_or("a request is needed")?;
        let json: serde_json::Value =
            serde_json::from_str(args.get(3).map_or("{}", String::as_str))?;
        let answer = orca_players::attach::spotify_library(op, json).await?;
        let text = answer.to_string();
        println!("{} bytes: {}", text.len(), text.chars().take(700).collect::<String>());
        return Ok(());
    }
    if command == "attached" {
        println!("{provider:?} page answers: {}", orca_players::attach::reachable(provider).await);
        return Ok(());
    }
    if orca_players::attach::web_page(provider).is_some() {
        return page_player(&orca_players::WebPlayer::start(provider), command, &args).await;
    }
    if provider == orca_protocol::ProviderKind::Qobuz {
        return page_player(&orca_players::QobuzPlayer::start(None), command, &args).await;
    }
    let player = WinMediaPlayer::start(provider).await?;
    println!("capabilities: {:?}", player.capabilities());
    println!("start: {:?}", player.observe());

    match command {
        "observe" => {
            let seconds: u64 = args.get(2).map_or(Ok(5), |s| s.parse())?;
            let started = Instant::now();
            let mut rx = player.watch();
            let mut count = 0u64;
            while started.elapsed() < Duration::from_secs(seconds) {
                if tokio::time::timeout(Duration::from_millis(200), rx.changed()).await.is_ok() {
                    count += 1;
                    let now = Instant::now();
                    let seen = rx.borrow_and_update().clone();
                    println!(
                        "+{:5} ms #{}: {:?} {:?} pos={:?} now={:?}",
                        started.elapsed().as_millis(),
                        seen.changed,
                        seen.state,
                        seen.track.as_ref().map(|t| (&t.title, &t.artists, t.duration_ms)),
                        seen.position.map(|p| (p.ms, now.duration_since(p.at).as_millis())),
                        seen.position_at(now),
                    );
                }
            }
            println!("{count} publications in {seconds} s; stats {:?}", player.stats());
            println!("audio {:?}", player.audio_state());
        }
        "play" => println!("play -> {:?}", player.play().await),
        "pause" => println!("pause -> {:?}", player.pause().await),
        "seek" => {
            let ms: u32 = args.get(2).ok_or("a position in ms is needed")?.parse()?;
            let started = Instant::now();
            let result = player.seek(ms).await;
            let seen = player.observe();
            println!(
                "seek {ms} -> {result:?} in {} ms, reported {:?}",
                started.elapsed().as_millis(),
                seen.position.map(|p| p.ms)
            );
        }
        "press" => {
            // Silent by construction: the player's own volume goes to 0 through its page first,
            // and nothing plays unless the page took it and reads 0 back. The mixer mute alone
            // did not keep a run silent on 2026-12-13 (a player can play on another device).
            use orca_protocol::PlayerState;
            let until = |want: PlayerState| {
                let mut rx = player.watch();
                async move {
                    let started = Instant::now();
                    while rx.borrow_and_update().state != want {
                        if started.elapsed() > Duration::from_secs(4) {
                            return None;
                        }
                        let _ =
                            tokio::time::timeout(Duration::from_millis(100), rx.changed()).await;
                    }
                    Some(started.elapsed().as_millis())
                }
            };
            let home = player.observe().position.map_or(0, |p| p.ms);
            let level = player.volume().await.ok_or("the player's volume cannot be read")?;
            let presses = player.stats().page_presses;
            let started = Instant::now();
            player.set_volume(0.0).await?;
            let quiet = player.volume().await;
            if player.stats().page_presses == presses || quiet != Some(0.0) {
                // Put back whatever may have moved, and stop before anything plays.
                let _ = player.set_volume(level).await;
                return Err(format!(
                    "the page did not take volume 0 (read {quiet:?}); nothing played"
                )
                .into());
            }
            println!(
                "own volume {level} -> 0 in {} ms, at {home} ms",
                started.elapsed().as_millis()
            );
            let started = Instant::now();
            let result = player.play().await;
            println!(
                "play -> {result:?} in {} ms, playing after {:?} ms",
                started.elapsed().as_millis(),
                until(PlayerState::Playing).await
            );
            sleep(Duration::from_millis(1200)).await;
            let started = Instant::now();
            let result = player.seek(home + 20_000).await;
            println!(
                "seek while playing -> {result:?} in {} ms, at {:?}",
                started.elapsed().as_millis(),
                player.observe().position_at(Instant::now())
            );
            sleep(Duration::from_millis(800)).await;
            let started = Instant::now();
            let result = player.pause().await;
            println!(
                "pause -> {result:?} in {} ms, paused after {:?} ms",
                started.elapsed().as_millis(),
                until(PlayerState::Paused).await
            );
            let started = Instant::now();
            let result = player.seek(home).await;
            println!(
                "seek while paused -> {result:?} in {} ms, at {:?}",
                started.elapsed().as_millis(),
                player.observe().position.map(|p| p.ms)
            );
            let started = Instant::now();
            let result = player.set_volume(level).await;
            println!(
                "own volume back to {level} -> {result:?} in {} ms, reads {:?}",
                started.elapsed().as_millis(),
                player.volume().await
            );
            println!("stats {:?}", player.stats());
        }
        "volume" => {
            println!("volume {:?} audio {:?}", player.volume().await, player.audio_state());
            if let Some(level) = args.get(2) {
                let level: f32 = level.parse()?;
                println!("set {level} -> {:?}", player.set_volume(level).await);
                println!("volume {:?} audio {:?}", player.volume().await, player.audio_state());
            }
        }
        "load" => {
            let id = args.get(2).ok_or("a track id is needed")?.clone();
            let steps: u32 = args.get(3).ok_or("steps are needed")?.parse()?;
            let start_ms: u32 = args.get(4).ok_or("start_ms is needed")?.parse()?;
            let request = LoadRequest {
                id,
                steps,
                start_ms,
                expect: Expect {
                    title: flag(&args, "--title").unwrap_or_else(|| "Subwoofer Lullaby".into()),
                    artists: vec![flag(&args, "--artist").unwrap_or_else(|| "C418".into())],
                    duration_ms: flag(&args, "--duration").map_or(Ok(208_562), |d| d.parse())?,
                },
            };
            let runs: u32 = flag(&args, "--runs").map_or(Ok(1), |r| r.parse())?;
            if let Some(level) = flag(&args, "--volume") {
                println!("set_volume -> {:?}", player.set_volume(level.parse()?).await);
            }
            for run in 1..=runs {
                let audio_before = player.audio_state();
                let focus_before = foreground_window();
                // Sample the audio session while the load runs: how long was the player
                // playing (by the media controls) while its session was not muted.
                let sampler = {
                    let rx = player.watch();
                    let probe = Probe { provider };
                    tokio::spawn(async move { probe.sample(rx).await })
                };
                let started = Instant::now();
                let result = player.load(&request).await;
                let wall = started.elapsed();
                sampler.abort();
                let (samples, exposed, ever_muted) = Probe { provider }.take();
                println!("run {run}: {result:?}");
                println!(
                    "  wall {} ms; samples {samples}, playing and unmuted {exposed}, muted at some sample: {ever_muted}",
                    wall.as_millis()
                );
                println!(
                    "  audio before {audio_before:?} after {:?}; focus before {focus_before:#x} after {:#x}",
                    player.audio_state(),
                    foreground_window()
                );
                if flag(&args, "--volume").is_some() {
                    // When does the player write a level of its own into the mixer after a load.
                    let mut last = player.audio_state().map(|audio| audio.volume);
                    let from = Instant::now();
                    while from.elapsed() < Duration::from_secs(3) {
                        sleep(Duration::from_millis(10)).await;
                        let now = player.audio_state().map(|audio| audio.volume);
                        if now != last {
                            println!(
                                "  level {last:?} -> {now:?} {} ms after the load",
                                from.elapsed().as_millis()
                            );
                            last = now;
                        }
                    }
                }
                println!("  observation {:?}", player.observe());
                println!(
                    "  loads through the page so far {}; last page miss {:?}",
                    player.stats().page_loads,
                    player.page_miss()
                );
                sleep(Duration::from_millis(800)).await;
            }
        }
        "levels" => {
            let seconds: u64 = args.get(2).ok_or("seconds are needed")?.parse()?;
            let stamp = clock;
            log::set_logger(&LINES).ok();
            log::set_max_level(log::LevelFilter::Info);
            for id in args.iter().skip(3) {
                let request = LoadRequest {
                    id: id.clone(),
                    steps: 3,
                    start_ms: 0,
                    expect: Expect { title: String::new(), artists: Vec::new(), duration_ms: 0 },
                };
                println!("{} load {id}", stamp());
                let result = player.load(&request).await;
                println!(
                    "{} loaded {:?}",
                    stamp(),
                    result.as_ref().map(|_| "ok").map_err(|e| e.to_string())
                );
                println!("{} own level {:?}", stamp(), player.volume().await);
                println!("{} play -> {:?}", stamp(), player.play().await);
                let from = Instant::now();
                let mut last = (player.observe().state, None);
                while from.elapsed() < Duration::from_secs(seconds) {
                    let now = (player.observe().state, player.volume().await);
                    if now != last {
                        println!("{} state {:?} own {:?}", stamp(), now.0, now.1);
                        last = now;
                    }
                    sleep(Duration::from_millis(50)).await;
                }
                println!("{} pause -> {:?}", stamp(), player.pause().await);
                sleep(Duration::from_millis(1500)).await;
            }
        }
        "playwatch" => {
            let seconds: u64 = args.get(2).map_or(Ok(5), |s| s.parse())?;
            let before = player.stats();
            let mut rx = player.watch();
            rx.borrow_and_update();
            println!("play -> {:?}", player.play().await);
            let started = Instant::now();
            let mut stamps = Vec::new();
            while started.elapsed() < Duration::from_secs(seconds) {
                if tokio::time::timeout(Duration::from_millis(100), rx.changed()).await.is_ok() {
                    stamps.push(started.elapsed().as_millis());
                    rx.borrow_and_update();
                }
            }
            println!("pause -> {:?}", player.pause().await);
            let after = player.stats();
            println!("observation changes in {seconds} s at ms offsets: {stamps:?}");
            println!(
                "timeline events {}, playback events {}, media events {}",
                after.timeline_events - before.timeline_events,
                after.playback_events - before.playback_events,
                after.media_events - before.media_events
            );
        }
        other => return Err(format!("unknown command {other:?}").into()),
    }
    Ok(())
}

/// Samples the player's audio session against what the media controls report.
#[cfg(windows)]
struct Probe {
    provider: orca_protocol::ProviderKind,
}

#[cfg(windows)]
static SAMPLES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static EXPOSED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(windows)]
static MUTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(windows)]
impl Probe {
    async fn sample(&self, rx: tokio::sync::watch::Receiver<orca_players::Observation>) {
        use std::sync::atomic::Ordering::Relaxed;
        SAMPLES.store(0, Relaxed);
        EXPOSED.store(0, Relaxed);
        MUTED.store(0, Relaxed);
        // A second player object only for its audio_state.
        let Ok(reader) = orca_players::WinMediaPlayer::start(self.provider).await else { return };
        loop {
            let playing = rx.borrow().state == orca_protocol::PlayerState::Playing;
            if let Some(audio) = reader.audio_state() {
                SAMPLES.fetch_add(1, Relaxed);
                if audio.muted {
                    MUTED.fetch_add(1, Relaxed);
                } else if playing {
                    EXPOSED.fetch_add(1, Relaxed);
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    fn take(&self) -> (u32, u32, u32) {
        use std::sync::atomic::Ordering::Relaxed;
        (SAMPLES.load(Relaxed), EXPOSED.load(Relaxed), MUTED.load(Relaxed))
    }
}

/// The commands for a player that is watched through its page: YouTube Music and Qobuz.
#[cfg(windows)]
async fn page_player(
    player: &dyn orca_players::Player,
    command: &str,
    args: &[String],
) -> Result<(), Failure> {
    use orca_players::{Expect, LoadRequest};
    use std::time::Duration;
    use tokio::time::{Instant, sleep};

    // The first look at the page.
    sleep(Duration::from_millis(600)).await;
    println!("capabilities: {:?}", player.capabilities());
    println!("start: {:?}", player.observe());
    match command {
        "observe" => {
            let seconds: u64 = args.get(2).map_or(Ok(5), |s| s.parse())?;
            let started = Instant::now();
            let mut rx = player.watch();
            let mut count = 0u32;
            while started.elapsed() < Duration::from_secs(seconds) {
                if tokio::time::timeout(Duration::from_millis(200), rx.changed()).await.is_ok() {
                    count += 1;
                    let seen = rx.borrow().clone();
                    println!(
                        "{} {:?} {:?} at {:?}",
                        clock(),
                        seen.state,
                        seen.track.as_ref().map(|t| (&t.title, &t.artists, t.duration_ms)),
                        seen.position.map(|p| p.ms)
                    );
                }
            }
            println!("{count} publications in {seconds} s");
        }
        "play" => println!("play -> {:?}", player.play().await),
        "pause" => println!("pause -> {:?}", player.pause().await),
        "seek" => {
            let ms: u32 = args.get(2).ok_or("a position is needed")?.parse()?;
            let started = Instant::now();
            println!("seek -> {:?} in {} ms", player.seek(ms).await, started.elapsed().as_millis());
        }
        "volume" => {
            if let Some(level) = args.get(2) {
                println!("set -> {:?}", player.set_volume(level.parse()?).await);
            }
            println!("volume {:?}", player.volume().await);
        }
        "mute" => {
            let on = args.get(2).map(String::as_str) != Some("off");
            println!("mute {on} -> {:?}; held {}", player.set_muted(on).await, player.muted());
        }
        "load" => {
            let id = args.get(2).ok_or("an id is needed")?.clone();
            let start_ms: u32 = args.get(4).map_or(Ok(0), |s| s.parse())?;
            let request = LoadRequest {
                id,
                steps: 0,
                start_ms,
                expect: Expect {
                    title: flag(args, "--title").unwrap_or_default(),
                    artists: flag(args, "--artist").into_iter().collect(),
                    duration_ms: flag(args, "--duration").map_or(Ok(0), |s| s.parse())?,
                },
            };
            let runs: u32 = flag(args, "--runs").map_or(Ok(1), |s| s.parse())?;
            for run in 0..runs {
                let result = player.load(&request).await;
                println!("{} load {run} -> {result:?}", clock());
                sleep(Duration::from_millis(400)).await;
                println!("{} after {:?}", clock(), player.observe());
            }
            // What a load that gave up leaves behind is seen to while the player is watched.
            if let Some(seconds) = flag(args, "--stay") {
                sleep(Duration::from_secs(seconds.parse()?)).await;
                println!("{} at the end {:?}", clock(), player.observe());
            }
        }
        other => return Err(format!("{other:?} is not a command for this player").into()),
    }
    Ok(())
}
