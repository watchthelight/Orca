// <wtl> project: orca | file: crates/interface/src/screens/settings/liminal.rs | author: watchthelight </wtl>
//! Profile's Liminal section (decision 0027): the listener gives the address of their public
//! Liminal profile, and who is fronting there can stand for them in a Pod, with the member's
//! name and picture. Sign-in is a later phase and its button says so.
//!
//! A failed reading is never drawn: when Liminal changes what it answers, the section shows the
//! last good picture of the system, or says it is reading, and the fault goes to the log
//! (crates/app/src/liminal.rs). The one thing said is that an address names no public profile,
//! because the listener typed it.

use orca_ui::anim::{Key, key};
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Node};

use super::{group, heading};
use crate::controls::Ui;
use crate::field::Field;
use crate::screens::settings_panes::switch;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, button};

pub mod keys {
    use super::{Key, key};
    /// The field for the profile's address.
    pub const URL: Key = key("settings.liminal.url");
    pub const CONNECT: Key = key("settings.liminal.connect");
    pub const DISCONNECT: Key = key("settings.liminal.disconnect");
    /// "Use who is fronting as my name and picture".
    pub const FOLLOW: Key = key("settings.liminal.follow");
    /// Sign in: opens Liminal's own window, or brings it back when it was closed.
    pub const CHROME: Key = key("settings.liminal.chrome");
    pub const SIGN_IN: Key = key("settings.liminal.sign-in");
    /// Sign out: Orca stops reading the window.
    pub const SIGN_OUT: Key = key("settings.liminal.sign-out");
}

/// The words of the section.
pub mod words {
    pub const TITLE: &str = "Liminal";
    pub const LINE: &str = "Orca can follow who is fronting in your Liminal system. It reads your public profile page, the same page anyone with the link sees. It never asks for your Liminal password.";
    pub const FIELD: &str = "Your public Liminal profile";
    pub const PLACEHOLDER: &str = "liminaldid.com/public/yourname";
    pub const CONNECT: &str = "Connect";
    pub const DISCONNECT: &str = "Disconnect";
    pub const NOT_AN_ADDRESS: &str = "That is not the address of a Liminal profile. It looks like liminaldid.com/public/yourname.";
    pub const READING: &str = "Reading your profile.";
    pub const NOT_PUBLIC: &str = "Liminal has no public profile at that address. Check the address, and that the profile is set to public in Liminal.";
    pub const NOT_SHARED: &str = "This system does not share who is fronting.";
    pub const NOBODY: &str = "Nobody is shown as fronting.";
    pub const FOLLOW: &str = "Use who is fronting as my name and picture";
    pub const FOLLOW_LINE: &str = "When several members front together, Orca uses the first member's name and combines their pictures. Turn this off to use your own name and picture.";
    pub const FOLLOW_NEEDS: &str = "Connect a public profile or sign in first.";
    pub const SIGN_IN: &str = "Sign in to Liminal";
    pub const OPEN_WINDOW: &str = "Open the Liminal window";
    pub const SIGN_OUT: &str = "Sign out";
    pub const SIGN_WHAT: &str = "Signing in opens a Liminal window of Orca's own. You sign in there, once, as in any browser, and stay signed in. Orca never sees your password and reads nothing from the window but your members and who is fronting. With it, members you do not share publicly are seen too.";
    pub const SIGN_CLOSED: &str =
        "The Liminal window is closed. Open it to use your signed-in system.";
    pub const SIGN_WAITING: &str = "Sign in in the Liminal window. Orca is waiting for it.";
    pub const SIGN_OUT_WHAT: &str = "Sign out stops Orca reading the window. It does not sign you out of the window: do that in the window itself.";

    pub fn signed_in(members: usize) -> String {
        match members {
            1 => "Signed in through the Liminal window. 1 member.".to_owned(),
            n => format!("Signed in through the Liminal window. {n} members."),
        }
    }
    pub const SHOWN: &str = "People in your Pod and your friends can see the name and picture you use. Orca asks Liminal for your public page about every five minutes.";

