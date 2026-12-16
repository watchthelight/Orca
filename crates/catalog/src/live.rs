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

/// What a yes or no about ten tracks costs: one call for all their codes, against the full
/// lookup of each code with its albums read (2.5.5).
#[tokio::test]
#[ignore = "calls the live TIDAL API"]
async fn live_ten_codes_in_one_call_against_one_lookup_each() {
    let catalog = tidal();
    // Ten recordings: C418, Snail's House and others, and one code that is nobody's.
    let codes: Vec<String> = [
        "TCAAW1157080",
        "TCAAW1157071",
        "TCABR1368227",
        "TCAAW1157082",
        "TCJPL2055648",
        "GBAYE0601498",
        "USUM71703861",
        "GBUM71029604",
        "USRC11700142",
        "USAAA2600001",
    ]
    .iter()
    .map(|code| (*code).to_owned())
    .collect();
    assert!(catalog.isrcs_at_once() >= codes.len());

    let started = Instant::now();
    let light = catalog.by_isrcs(&codes).await.expect("ten codes in one call");
    let one_call = started.elapsed();
    let had = |code: &str| light.iter().any(|t| t.track.isrc.as_deref() == Some(code));
    let there: Vec<&String> = codes.iter().filter(|code| had(code)).collect();
    eprintln!(
        "LIVE by_isrcs: {} codes in one call, {} ms, {} tracks, {} of the codes found, steps read for {}",
        codes.len(),
        one_call.as_millis(),
        light.len(),
        there.len(),
        light.iter().filter(|t| t.steps.is_some()).count()
    );

    let started = Instant::now();
    let mut full = 0;
    let mut slowest = 0;
    for code in &codes {
        let one = Instant::now();
        let found = catalog.by_isrc(code).await.expect("one code");
        slowest = slowest.max(one.elapsed().as_millis());
        full += usize::from(!found.is_empty());
    }
    eprintln!(
        "LIVE by_isrc: the same {} codes one after another with their albums, {} ms in all, slowest {} ms, {} found",
        codes.len(),
        started.elapsed().as_millis(),
        slowest,
        full
    );
    assert_eq!(there.len(), full, "the light lookup finds what the full one finds");
}
