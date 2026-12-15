// <wtl> project: orca | file: crates/friends/examples/against_service.rs | author: watchthelight </wtl>
//! The Rust client against a running copy of the report service, normally `wrangler dev`:
//!   cargo run -p orca-friends --example against_service -- http://127.0.0.1:8799
//! Two made-up people with fresh ids befriend each other by code, one lists a Pod, the other
//! sees it and gets the invitation, and both are forgotten at the end.

use std::sync::Arc;

use orca_friends::{Identity, Listing, Me, Service};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::args().nth(1).unwrap_or_else(|| "http://127.0.0.1:8799".into());
    let kai = Service::at(&base, Arc::new(Identity::generate()?))?;
    let ren = Service::at(&base, Arc::new(Identity::generate()?))?;
    for (service, name) in [(&kai, "Kai"), (&ren, "Ren")] {
        service
            .put_me(&Me {
                name: name.into(),
                hue: 200,
                picture: None,
                show_online: true,
                share_stats: false,
            })
            .await?;
    }
    let code = kai.new_code().await?;
    println!("Kai's code: {}", code.code);
    ren.ask_by_code(&code.code).await?;
    let waiting = kai.friends().await?;
    println!("Kai has {} request(s), from {}", waiting.incoming.len(), waiting.incoming[0].name);
    kai.answer(orca_friends::OrcaId::parse(&waiting.incoming[0].id).ok_or("id")?, true).await?;
    ren.here(Some(&Listing {
        invitation: "orca://join/made-up-for-a-test".into(),
        provider: "tidal".into(),
        people: 1,
        seats: 3,
    }))
    .await?;
    kai.here(None).await?;
    let friends = kai.friends().await?;
    let friend = &friends.friends[0];
    println!(
        "Kai's friend {}: online {}, hosting {:?}",
        friend.person.name, friend.online, friend.hosting
    );
    let listed = kai.listed().await?;
    let pod = listed.iter().find(|pod| pod.host.name == "Ren").ok_or("Ren's Pod is not listed")?;
    println!(
        "listed: {} on {}, {}/{}, friend {}",
        pod.host.name, pod.provider, pod.people, pod.seats, pod.friend
    );
    let invitation = kai.ask_to_join(ren.id()).await?;
    println!("invitation handed over: {invitation}");
    kai.forget_me().await?;
    ren.forget_me().await?;
    println!("all passed");
    Ok(())
}
