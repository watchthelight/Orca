// <wtl> project: orca | file: crates/diag/examples/short_link.rs | author: watchthelight </wtl>
//! A live check of short links against the report service: seals a made-up ticket under a fresh
//! token, leaves it with the service, takes it back, opens it, and takes it a second time,
//! which must find nothing. Contacts api.orca.watchthelight.org only.
//!
//! cargo run -p orca-diag --example short_link

use orca_diag::report;
use orca_protocol::invite::{SECRET_LEN, ShortToken, Ticket};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let ticket = Ticket { host: [3u8; 32], secret: [5u8; SECRET_LEN], relay: None };
    let token = ShortToken::random().expect("random");
    let sealed = token.seal(&ticket).expect("seal");
    let id = token.lookup_id();
    report::put_link(&id, &sealed).await.expect("put");
    println!("left {} sealed bytes", sealed.len());
    let taken = report::take_link(&id).await.expect("take").expect("it is there");
    assert_eq!(token.open(&taken).expect("open"), ticket);
    println!("took it back and it opened to the same ticket");
    assert!(report::take_link(&id).await.expect("take again").is_none());
    println!("a second take found nothing: the link works once");
    println!(
        "link: https://orca.watchthelight.org/j#{} ({} characters)",
        token.as_str(),
        33 + token.as_str().len()
    );
}
