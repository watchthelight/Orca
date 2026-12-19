// <wtl> project: orca | file: apps/native/src/phone.rs | author: watchthelight </wtl>
//! The phone's panel and Web Control's look, in the shell: what pod/WebControl.svelte and
//! lib/remotetheme.ts do in 2.5.6.
//!
//! The panel asks the shell whether Web Control runs when it opens (`webcontrol_opened`), starts
//! it in one of two ways (`webcontrol_start`, `local` or `relay`) and stops it
//! (`webcontrol_stop`), and shows the address the shell gives as a code. All three are the shell
//! library's own calls, as they were: this program starts no server and reaches nothing of its
//! own. What the window wears (`web_control_theme`) is handed to the shell library while Web
//! Control runs, and only when it changed; the shell library keeps it in memory and gives it to
//! the phone with each state.

use orca_app::webcontrol::Mode;
use orca_interface::screens::pod::phone::{self, Face, keys};
use orca_interface::sky::Sky;
use orca_interface::theme::Theme;
use orca_interface::transition::{Crossing, ways};
use orca_ui::anim::{Key, key};
use orca_ui::sk;
use orca_ui::tree::Node;
use serde_json::{Value, json};

use crate::inbox::Msg;
use crate::shell::Shell;

/// The key the faces' crossing is kept under.
const BODY: Key = key("phone.body");

/// What the shell answered.
#[derive(Debug)]
pub enum Answer {
    /// Whether Web Control runs, and at what address.
    Opened(Option<String>),
    /// A start: the address, or why it did not start.
    Started(Result<String, String>),
    /// A stop was made.
    Stopped,
}

/// The panel's state and what was last told to the phone.
#[derive(Default)]
pub struct Phone {
    /// Whether it is known yet if Web Control runs. Until then the panel shows neither face.
    pub known: bool,
    /// The address, while Web Control runs.
    pub opened: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    faces: Crossing<Face>,
    /// The address under the code, which can be selected and copied.
    pub address: orca_interface::selectable::Selectable,
    /// The look as it was last handed over.
    told: Option<Value>,
}

impl std::fmt::Debug for Phone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Phone")
            .field("known", &self.known)
            .field("opened", &self.opened.is_some())
            .field("busy", &self.busy)
            .finish_non_exhaustive()
    }
}

impl Phone {
    /// The panel opens: a new one, as the page mounts a new component. The look last told is
    /// kept, since it is the shell library that holds it.
    pub fn reopen(&mut self) {
        *self = Self { told: self.told.take(), ..Self::default() };
    }

    pub fn answer(&mut self, answer: Answer) {
        match answer {
            Answer::Opened(url) => {
                self.opened = url;
                self.known = true;
            }
            Answer::Started(Ok(url)) => {
                self.opened = Some(url);
                self.busy = false;
                self.error = None;
                // A new run of Web Control has none of the look yet.
                self.told = None;
            }
            Answer::Started(Err(why)) => {
                self.error = Some(phone::failed(&why));
                self.busy = false;
            }
            Answer::Stopped => {
                self.opened = None;
            }
        }
    }

    /// The face the state calls for, once it is known.
    fn face(&self) -> Option<Face> {
        if !self.known {
            return None;
        }
        Some(match &self.opened {
            Some(url) => Face::Open { url: url.clone() },
            None => Face::Choose { busy: self.busy, error: self.error.clone() },
        })
    }
}

impl Shell {
    /// The phone's panel has just opened: asks whether Web Control runs.
    pub fn phone_opened(&mut self) {
        self.phone.reopen();
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let url = core.webcontrol_opened().await.map(|opened| opened.url);
                inbox.post(Msg::Phone(turn, Answer::Opened(url)));
            })
        });
    }

    /// An event that may be the address's: a press or a drag on it, Ctrl+C, Ctrl+A.
    pub fn phone_event(
        &mut self,
        event: &orca_ui::window::Event,
        frame: &mut orca_ui::window::Frame,
    ) -> bool {
        self.phone.address.event(keys::ADDRESS, event, frame)
    }

    /// A press in the phone's panel. Whether it was one of its own.
    pub fn phone_keys(&mut self, pressed: Key) -> bool {
        if pressed == keys::LOCAL || pressed == keys::ANY {
            if !self.phone.busy {
                let mode = if pressed == keys::LOCAL { Mode::Local } else { Mode::Relay };
                self.phone_start(mode);
            }
            return true;
        }
        if pressed == keys::STOP {
            let turn = self.turn;
            self.spawn(move |core, inbox| {
                Box::pin(async move {
                    core.webcontrol_stop().await;
                    inbox.post(Msg::Phone(turn, Answer::Stopped));
                })
            });
            return true;
        }
        false
    }

    fn phone_start(&mut self, mode: Mode) {
        self.phone.busy = true;
        self.phone.error = None;
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let started = core.webcontrol_start(mode).await.map(|opened| opened.url);
                inbox.post(Msg::Phone(turn, Answer::Started(started)));
            })
        });
    }

    /// The panel, with its faces as far across as they are.
    pub fn phone_panel(&mut self, ui: &mut orca_interface::controls::Ui, room: f32) -> Node {
        let faces = match self.phone.face() {
            Some(face) => self.phone.faces.show(
                ui.frame.tweens,
                BODY,
                face.id(),
                face,
                ways::BODY,
                ways::BODY,
            ),
            None => Vec::new(),
        };
        phone::phone(ui, &faces, room, &mut self.phone.address)
    }

    /// Hands the phone's page what the window wears, while Web Control runs and when it changed
    /// (lib/remotetheme.ts). `cover` is whether the artwork of the track is the light.
    pub fn tell_phone(&mut self, sky: &Sky, ground: [u8; 3], theme: &Theme, cover: bool) {
        if self.phone.opened.is_none() {
            return;
        }
        let live = self.store.sky_held().is_some()
            || (self.store.flag(crate::store::SKY_LIVE, false) && self.store.sky_place().is_some());
        let look = look(sky, ground, theme, cover, live);
        if self.phone.told.as_ref() != Some(&look) {
            self.core.web_control_theme(&look);
            self.phone.told = Some(look);
        }
    }
}

