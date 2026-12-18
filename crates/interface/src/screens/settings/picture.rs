// <wtl> project: orca | file: crates/interface/src/screens/settings/picture.rs | author: watchthelight </wtl>
//! Profile's picture (ui/PictureChoice.svelte): which picture stands for the listener, the
//! profile picture of a music account they are signed in to, their Discord picture, or their
//! color. One stack of buttons of one width, a quiet line of ways back under it, and small
//! words under that.

use orca_ui::anim::{Key, key, sub};
use orca_ui::sk;
use orca_ui::tree::taffy::prelude::*;
use orca_ui::tree::{Align, Node};

use super::{Profile, grid, group, heading};
use crate::controls::Ui;
use crate::theme::{space, text};
use crate::widgets::{Button, Kind, avatar_with, button};

pub mod keys {
    use super::{Key, key};
    /// The services' buttons: `sub(USE, index)` takes the picture, or signs in.
    pub const USE: Key = key("settings.picture.use");
    pub const DISCORD: Key = key("settings.picture.discord");
    pub const COLOR: Key = key("settings.picture.color");
    pub const DISCORD_OUT: Key = key("settings.picture.discord-out");
}

/// The words of strings/picture.ts.
pub mod words {
    pub const FETCHING: &str = "Getting the picture";
    pub const DISCORD_USE: &str = "Use my Discord picture";
    pub const DISCORD_REFRESH: &str = "Refresh";
    pub const DISCORD_SIGN_OUT: &str = "Sign out of Discord";
    pub const DISCORD_WHAT: &str = "Connecting opens Discord in your browser. Orca asks only to see who you are: your user id, name and picture. It keeps the picture and nothing else.";
    pub const DISCORD_WAITING: &str = "Waiting for your browser\u{2026}";
    pub const DISCORD_AGAIN: &str =
        "Refresh takes your Discord picture again, after you change it in Discord.";
    pub const DISCORD_KEPT: &str = "Your last Discord picture stays until you choose another.";
    pub const DISCORD_REFRESHED: &str = "Picture refreshed.";
    pub const PICTURE_NOW: &str = "A new picture shows in this Pod at once.";

    pub fn sign_in(service: &str) -> String {
        format!("Sign in to {service}")
    }

    /// `failed(service, why)`.
    pub fn failed(service: &str, why: &str) -> String {
        match why {
            "no_picture" => format!("Your {service} account has no profile picture."),
            "sign_in_again" => {
                format!("Sign in to {service} again in Settings to use your profile picture.")
            }
            "not_signed_in" => format!("Sign in to {service} first."),
            "player_closed" => format!("Open {service} from Orca first."),
            "cancelled" => format!("The {service} sign-in was cancelled."),
            "busy" => "Another sign-in is waiting for your browser. Finish or cancel it first."
                .to_string(),
            other if other.starts_with("network") => {
                format!("Couldn't reach {service}. Try again later.")
            }
            other => format!("Couldn't get your {service} picture: {other}."),
        }
    }
}

/// A service a picture can be taken from.
#[derive(Clone, Debug)]
pub struct Service {
    pub name: String,
    /// This build can sign in to it (or reach it).
    pub available: bool,
    pub signed_in: bool,
}

/// What Discord's choice knows (`DiscordAccount`).
#[derive(Clone, Copy, Debug)]
pub struct DiscordChoice {
    pub available: bool,
    pub signed_in: bool,
}

/// What a press is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    /// The picture of the service at this index is being taken.
    Service(usize),
    /// The color is being put back.
    Color,
}

/// What Discord's buttons are waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscordBusy {
    Connect,
    Refresh,
    SignOut,
}

/// What the picture choices show (`PictureChoice`'s state).
#[derive(Clone, Debug, Default)]
pub struct PictureView {
    /// The first reading is in; until then the choices take their place and are not seen.
    pub ready: bool,
    /// The kept picture, to draw in the disc.
    pub image: Option<sk::Image>,
    /// Where it came from: a service's name or `Discord`; `None` with an image is "Using your
    /// picture."
    pub from: Option<String>,
    /// The services whose picture can be taken, in order: Spotify and TIDAL.
    pub services: Vec<Service>,
    pub discord: Option<DiscordChoice>,
    pub busy: Option<Busy>,
    pub discord_busy: Option<DiscordBusy>,
    /// What the last Discord press came to, and whether it is a problem.
    pub discord_notice: Option<(String, bool)>,
    pub notice: Option<String>,
}

