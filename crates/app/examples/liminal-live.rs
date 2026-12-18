// <wtl> project: orca | file: crates/app/examples/liminal-live.rs | author: watchthelight </wtl>
//! Reads one public Liminal profile for real, with Orca's own reader, and prints what it got.
//! To prepare a signed-in test, pass `--open-window` alone. It opens Orca's Liminal
//! window and leaves sign-in to the listener. It reads and prints no private data.
//! For a public profile, run by hand with network:
//!
//! `cargo run -p orca-app --example liminal-live -- <url or name> [picture folder]`
//!
//! With a folder, the pictures of the first four members are saved there. Keep that folder
//! outside the repository.

use orca_app::liminal::{Reader, parse_profile_url};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let Some(text) = args.next() else {
        eprintln!("usage: liminal-live --open-window | <url or name> [picture folder]");
        std::process::exit(2);
    };
    if text == "--open-window" {
        orca_players::open_liminal_window().await.expect("open Liminal");
        return;
    }
    let folder = args.next().map(std::path::PathBuf::from);
    let Some(name) = parse_profile_url(&text) else {
        eprintln!("not a profile address");
        std::process::exit(2);
    };
    let reader = Reader::new(None).expect("reader");
    let snapshot = match reader.read_all(&name).await {
        Ok(snapshot) => snapshot,
        Err(failure) => {
            println!("FAILED: {failure:?}");
            std::process::exit(1);
        }
    };
    println!("system: {} / {}", snapshot.system_name, snapshot.display_name);
    println!("shares_front: {}", snapshot.shares_front);
    println!("members: {}", snapshot.members.len());
    for (n, member) in snapshot.members.iter().enumerate() {
        println!(
            "  {n} name={:?} aka={:?} color={:?} picture={:?}",
            member.name, member.nicknames, member.color, member.picture
        );
    }
    println!("fronting: {}", snapshot.fronting.len());
    for (n, each) in snapshot.fronting.iter().enumerate() {
        println!(
            "  {n} name={:?} aka={:?} since={:?} picture={:?}",
            each.member.name, each.member.nicknames, each.since, each.member.picture
        );
    }
    if let Some(folder) = folder {
        // The first four members, in the site's order, as `<n>.webp` (the pictures are WebP
        // files), with `names.txt` holding the names: what the co-fronting still reads.
        std::fs::create_dir_all(&folder).expect("folder");
        let mut names = String::new();
        for (n, member) in snapshot.members.iter().take(4).enumerate() {
            names.push_str(&member.name);
            names.push('\n');
            let Some(address) = &member.picture else { continue };
            match reader.picture(address).await {
                Ok(bytes) => {
                    std::fs::write(folder.join(format!("{n}.webp")), &bytes).expect("write");
                    println!("picture {n}: {} bytes", bytes.len());
                }
                Err(failure) => println!("picture {n}: {failure:?}"),
            }
        }
        std::fs::write(folder.join("names.txt"), names).expect("write");
    }
}