/// A colour as a CSS colour: `#rrggbb` when solid, else `rgba(r, g, b, a)`.
fn css(colour: sk::Color4f) -> String {
    let byte = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
    let (r, g, b) = (byte(colour.r), byte(colour.g), byte(colour.b));
    if colour.a >= 0.9995 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        let alpha = (f64::from(colour.a) * 1000.0).round() / 1000.0;
        format!("rgba({r}, {g}, {b}, {alpha})")
    }
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// What the phone's page reads of the window (lib/remotetheme.ts, `readTheme`): the mode, whether
/// the ink is pale, the six colours of the sky, the ground under a cover, and the foreground,
/// rule and solid colours. `live` is whether the sky follows the sun or a time held on the
/// dial; without either the sky is the static Sunrise, whose ground is `--art-ground`'s own.
pub fn look(sky: &Sky, ground: [u8; 3], theme: &Theme, cover: bool, live: bool) -> Value {
    let mode = if cover {
        "cover"
    } else if live {
        "sky"
    } else {
        "sunrise"
    };
    json!({
        "mode": mode,
        "dark": theme.ink == orca_interface::sky::Ink::Pale,
        "stops": sky.stops.map(hex),
        "ground": if live { hex(ground) } else { "#171b1e".to_owned() },
        "fg": css(theme.fg),
        "fgSoft": css(theme.fg_soft),
        "rule": css(theme.rule),
        "ruleSoft": css(theme.rule_soft),
        "solid": css(theme.solid),
        "onSolid": css(theme.on_solid),
    })
}

#[cfg(test)]
mod tests {
    use orca_interface::sky::{SUNRISE_ELEVATION, sky_at};
    use orca_interface::theme::Theme;
    use orca_ui::sk;

    use super::{Answer, Phone, css, look};
    use orca_interface::screens::pod::phone::Face;

    #[test]
    fn colours_are_written_as_css() {
        assert_eq!(css(sk::Color4f::new(1.0, 1.0, 1.0, 1.0)), "#ffffff");
        assert_eq!(css(sk::Color4f::new(0.0, 0.0, 0.0, 0.5)), "rgba(0, 0, 0, 0.5)");
    }

    #[test]
    fn the_look_has_what_the_shell_library_reads() {
        let sky = sky_at(SUNRISE_ELEVATION);
        let theme = Theme::of(&sky);
        let value = look(&sky, sky.ground, &theme, false, false);
        // `theme_of` in crates/app/src/webcontrol.rs keeps a look with these and only these.
        assert_eq!(value["mode"], "sunrise");
        assert_eq!(value["stops"].as_array().map(Vec::len), Some(6));
        assert_eq!(value["ground"], "#171b1e");
        for name in ["fg", "fgSoft", "rule", "ruleSoft", "solid", "onSolid"] {
            let text = value[name].as_str().unwrap_or_default();
            assert!(text.starts_with('#') || text.starts_with("rgba("), "{name}: {text}");
            assert!(text.len() <= 64);
        }
        assert_eq!(look(&sky, sky.ground, &theme, true, false)["mode"], "cover");
        assert_eq!(look(&sky, sky.ground, &theme, false, true)["mode"], "sky");
    }

    #[test]
    fn the_panel_shows_nothing_until_it_is_known_and_then_what_runs() {
        let mut phone = Phone::default();
        assert_eq!(phone.face(), None);
        phone.answer(Answer::Opened(None));
        assert_eq!(phone.face(), Some(Face::Choose { busy: false, error: None }));
        phone.busy = true;
        phone.answer(Answer::Started(Err("no network".into())));
        let Some(Face::Choose { busy, error }) = phone.face() else { panic!("choices") };
        assert!(!busy);
        assert_eq!(
            error.as_deref(),
            Some("Web Control didn't start (no network). Try again, or use the other option.")
        );
        phone.answer(Answer::Started(Ok("http://10.0.0.2:5/#t".into()))); // scan:allow a made-up address
        assert_eq!(phone.face(), Some(Face::Open { url: "http://10.0.0.2:5/#t".into() })); // scan:allow a made-up address
        phone.answer(Answer::Stopped);
        assert_eq!(phone.face(), Some(Face::Choose { busy: false, error: None }));
        phone.reopen();
        assert_eq!(phone.face(), None, "a panel that opens again asks again");
    }
}