    pub fn connected(system: &str, members: usize) -> String {
        let system = if system.is_empty() { "your system" } else { system };
        match members {
            1 => format!("Connected to {system}. 1 public member."),
            n => format!("Connected to {system}. {n} public members."),
        }
    }

    pub fn fronting(names: &[String]) -> String {
        match names {
            [] => NOBODY.to_owned(),
            [one] => format!("{one} is fronting."),
            _ => format!("{} are fronting.", crate::screens::pod::words::together(names)),
        }
    }
}

/// How the reading of the profile stands, as far as the listener is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
    /// No profile is connected.
    #[default]
    Off,
    /// Connected, and nothing has been read yet (or the last tries have not worked, which is
    /// not said).
    Reading,
    /// A picture of the system is held.
    Held,
    /// Last public reading, while waiting for fresh data.
    Cached,
    /// The address names no public profile.
    NotPublic,
}

/// What the section shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiminalView {
    /// The user name connected, if any.
    pub connected: Option<String>,
    pub link: Link,
    pub system: String,
    pub members: usize,
    /// The system shares who is fronting.
    pub shares_front: bool,
    /// Everyone fronting, in Liminal's order.
    pub fronting: Vec<String>,
    /// The fronting member stands for the listener in a Pod.
    pub follow: bool,
    /// What is typed is an address Orca can read.
    pub typed_ok: bool,
    /// What is typed is not empty.
    pub typed_any: bool,
    /// How Liminal's own window stands.
    pub sign: SignView,
    pub chrome_available: bool,
    pub chrome: bool,
}

/// How Liminal's own window stands, as far as the listener is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SignView {
    /// Not asked for.
    #[default]
    Off,
    /// Asked for, and the window is not open.
    Closed,
    /// Open, and not signed in yet.
    Waiting,
    /// Signed in.
    On,
}

fn said(ui: &Ui, text_of: &str) -> Node {
    Node::paragraph(text_of, text::META, ui.theme.fg_soft, Align::Start)
}

/// The status lines under the field.
fn status(ui: &Ui, view: &LiminalView) -> Vec<Node> {
    let mut lines = Vec::new();
    if view.typed_any && !view.typed_ok && view.connected.is_none() {
        lines.push(said(ui, words::NOT_AN_ADDRESS));
    }
    match view.link {
        Link::Off => {}
        Link::Reading => lines.push(said(ui, words::READING)),
        Link::NotPublic => lines.push(said(ui, words::NOT_PUBLIC)),
        Link::Cached => {
            lines.push(said(ui, "The last profile is saved. Waiting for a fresh reading."))
        }
        Link::Held => {
            let signed_in = view.sign == SignView::On;
            let connection = if signed_in {
                if view.chrome {
                    "Signed in through Google Chrome.".to_owned()
                } else {
                    words::signed_in(view.members)
                }
            } else {
                words::connected(&view.system, view.members)
            };
            lines.push(said(ui, &connection));
            if signed_in || view.shares_front {
                lines.push(said(ui, &words::fronting(&view.fronting)));
            } else {
                lines.push(said(ui, words::NOT_SHARED));
            }
        }
    }
    lines
}

fn sign_button(ui: &mut Ui, key: Key, name: &'static str, label: &str) -> Node {
    let mut node = button(ui, Button::new(key, name, Kind::Line, label));
    node.style.justify_self = Some(AlignItems::START);
    node
}

