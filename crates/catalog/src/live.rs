// <wtl> project: orca | file: crates/catalog/src/live.rs | author: watchthelight </wtl>
//! Live tests against the real TIDAL API. They are ignored by default and need the development
//! credentials in `ORCA_TIDAL_CLIENT_ID` and `ORCA_TIDAL_CLIENT_SECRET`:
//! `cargo test -p orca-catalog -- --ignored --nocapture`.
//! Each prints what it measured. Nothing here prints a token or a credential.

use std::sync::Arc;
use std::time::Instant;

use orca_protocol::{AvailabilityState, ProviderKind, ProviderRef, Track};

use crate::token::{ClientCredentials, TokenSource};
use crate::{Catalog, Resolver, TidalCatalog};

fn tidal() -> TidalCatalog {
    TidalCatalog::from_env().expect("set ORCA_TIDAL_CLIENT_ID and ORCA_TIDAL_CLIENT_SECRET")
}

fn ids(found: &[crate::CatalogTrack]) -> Vec<String> {
    found.iter().filter_map(|t| t.id_in(ProviderKind::Tidal)).map(str::to_owned).collect()
}

#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_token() {
    let source = ClientCredentials::tidal_from_env().expect("credentials in the environment");
    let started = Instant::now();
    let token = source.access_token().await.expect("token");
    eprintln!(
        "LIVE token: obtained in {} ms, length {}",
        started.elapsed().as_millis(),
        token.expose().len()
    );
    assert!(!token.is_empty());
}

#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_search() {
    let started = Instant::now();
    let found = tidal().search("Subwoofer Lullaby C418", 5).await.expect("search");
    eprintln!(
        "LIVE search: {} results in {} ms: {:?}",
        found.len(),
        started.elapsed().as_millis(),
        ids(&found)
    );
    for t in &found {
        eprintln!(
            "  {} | {} | {}ms | isrc {:?}",
            t.track.title,
            t.track.artists.join(", "),
            t.track.duration_ms,
            t.track.isrc
        );
    }
    assert!(found.iter().any(|t| t.track.title.contains("Subwoofer Lullaby")));
}

#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_by_isrc_reference_pair() {
    let started = Instant::now();
    let found = tidal().by_isrc("TCAAW1157071").await.expect("lookup");
    eprintln!(
        "LIVE by_isrc TCAAW1157071: {} results in {} ms: {:?} steps {:?}",
        found.len(),
        started.elapsed().as_millis(),
        ids(&found),
        found.iter().map(|t| t.steps).collect::<Vec<_>>()
    );
    assert!(ids(&found).contains(&"488529245".to_owned()));
}

#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_by_id_with_album_position() {
    let started = Instant::now();
    let found = tidal().by_id("488529245").await.expect("lookup").expect("track exists");
    eprintln!(
        "LIVE by_id 488529245: {} ms, '{}' by {:?}, {} ms long, album {:?}, steps {:?}, artwork {:?}",
        started.elapsed().as_millis(),
        found.track.title,
        found.track.artists,
        found.track.duration_ms,
        found.album_id,
        found.steps,
        found.artwork
    );
    assert_eq!(found.track.isrc.as_deref(), Some("TCAAW1157071"));
    assert!(found.steps.is_some());
}

#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_by_isrc_second_track() {
    let started = Instant::now();
    let found = tidal().by_isrc("USMTD1303437").await.expect("lookup");
    eprintln!(
        "LIVE by_isrc USMTD1303437: {} results in {} ms: {:?} steps {:?}",
        found.len(),
        started.elapsed().as_millis(),
        ids(&found),
        found.iter().map(|t| t.steps).collect::<Vec<_>>()
    );
    assert!(!found.is_empty());
}

#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_resolver_finds_the_reference_track_by_text() {
    let resolver = Resolver::new(Arc::new(tidal()));
    let wanted = Track {
        artwork: None,
        isrc: None,
        title: "Subwoofer Lullaby".to_owned(),
        artists: vec!["C418".to_owned()],
        album: None,
        version: None,
        duration_ms: 208_562,
        explicit: None,
        year: None,
        refs: vec![ProviderRef {
            provider: ProviderKind::Spotify,
            id: "2hLRXbh7TwezpksciMibG1".to_owned(),
        }],
    };
    let started = Instant::now();
    let report = resolver.resolve_detailed(&wanted).await;
    let found = report.resolution.found.as_ref().expect("a track was found");
    eprintln!(
        "LIVE resolver: {:?} confidence {:?} via {:?} in {} ms: id {:?}, steps {:?}, {} ms long",
        report.resolution.availability.state,
        report.resolution.availability.confidence,
        report.source,
        started.elapsed().as_millis(),
        found.id_in(ProviderKind::Tidal),
        found.steps,
        found.track.duration_ms
    );
    assert_eq!(report.resolution.availability.state, AvailabilityState::Matched);
}
