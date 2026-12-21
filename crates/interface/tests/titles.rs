// <wtl> project: orca | file: crates/interface/tests/titles.rs | author: watchthelight </wtl>
//! Every `title=` of the Svelte sources, counted file by file, against what the native
//! interface does with it. A tooltip site that is added to the page makes this test fail until
//! it is looked at and a row here says where the native interface has it.
//!
//! Each row: the file, how many lines carry `title=`, how many of those are the `title` prop of
//! a component (`Question`, `Like`: a card's heading, not a tooltip), how many are a tooltip the native interface
//! does not have yet, and where the tooltips are.

use std::path::Path;

struct Site {
    file: &'static str,
    titles: usize,
    props: usize,
    missing: usize,
    native: &'static str,
}

const SITES: &[Site] = &[
    Site {
        file: "App.svelte",
        titles: 5,
        props: 4,
        missing: 0,
        native: "apps/native scenes.rs: the update icon_button",
    },
    Site {
        file: "chrome/Sundial.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "sundial.rs button",
    },
    Site {
        file: "pod/AddTracks.svelte",
        titles: 3,
        props: 0,
        missing: 0,
        native: "pod/add.rs (note hint), pod/found.rs bar (Add all), pod/panel.rs head",
    },
    Site {
        file: "pod/Chat.svelte",
        titles: 2,
        props: 0,
        missing: 0,
        native: "pod/panel.rs head, pod/chat.rs send",
    },
    Site {
        file: "pod/Compact.svelte",
        titles: 14,
        props: 0,
        missing: 0,
        native: "screens/compact.rs (the player, the asking, the offer and the end of a Pod)",
    },
    Site {
        file: "pod/Controls.svelte",
        titles: 9,
        props: 0,
        missing: 0,
        native: "pod/controls.rs",
    },
    Site {
        file: "pod/Faces.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "apps/native scenes.rs: the bar's Invite",
    },
    Site {
        file: "pod/Like.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "pod/stage.rs heart_nodes (the heart's tooltip)",
    },
    Site { file: "pod/People.svelte", titles: 11, props: 0, missing: 0, native: "pod/people.rs" },
    Site { file: "pod/Queue.svelte", titles: 11, props: 0, missing: 0, native: "pod/queue.rs" },
    Site { file: "pod/Reactions.svelte", titles: 2, props: 0, missing: 0, native: "pod/stage.rs" },
    Site { file: "pod/Recap.svelte", titles: 1, props: 0, missing: 0, native: "pod/recap.rs" },
    Site {
        file: "pod/Stage.svelte",
        titles: 3,
        props: 1,
        missing: 0,
        native: "pod/stage.rs (title, artists); the third is the title prop of Like",
    },
    Site {
        file: "pod/SyncPanel.svelte",
        titles: 12,
        props: 0,
        missing: 0,
        native: "pod/sync.rs, pod/panel.rs head",
    },
    Site {
        file: "pod/TrackRow.svelte",
        titles: 5,
        props: 0,
        missing: 0,
        native: "pod/add.rs hit, pod/found.rs heart, plus and marks",
    },
    Site {
        file: "pod/WebControl.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "pod/panel.rs head",
    },
    Site {
        file: "screens/Friends.svelte",
        titles: 2,
        props: 1,
        missing: 0,
        native: "widgets.rs head",
    },
    Site {
        file: "screens/Intro.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "screens/intro.rs artist link",
    },
    Site {
        file: "screens/Invite.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "screens/invite.rs ask first",
    },
    Site {
        file: "screens/Join.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "widgets.rs head",
    },
    Site {
        file: "screens/Name.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "widgets.rs head",
    },
    Site {
        file: "screens/Settings.svelte",
        titles: 3,
        props: 2,
        missing: 0,
        native: "screens/settings_panes.rs sign-in",
    },
    Site {
        file: "screens/SettingsFriends.svelte",
        titles: 1,
        props: 1,
        missing: 0,
        native: "none: a Question",
    },
    Site {
        file: "ui/FriendPage.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "screens/settings_panes/beyond.rs",
    },
    Site {
        file: "ui/Installation.svelte",
        titles: 1,
        props: 1,
        missing: 0,
        native: "apps/native installation.rs: the question heading",
    },
    Site {
        file: "ui/PictureChoice.svelte",
        titles: 2,
        props: 0,
        missing: 0,
        native: "screens/settings/picture.rs",
    },
    Site {
        file: "ui/PlayerSelect.svelte",
        titles: 2,
        props: 0,
        missing: 0,
        native: "screens/home.rs",
    },
    Site {
        file: "ui/Slider.svelte",
        titles: 1,
        props: 0,
        missing: 0,
        native: "pod/controls.rs (position and volume)",
    },
];

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src")
}

fn files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            // The laboratory is the developer's own page: it has no counterpart to match.
            if path.file_name().is_some_and(|name| name == "lab") {
                continue;
            }
            files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "svelte") {
            out.push(path);
        }
    }
}

#[test]
fn every_title_of_the_page_is_listed_with_where_the_native_interface_has_it() {
    let mut found = Vec::new();
    files(&root(), &mut found);
    let mut counted = Vec::new();
    for path in found {
        let text = std::fs::read_to_string(&path).expect("read").replace("\r\n", "\n");
        let n = text.lines().filter(|line| line.contains("title=")).count();
        if n > 0 {
            let name = path
                .strip_prefix(root())
                .expect("under the root")
                .to_string_lossy()
                .replace('\\', "/");
            counted.push((name, n));
        }
    }
    counted.sort();
    let listed: Vec<(String, usize)> =
        SITES.iter().map(|site| (site.file.to_owned(), site.titles)).collect();
    assert_eq!(counted, listed, "a title= site came or went: look at it and change a row");
}

#[test]
fn what_is_not_a_tooltip_or_not_built_is_counted_and_the_rest_is_covered() {
    let props: usize = SITES.iter().map(|site| site.props).sum();
    let missing: usize = SITES.iter().map(|site| site.missing).sum();
    let total: usize = SITES.iter().map(|site| site.titles).sum();
    // The rows that name where the tooltip is cover the others.
    assert!(SITES.iter().all(|site| !site.native.is_empty()));
    assert_eq!(total - props - missing, 89, "tooltip sites with a native counterpart");
    // Every tooltip site of the page has its native counterpart.
    assert_eq!(missing, 0);
}