/// The section.
pub fn liminal_group(ui: &mut Ui, view: &LiminalView, typed: &mut Field) -> Node {
    let theme = ui.theme;
    let mut input = typed.node(ui, keys::URL, "liminal-field", words::FIELD, words::PLACEHOLDER);
    input.style.size.width = auto();
    input.style.flex_grow = 0.0;
    input.style.flex_shrink = 1.0;
    input.style.flex_basis = length(320.0);
    input.style.min_size.width = zero();
    let connected = view.connected.is_some();
    let act = if connected {
        button(ui, Button::new(keys::DISCONNECT, "disconnect", Kind::Line, words::DISCONNECT))
    } else {
        button(
            ui,
            Button::new(keys::CONNECT, "connect", Kind::Line, words::CONNECT)
                .disabled(!view.typed_ok),
        )
    };
    let row = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S2), height: zero() },
        ..Style::default()
    })
    .name("settings-liminal-row")
    .children([input, act]);
    let mut rows = vec![
        heading(ui, words::TITLE, "liminal"),
        Node::paragraph(words::LINE, text::BODY, theme.fg_soft, Align::Start),
        row,
    ];
    rows.extend(status(ui, view));
    let can_follow = view.link == Link::Held && !view.fronting.is_empty();
    rows.push(switch(
        ui,
        keys::FOLLOW,
        words::FOLLOW,
        view.follow,
        !can_follow && !view.follow,
        false,
    ));
    rows.push(said(ui, words::FOLLOW_LINE));
    if view.sign == SignView::On {
        rows.push(said(ui, "Following uses this signed-in system, including private members. Turn it on again after changing systems or reopening the window."));
    } else if !connected {
        rows.push(said(ui, words::FOLLOW_NEEDS));
    }
    rows.push(said(ui, words::SHOWN));
    if view.chrome && view.sign != SignView::Closed {
        if view.sign == SignView::Waiting {
            rows.push(said(
                ui,
                "Waiting for Chrome and your Liminal sign-in. You can cancel here.",
            ));
        }
        rows.push(sign_button(ui, keys::SIGN_OUT, "liminal-sign-out", "Stop using Chrome"));
        rows.push(said(ui, "This disconnects Orca. You stay signed in to Liminal in Chrome."));
        return group(rows);
    }
    if view.chrome {
        rows.push(said(ui, "Chrome is disconnected. Check your Liminal sign-in and Chrome permission, or use a separate window."));
    }
    if view.chrome_available && matches!(view.sign, SignView::Off | SignView::Closed) {
        rows.push(sign_button(ui, keys::CHROME, "liminal-chrome", "Use Google Chrome"));
        rows.push(said(ui, "To use your existing sign-in, enable remote debugging at chrome://inspect/#remote-debugging and approve Orca in Chrome. Chrome grants browser access. Orca uses a new Liminal tab to read your members and who is fronting, including private members."));
    }
    // Sign-in in the separate window.
    match if view.chrome { SignView::Off } else { view.sign } {
        SignView::Off => {
            rows.push(sign_button(ui, keys::SIGN_IN, "liminal-sign-in", words::SIGN_IN));
            rows.push(said(ui, words::SIGN_WHAT));
        }
        SignView::Closed => {
            rows.push(said(ui, words::SIGN_CLOSED));
            rows.push(sign_button(ui, keys::SIGN_IN, "liminal-open", words::OPEN_WINDOW));
            rows.push(sign_button(ui, keys::SIGN_OUT, "liminal-sign-out", words::SIGN_OUT));
            rows.push(said(ui, words::SIGN_OUT_WHAT));
        }
        SignView::Waiting => {
            rows.push(said(ui, words::SIGN_WAITING));
            rows.push(sign_button(ui, keys::SIGN_OUT, "liminal-sign-out", words::SIGN_OUT));
            rows.push(said(ui, words::SIGN_OUT_WHAT));
        }
        SignView::On => {
            rows.push(sign_button(ui, keys::SIGN_OUT, "liminal-sign-out", words::SIGN_OUT));
            rows.push(said(ui, words::SIGN_OUT_WHAT));
        }
    }
    group(rows)
}

#[test]
fn profile_names_everyone_fronting_in_order() {
    assert_eq!(words::fronting(&[]), words::NOBODY);
    assert_eq!(words::fronting(&["A".into()]), "A is fronting.");
    assert_eq!(words::fronting(&["B".into(), "A".into()]), "B and A are fronting.");
    assert_eq!(words::fronting(&["B".into(), "A".into(), "C".into()]), "B, A and C are fronting.");
}
