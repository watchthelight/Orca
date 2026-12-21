// <wtl> project: orca | file: crates/interface/tests/discord_sync.rs | author: watchthelight </wtl>
//! Buttons, turn guidance and call timing stay separate even on short windows.

use orca_interface::{lab, screens::pod::voice};
use orca_ui::{anim::Tweens, text::Fonts, tree::Tree, window::Frame};

#[test]
fn discord_sync_guides_the_turn_with_two_distinct_buttons() {
    let fonts = Fonts::new().expect("fonts");
    for size in [(860.0, 560.0), (1100.0, 740.0), (940.0, 1020.0)] {
        let mut tweens = Tweens::default();
        let mut commands = Vec::new();
        let mut frame = Frame::still(&fonts, &mut tweens, size, 1.0, &mut commands);
        let root = lab::build(&mut frame, &fonts, "discord-sync", 30.0).expect("lab");
        let mut tree = Tree::new(root).expect("tree");
        tree.layout(&fonts, size.0, size.1).expect("layout");
        let rect = |name: &str| tree.find(name).expect(name);
        let buttons = tree.controls();
        let turn = buttons.iter().find(|c| c.key == voice::OPEN).expect("turn control");
        assert_eq!(turn.speech.expanded, Some(true));
        assert!(turn.access.as_ref().expect("turn label").1.contains("sings"));
        assert!(rect("voice-turn").bottom < rect("sing").top);
        assert!(tree.find("voice-hint").is_none());
        assert!(tree.find("duet").is_none());
        assert!((rect("sing").width() - rect("listen").width()).abs() <= 1.0);
        assert!(rect("listen").bottom < rect("voice-waiting").top);
        assert!(rect("voice-confirmation").top >= rect("listen").bottom);
        assert_eq!(
            buttons.iter().find(|c| c.key == voice::CUE).expect("cue").speech.toggled,
            Some(false)
        );
        assert!(rect("voice-legend").bottom < rect("voice-graph").top);
        assert!(rect("voice-graph").width() > 200.0);
        assert!(rect("voice-graph").height() > 100.0);
        assert!(rect("voice-waiting").bottom < rect("voice-timing").top);
        assert!(rect("discord-sync").right < rect("previous").left);
        let mut x = 0.0;
        for key in [voice::SING, voice::LISTEN] {
            let button = buttons.iter().find(|c| c.key == key).expect("button");
            assert!(!button.disabled && button.rect.left > x);
            assert_eq!(button.speech.toggled, Some(key == voice::SING));
            assert_eq!(tree.hit(button.rect.center()).key, Some(key));
            x = button.rect.right;
        }
    }
}
