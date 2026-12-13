// <wtl> project: orca | file: crates/update/examples/update.rs | author: watchthelight </wtl>
//! Tries the update path from the command line.
//!
//! ```text
//! update verify <latest.json> <Orca.exe> [current version]
//!     reads a build's update list and checks the program against it with the release key,
//!     without the network. For the files of a release workflow run.
//! update fetch <current version> <folder>
//!     asks the real release page as a copy of that version would, downloads what it offers,
//!     checks it and puts it in place of a stand-in file named Orca.exe in the folder.
//! ```

use std::path::Path;
use std::time::Instant;

use semver::Version;

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    runtime.block_on(run())
}

async fn run() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("verify") => {
            let list = std::fs::read_to_string(args.get(1).ok_or("the update list is needed")?)?;
            let program = std::fs::read(args.get(2).ok_or("the program is needed")?)?;
            let current = Version::parse(args.get(3).map_or("0.0.1", String::as_str))?;
            let offer = orca_update::read_list(&list, &current)?
                .ok_or("the list offers nothing newer than the current version")?;
            orca_update::verify(&offer, &program)?;
            println!(
                "version {} from {}: the signature holds for these {} bytes",
                offer.version,
                offer.url,
                program.len()
            );
        }
        Some("fetch") => {
            let current = Version::parse(args.get(1).ok_or("the current version is needed")?)?;
            let folder = Path::new(args.get(2).ok_or("a folder is needed")?);
            let started = Instant::now();
            let Some(offer) = orca_update::check(&current).await? else {
                println!(
                    "nothing newer than {current}, asked in {} ms",
                    started.elapsed().as_millis()
                );
                return Ok(());
            };
            println!("offered: {} after {} ms", offer.version, started.elapsed().as_millis());
            let program = orca_update::download(&offer).await?;
            println!(
                "downloaded and checked {} bytes after {} ms",
                program.len(),
                started.elapsed().as_millis()
            );
            std::fs::create_dir_all(folder)?;
            let running = folder.join(orca_update::PROGRAM);
            if !running.exists() {
                std::fs::write(&running, b"stand-in for the running program")?;
            }
            orca_update::place(&running, &program)?;
            println!("placed as {}", running.display());
        }
        _ => {
            return Err(
                "use: update verify <latest.json> <Orca.exe> | update fetch <version> <folder>"
                    .into(),
            );
        }
    }
    Ok(())
}
