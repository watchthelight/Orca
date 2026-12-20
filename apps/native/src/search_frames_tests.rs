// <wtl> project: orca | file: apps/native/src/search_frames_tests.rs | author: watchthelight </wtl>
//! Off-screen GPU checks of the Add panel. Run each test separately.
//! Only the simulated test can save frames. The live test uses the TIDAL
//! client id from the environment and the existing sign-in with Orca closed.

use super::{Face, Msg, Player, Shell, fixture, library_shell, made_hit, page};
use std::sync::Arc;
use std::time::Instant;

#[tokio::test]
#[ignore = "uses Orca's TIDAL sign-in with Orca closed, no player or playback"]
async fn live_tidal_search_and_library_order() {
    use orca_catalog::{
        AuthCodeSource, AuthConfig, CatalogError, Library, Secret, ShelfKind, TidalCatalog,
        TokenStore, WindowsCredentialStore,
    };
    use orca_protocol::ProviderKind;

    // Allow the normal token rotation, but never remove a stored sign-in in a probe.
    #[derive(Debug)]
    struct Kept(WindowsCredentialStore);
    impl TokenStore for Kept {
        fn load(&self) -> Result<Option<Secret>, CatalogError> {
            self.0.load()
        }
        fn save(&self, token: &Secret) -> Result<(), CatalogError> {
            self.0.save(token)
        }
        fn clear(&self) -> Result<(), CatalogError> {
            Ok(())
        }
    }

    let id = std::env::var("ORCA_TIDAL_CLIENT_ID").expect("set the app client id");
    let store = Kept(WindowsCredentialStore::new(ProviderKind::Tidal));
    let source = AuthCodeSource::new(AuthConfig::tidal(id), Arc::new(store)).expect("sign-in");
    let catalog = TidalCatalog::new(Arc::new(source.clone())).expect("catalog");
    let found = catalog.find("Subwoofer Lullaby C418").await.expect("search");
    assert!(found.tracks.len() >= 3, "need three tracks from live search");
    println!("TIDAL search returned {} tracks", found.tracks.len());
    assert!(source.missing_scopes().await.is_empty(), "sign in again for library access");
    let mut page = catalog.tracks(ShelfKind::Liked, "", None).await.expect("library");
    let playlists = catalog.playlists(None).await.expect("playlists");
    let albums = catalog.albums(None).await.expect("albums");
    if let Some(shelf) = playlists.items.iter().chain(&albums.items).max_by_key(|s| s.count)
        && shelf.count.is_none_or(|n| n as usize > page.items.len())
    {
        let other = catalog.tracks(shelf.kind, &shelf.id, None).await.expect("shelf");
        if other.items.len() > page.items.len() {
            page = other;
        }
    }
    println!("TIDAL library sample: {} tracks, next={}", page.items.len(), page.next.is_some());
    assert!(!page.items.is_empty(), "no library rows");
    let mut shell = search_shell(ProviderKind::Tidal);
    let mut draw = search_frames(false);
    let hits = |tracks: &[orca_catalog::CatalogTrack]| {
        tracks
            .iter()
            .map(|t| orca_app::pod::Hit { track: t.track.clone(), artwork: t.artwork.clone() })
            .collect::<Vec<_>>()
    };
    shell.finds.hits = Some(hits(&page.items));
    draw(&mut shell, 0, "library");
    let ids: Vec<_> =
        found.tracks.iter().map(|t| t.id_in(ProviderKind::Tidal).expect("id").to_owned()).collect();
    let flags = catalog.liked(&ids).await.expect("liked");
    shell.take_library(crate::library::Answered::Liked { ids, flags }, None);
    shell.finds.hits = Some(hits(&found.tracks));
    let before = draw(&mut shell, 0, "search");
    assert!(before.iter().all(Option::is_some));
    // The first draw requested the real artwork. Edit before collecting replies.
    let fonts = orca_ui::text::Fonts::new().expect("fonts");
    let mut tweens = orca_ui::anim::Tweens::default();
    let mut commands = Vec::new();
    let mut frame =
        orca_ui::window::Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
    frame.focused = Some(orca_interface::screens::pod::add::keys::FIELD);
    let start = Instant::now();
    for text in ["B", "a", "ch", " complete works"] {
        use orca_ui::window::{App, Compose, Event};
        App::event(&mut shell, Event::Compose(Compose::Commit(text.into())), &mut frame);
        assert!(shell.finds.due(Instant::now()).is_none());
        tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    }
    tokio::time::sleep(crate::finds::REST).await;
    let query = shell.finds.due(Instant::now()).expect("search due");
    assert_eq!(query, "Bach complete works");
    let (turn, query, plan) = shell.finds.begin(&query);
    assert_eq!(plan, crate::finds::Plan::Library(Player::Tidal));
    let address = found.tracks[2].artwork.as_deref().expect("cover address");
    while shell.covers.cover(address).is_none() && start.elapsed().as_secs() < 8 {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        shell.drain();
    }
    assert!(shell.covers.cover(address).is_some(), "cover missing");
    assert_eq!(before, draw(&mut shell, 0, "art"));
    let result = catalog.find(&query).await.expect("second search");
    shell.finds.answer(turn, query, Ok(crate::finds::Answer::tracks(hits(&result.tracks))), false);
    draw(&mut shell, 0, "replacement");
    assert!(shell.shown_hits().iter().map(|h| &h.track).eq(result.tracks.iter().map(|t| &t.track)));

    // A public album exercises paging even when the saved library is short.
    let album = result.albums.iter().max_by_key(|a| a.count).expect("album");
    let mut tracks = catalog.tracks(album.kind, &album.id, None).await.expect("album tracks");
    let mut pages = 1;
    for _ in 0..4 {
        let Some(next) = tracks.next.take() else { break };
        let more = catalog.tracks(album.kind, &album.id, Some(&next)).await.expect("next page");
        tracks.items.extend(more.items);
        tracks.next = more.next;
        pages += 1;
    }
    println!("TIDAL public album sample: {} tracks in {pages} pages", tracks.items.len());
    assert!(tracks.items.len() >= 20, "album too short");
    shell.stock.open = Some(crate::library::Open {
        turn: 1,
        what: crate::library::What::Shelf(
            serde_json::from_value(serde_json::to_value(album).expect("album")).expect("shelf"),
        ),
        hits: hits(&tracks.items),
        next: tracks.next,
        busy: false,
        notice: None,
        said: None,
    });
    let end = tracks.items.len() as u64 - 7;
    for first in [0, end / 2, end, 0] {
        draw(&mut shell, first, "album");
    }
}

