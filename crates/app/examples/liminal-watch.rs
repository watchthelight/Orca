// <wtl> project: orca | file: crates/app/examples/liminal-watch.rs | author: watchthelight </wtl>
//! Watches public Liminal profiles for real, with Orca's own reader, one read of the front of
//! each every `<seconds>` (no faster than 180), and logs who is fronting, in order. No window.
//!
//! `cargo run -p orca-app --example liminal-watch -- <seconds> <hours> <folder> <profile>...`
//!
//! Whenever a profile's front is two or more members, or changes after that, the pictures of
//! those fronting are saved under `<folder>/<profile>/<n>/` (`<k>.webp` in the site's order and
//! `names.txt`). Keep the folder outside the repository: those are real members' pictures.

use std::io::Write;
use std::time::{Duration, Instant};

use orca_app::liminal::{Reader, Snapshot, parse_profile_url};

fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{secs} {:02}:{:02}:{:02}Z", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
}

fn names(snapshot: &Snapshot) -> Vec<String> {
    snapshot.fronting.iter().map(|each| each.member.name.clone()).collect()
}

type Watched = (String, Option<Snapshot>, Vec<String>, u32);

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        eprintln!("usage: liminal-watch <seconds> <hours> <folder> <profile>...");
        std::process::exit(2);
    }
    let every = Duration::from_secs(args[0].parse::<u64>().expect("seconds").max(180));
    let hours: f64 = args[1].parse().expect("hours");
    let folder = std::path::PathBuf::from(&args[2]);
    std::fs::create_dir_all(&folder).expect("folder");
    let end = Instant::now() + Duration::from_secs_f64(hours * 3600.0);
    let reader = Reader::new(None).expect("reader");
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("watch.log"))
        .expect("log");
    let mut say = |line: String| {
        println!("{line}");
        let _ = writeln!(log, "{line}");
        let _ = log.flush();
    };
    let mut watched: Vec<Watched> = Vec::new();
    for text in &args[3..] {
        let name = parse_profile_url(text).expect("profile address");
        watched.push((name, None, Vec::new(), 0));
    }
    let mut round: u64 = 0;
    while Instant::now() < end {
        for (name, held, last, saved) in &mut watched {
            // One full read the first time and once an hour after; one call otherwise.
            let full = held.is_none() || round.is_multiple_of((3600 / every.as_secs()).max(1));
            let result = match (&*held, full) {
                (Some(before), false) => reader.read_front(before).await,
                _ => reader.read_all(name).await,
            };
            match result {
                Err(failure) => say(format!("{} {name} FAILED {failure:?}", stamp())),
                Ok(snapshot) => {
                    let now = names(&snapshot);
                    let changed = *last != now || held.is_none();
                    say(format!(
                        "{} {name} shares={} fronting={} {:?}{}",
                        stamp(),
                        snapshot.shares_front,
                        now.len(),
                        now,
                        if changed { " CHANGED" } else { "" }
                    ));
                    if snapshot.fronting.len() >= 2 && changed {
                        *saved += 1;
                        let dir = folder.join(&*name).join(saved.to_string());
                        std::fs::create_dir_all(&dir).expect("dir");
                        let mut text = String::new();
                        for (k, each) in snapshot.fronting.iter().enumerate() {
                            text.push_str(&format!(
                                "{}\t{}\t{}\t{}\n",
                                each.member.name,
                                each.member.color.as_deref().unwrap_or("-"),
                                each.member.picture.as_deref().unwrap_or("-"),
                                each.since.as_deref().unwrap_or("-")
                            ));
                            if let Some(address) = &each.member.picture {
                                match reader.picture(address).await {
                                    Ok(bytes) => {
                                        std::fs::write(dir.join(format!("{k}.webp")), bytes)
                                            .expect("write");
                                    }
                                    Err(failure) => say(format!("picture {k}: {failure:?}")),
                                }
                            }
                        }
                        std::fs::write(dir.join("names.txt"), text).expect("write");
                        say(format!("saved the front of {name} to {}", dir.display()));
                    }
                    *last = now;
                    *held = Some(snapshot);
                }
            }
        }
        round += 1;
        tokio::time::sleep(every).await;
    }
    say(format!("{} watch ended", stamp()));
}