/// The kept picture in a disc: cut to the circle, covering it (`object-fit: cover`).
fn picture_disc(image: sk::Image, size: f32) -> Node {
    Node::drawing(
        size,
        size,
        Box::new(move |canvas, rect| {
            let rect = sk::Rect::new(
                rect.left.round(),
                rect.top.round(),
                rect.right.round(),
                rect.bottom.round(),
            );
            canvas.save();
            canvas.clip_rrect(sk::RRect::new_oval(rect), None, true);
            let sampling =
                sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::Nearest);
            let mut paint = sk::Paint::default();
            paint.set_anti_alias(true);
            canvas.draw_image_rect_with_sampling_options(&image, None, rect, sampling, &paint);
            canvas.restore();
        }),
    )
    .name("avatar")
}

fn small(ui: &Ui, said: &str, problem: bool, side: Align) -> Node {
    let colour = if problem { ui.theme.fg } else { ui.theme.fg_soft };
    Node::paragraph(said, text::META, colour, side)
}

/// The section, as PictureChoice draws it in Settings.
pub fn picture_group(ui: &mut Ui, profile: &Profile, view: &PictureView) -> Node {
    let theme = ui.theme;
    let body = picture_choices(ui, profile, view, false);
    let mut rows = vec![
        heading(ui, super::words::PICTURE_TITLE, "picture"),
        Node::paragraph(super::words::PICTURE_LINE, text::BODY, theme.fg_soft, Align::Start),
    ];
    if profile.in_pod {
        rows.push(Node::paragraph(words::PICTURE_NOW, text::META, theme.fg_soft, Align::Start));
    }
    rows.push(body);
    group(rows)
}