fn search_shell(provider: orca_protocol::ProviderKind) -> Shell {
    let mut shell = library_shell(provider);
    shell.intro_owed = crate::store::Owed::None;
    shell.face = Face::Player;
    let mut view = fixture("playing");
    view.queue.current = None;
    view.queue.upcoming.clear();
    view.can_ask = false;
    shell.view = Some(view);
    shell.stock.lib.read = true;
    shell
}

fn search_frames(
    save_fixture: bool,
) -> impl FnMut(&mut Shell, u64, &str) -> [Option<orca_ui::sk::Rect>; 4] {
    use orca_interface::screens::pod::add::keys;
    use orca_ui::{
        anim::{Tweens, key, sub},
        gpu::Card,
        sk,
        text::Fonts,
        tree::Tree,
        window::{App, Frame},
    };
    let mut card = Card::new().expect("GPU");
    println!("{}", card.name);
    let fonts = Fonts::new().expect("fonts");
    let mut tweens = Tweens::default();
    tweens.reduced = true;
    let region = key("add-results");
    move |shell: &mut Shell, first: u64, name: &str| {
        let offset = first as f32 * 56.0;
        tweens.frame(Instant::now());
        let mut commands = vec![];
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        frame.hold_scroll(region, offset);
        frame.hovered = Some(sub(keys::ROW, first + 2));
        let mut tree = Tree::new(shell.view(&mut frame)).expect("tree");
        tree.layout(&fonts, 1100.0, 740.0).expect("layout");
        tree.scroll_to(|id, max| if id == region { offset.min(max) } else { 0.0 });
        let pixels = card
            .picture(1100, 740, 4, |canvas| tree.paint(canvas).expect("paint"))
            .expect("pixels");
        if save_fixture && let Some(dir) = std::env::var_os("ORCA_DEV_SEARCH_FRAMES") {
            let image = crate::pictures::image(1100, 740, &pixels).expect("image");
            let png = image.encode(None, sk::EncodedImageFormat::PNG, None).expect("png");
            std::fs::write(
                std::path::PathBuf::from(dir).join(format!("{name}.png")),
                png.as_bytes(),
            )
            .expect("write");
        }
        let list = tree.regions().into_iter().find(|r| r.key == region).expect("list").rect;
        let controls = tree.controls();
        let rows: Vec<_> = controls
            .iter()
            .filter(|c| c.name == "hit" && c.rect.top < list.bottom && c.rect.bottom > list.top)
            .collect();
        // An album has a heading and can clamp the final scroll at its bottom.
        let top = orca_interface::screens::pod::found::seen::last().tracks.expect("track list");
        let start = ((list.top - top).max(0.0) / 56.0).floor() as usize;
        let end = ((list.bottom - top) / 56.0).ceil() as usize;
        println!("{name}: first {start}, {} visible rows", rows.len());
        assert!(start.abs_diff(first as usize) <= 2);
        assert_eq!(rows.len(), shell.shown_hits().len().min(end) - start);
        for (i, row) in rows.iter().enumerate() {
            let index = (start + i) as u64;
            assert_eq!(row.key, sub(keys::ROW, index));
            assert!(
                row.access.as_ref().expect("title").1
                    == shell.shown_hits()[index as usize].track.title,
                "track order changed"
            );
        }
        [keys::PLUS, keys::NEXT, keys::ADD, keys::HEART]
            .map(|base| controls.iter().find(|c| c.key == sub(base, first + 2)).map(|c| c.rect))
    }
}