/// The choices themselves (`PictureChoice`), alone: the kept picture and what it is, the stack
/// of buttons and the quiet ways back, the small words. `centered` puts all of it on the middle
/// line, as the intro's page does (`picture--centered`).
pub fn picture_choices(ui: &mut Ui, profile: &Profile, view: &PictureView, centered: bool) -> Node {
    let theme = ui.theme;
    let side = if centered { Align::Center } else { Align::Start };
    let small = |ui: &Ui, said: &str, problem: bool| small(ui, said, problem, side);
    let now = match (&view.image, &view.from) {
        (None, _) => super::words::USING_COLOR.to_string(),
        (Some(_), None) => super::words::USING_PICTURE.to_string(),
        (Some(_), Some(name)) => super::words::using_from(name),
    };
    let disc = match &view.image {
        Some(image) => picture_disc(image.clone(), 56.0),
        None => avatar_with(ui, Some(&profile.saved), profile.hue, 56.0, false, false),
    };
    let current = Node::new(Style {
        display: Display::Flex,
        align_items: AlignItems::CENTER,
        gap: Size { width: length(space::S3), height: zero() },
        ..Style::default()
    })
    .name("picture-now")
    .children([
        disc,
        Node::text(ui.fonts.shape(&now, &text::BODY), text::BODY.line, theme.fg_soft),
    ]);
    let signed: Vec<(usize, &Service)> =
        view.services.iter().enumerate().filter(|(_, each)| each.signed_in).collect();
    let signable: Vec<(usize, &Service)> =
        view.services.iter().enumerate().filter(|(_, each)| !each.signed_in).collect();
    let missing: Vec<&str> = signable
        .iter()
        .filter(|(_, each)| !each.available)
        .map(|(_, each)| each.name.as_str())
        .collect();
    let from_discord = view.from.as_deref() == Some("Discord") && view.image.is_some();
    let mut parts = vec![current];
    if signed.is_empty() {
        parts.push(small(ui, super::words::SIGN_IN_FIRST, false));
    }
    let mut stack = Vec::new();
    if signed.is_empty() {
        for (at, each) in &signable {
            let why =
                if each.available { String::new() } else { super::words::not_in_build(&each.name) };
            stack.push(
                button(
                    ui,
                    Button::new(
                        sub(keys::USE, *at as u64),
                        "sign-in",
                        Kind::Line,
                        &words::sign_in(&each.name),
                    )
                    .disabled(!each.available),
                )
                .title(why),
            );
        }
    } else {
        for (at, each) in &signed {
            let label = if view.busy == Some(Busy::Service(*at)) {
                words::FETCHING.to_string()
            } else {
                super::words::use_from(&each.name)
            };
            stack.push(button(
                ui,
                Button::new(sub(keys::USE, *at as u64), "use-service", Kind::Line, &label)
                    .disabled(view.busy.is_some()),
            ));
        }
    }
    if let Some(discord) = view.discord {
        let (label, disabled) = if from_discord {
            (
                if view.discord_busy == Some(DiscordBusy::Refresh) {
                    words::FETCHING
                } else {
                    words::DISCORD_REFRESH
                },
                view.discord_busy.is_some(),
            )
        } else {
            let label = if view.discord_busy == Some(DiscordBusy::Connect) {
                if discord.signed_in { words::FETCHING } else { words::DISCORD_WAITING }
            } else {
                words::DISCORD_USE
            };
            (label, !discord.available || view.discord_busy.is_some() || view.busy.is_some())
        };
        let why = if discord.available || from_discord {
            String::new()
        } else {
            super::words::not_in_build("Discord")
        };
        stack.push(
            button(
                ui,
                Button::new(keys::DISCORD, "use-discord", Kind::Line, label).disabled(disabled),
            )
            .title(why),
        );
    }
    if !stack.is_empty() {
        parts.push(
            Node::new(Style {
                display: Display::Grid,
                justify_self: Some(if centered { AlignItems::CENTER } else { AlignItems::START }),
                gap: Size { width: zero(), height: length(space::S2) },
                ..Style::default()
            })
            .name("picture-choices")
            .children(stack),
        );
    }
    // The quiet ways back, on a line of their own.
    let mut quiet = Vec::new();
    if view.image.is_some() {
        quiet.push(button(
            ui,
            Button::new(keys::COLOR, "use-color", Kind::Quiet, super::words::USE_COLOR)
                .disabled(view.busy.is_some()),
        ));
    }
    if view.discord.is_some_and(|d| d.signed_in) {
        quiet.push(button(
            ui,
            Button::new(keys::DISCORD_OUT, "discord-out", Kind::Quiet, words::DISCORD_SIGN_OUT)
                .disabled(view.discord_busy.is_some()),
        ));
    }
    if !quiet.is_empty() {
        parts.push(
            Node::new(Style {
                display: Display::Flex,
                flex_wrap: FlexWrap::Wrap,
                justify_content: if centered {
                    JustifyContent::CENTER
                } else {
                    JustifyContent::START
                },
                gap: Size { width: length(space::S2), height: length(space::S2) },
                margin: Rect { top: length(-space::S1), ..Rect::zero() },
                ..Style::default()
            })
            .name("picture-quiet")
            .children(quiet),
        );
    }
    if signed.is_empty() && !missing.is_empty() {
        parts.push(small(ui, &super::words::not_in_build(&missing.join(" and ")), false));
    }
    if let Some(discord) = view.discord {
        if let Some((said, problem)) = &view.discord_notice {
            parts.push(small(ui, said, *problem));
        }
        if !discord.available {
            parts.push(small(ui, &super::words::not_in_build("Discord"), false));
        } else if from_discord {
            parts.push(small(ui, words::DISCORD_AGAIN, false));
        } else if !discord.signed_in {
            parts.push(small(ui, words::DISCORD_WHAT, false));
        }
    }
    if let Some(said) = &view.notice {
        parts.push(small(ui, said, false));
    }
    let mut body = grid(space::S3, parts).name("picture");
    if centered {
        body.style.justify_items = AlignItems::CENTER;
    }
    if !view.ready {
        body.item.look.opacity = 0.0;
        body.item.inert = true;
    }
    body
}