#[tokio::test]
#[ignore = "requires a D3D12 adapter"]
async fn search_frames_keep_the_visible_rows_and_icons() {
    use orca_ui::sk;
    let mut shell = search_shell(orca_protocol::ProviderKind::Spotify);
    shell.stock.lib.playlists = page(&["Test playlist"], None).items;
    shell.finds.hits =
        Some((0..10_000).map(|i| made_hit(&i.to_string(), &format!("Song {i}"))).collect());
    shell.stock.liked.insert("5002".into(), true);
    let mut draw = search_frames(true);
    draw(&mut shell, 0, "top");
    let before = draw(&mut shell, 5000, "middle");
    assert!(before.iter().all(Option::is_some));
    let start = Instant::now();
    for text in ["s", "so", "son", "song"] {
        shell.add_search = orca_interface::field::Field::new(text);
        shell.finds.watch(text, start);
    }
    let query = shell.finds.due(start + crate::finds::REST).expect("search due");
    let mut art = sk::surfaces::raster_n32_premul((32, 32)).expect("surface");
    art.canvas().clear(sk::Color::from_rgb(32, 148, 217));
    let png = art.image_snapshot().encode(None, sk::EncodedImageFormat::PNG, None).expect("png");
    shell.finds.hits.as_mut().expect("hits")[5002].artwork = Some("fixture:blue".into());
    shell.handle(Msg::Cover { key: "fixture:blue".into(), bytes: Some(png.as_bytes().to_vec()) });
    assert_eq!(before, draw(&mut shell, 5000, "art"));
    shell.finds.begin(&query);
    assert_eq!(before, draw(&mut shell, 5000, "searching"));
    draw(&mut shell, 9990, "near-end");
    draw(&mut shell, 0, "back");
}
