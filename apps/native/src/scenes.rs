// <wtl> project: orca | file: apps/native/src/scenes.rs | author: watchthelight </wtl>
//! The window of the program: what each state of `Shell` looks like, and which control does
//! what. `view` builds the frame from the state, as `App.svelte` chose its screen; `event`
//! takes a control that was pressed and calls the method of the shell library that the page's
//! control called (docs/plans/native-app-2.6.md has the table).

use std::time::{Duration, Instant};

use orca_app::players::{Player, Presence};
use orca_interface::chrome::{keys as bar, title_bar_with, window};
use orca_interface::controls::Ui;
use orca_interface::field::Field;
use orca_interface::marks::Player as Mark;
use orca_interface::pod::{Item, PodView};
use orca_interface::screens::compact::{self as compact_screen};
use orca_interface::screens::friends::{self, clean_code};
use orca_interface::screens::home::{self, Act, Home};
use orca_interface::screens::intro::{self, intro_with as intro_screen};
use orca_interface::screens::invite;
use orca_interface::screens::name::{self, Join};
use orca_interface::screens::pod::add::{self, Add, Tab};
use orca_interface::screens::pod::art::Backdrop;
use orca_interface::screens::pod::chat;
use orca_interface::screens::pod::controls::keys as controls;
use orca_interface::screens::pod::lyrics as lyrics_panel;
use orca_interface::screens::pod::panel as panel_room;
use orca_interface::screens::pod::people::keys as people;
use orca_interface::screens::pod::queue::keys as queue;
use orca_interface::screens::pod::queue::{self as lane, Held};
use orca_interface::screens::pod::recap::{recap as recap_card, recap_of};
use orca_interface::screens::pod::stage::keys as stage;
use orca_interface::screens::pod::standing::{Tuning, balance_off, jump_off, queue_off};
use orca_interface::screens::pod::sync as sync_panel;
use orca_interface::screens::pod::voice;
use orca_interface::screens::pod::{BAR, Panel, Pod, luminous, pod};
use orca_interface::screens::report::{self, Crash};
use orca_interface::screens::settings::{self, Pane, Profile, Settings, Source};
use orca_interface::screens::settings_panes::{
    self as panes, FriendsPane, HelpPane, PlayerPane, PlayerRow, PrivacyPane, SignIn, SkyPane,
    UpdatesPane, Usage,
};
use orca_interface::screens::standby;
use orca_interface::sky::{Ink, SUNRISE_ELEVATION, Sky, painted, sky_at};
use orca_interface::strings::players as strings;
use orca_interface::theme::Theme;
use orca_interface::transition::{self, Effect, ways};
use orca_interface::widgets::{Button, Kind, button, icon_button};
use orca_ui::anim::{Key, key, sub};
use orca_ui::icon::Icon;
use orca_ui::tree::Node;
use orca_ui::window::{App, Carrying, Command, Event, Frame};
use winit::keyboard::{Key as Pressed, NamedKey};

use crate::covers::key_of;
use crate::question::{keys as asks, question};
use crate::router;
use crate::shell::{
    Ask, Face, Overlay, SCRUB_FOR, SETTLE, Screen, Shell, Starting, VOLUME_EVERY, WAIT,
    display_name,
};
use crate::store;
use orca_interface::screens::settings_panes::Update;

/// The gear in the title bar, over a Pod, and the arrow of a new version.
const GEAR: Key = key("app.settings");
const UPDATE: Key = key("app.update");
/// The key the compact player's faces cross under.
const COMPACT_FACES: Key = key("compact.faces");

/// Only the Pod actions fade. Keep their labels during exit without retaining the Pod.
#[derive(Default)]
pub struct PodBar {
    action: Option<(Button<'static>, &'static str)>,
    settings: bool,
}

impl PodBar {
    fn draw(
        &mut self,
        ui: &mut Ui,
        view: Option<&PodView>,
        face: Face,
        settings: bool,
    ) -> Option<Node> {
        use orca_interface::strings::invite as words;
        use orca_ui::tree::taffy::prelude::*;
        let t = ui.frame.tweens.presence(
            key("app.pod-bar"),
            view.is_some(),
            ways::SCREEN_IN,
            ways::SCREEN_OUT,
        );
        if let Some(view) = view {
            self.settings = settings;
            self.action = if !view.is_host() || view.stage == "over" || settings {
                None
            } else if face == Face::Invite {
                Some((invite::queue_button(), ""))
            } else {
                Some((
                    Button::new(people::INVITE, "invite", Kind::Quiet, "Invite"),
                    if view.full() { words::FULL } else { "" },
                ))
            };
        } else if t == 0.0 {
            return None;
        }
        let mut group = Node::new(Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            gap: Size { width: length(orca_interface::theme::space::S1), height: zero() },
            ..Style::default()
        })
        .name("bar-group");
        if let Some((action, title)) = &self.action {
            group = group.child(button(ui, action.clone()).title(*title));
        }
        group = group.child(
            icon_button(ui, GEAR, "settings", Icon::Settings, "Settings").toggled(self.settings),
        );
        group.item.inert = view.is_none();
        Some(Effect::fade(t).apply(group))
    }
}

/// How often the position of a playing track is drawn anew.
const POSITION_EVERY: Duration = Duration::from_millis(250);
/// How long the page waits for its window to arrive at the other size before it draws anyway
/// (lib/compact.svelte.ts, `PATIENCE_MS`).
const SWITCH_PATIENCE: Duration = Duration::from_millis(800);
/// How often the live sky is worked out again.
const SKY_EVERY: Duration = Duration::from_secs(60);

fn mark_of(player: Player) -> Mark {
    match player {
        Player::Spotify => Mark::Spotify,
        Player::Tidal => Mark::Tidal,
        Player::YoutubeMusic => Mark::YoutubeMusic,
        Player::Qobuz => Mark::Qobuz,
        Player::AppleMusic => Mark::AppleMusic,
        Player::SoundCloud => Mark::SoundCloud,
    }
}

fn presence_word(presence: Option<Presence>) -> &'static str {
    match presence {
        Some(Presence::Connected) => strings::CONNECTED,
        Some(Presence::Running) => strings::RUNNING,
        Some(Presence::NotRunning) => strings::NOT_RUNNING,
        None => "",
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Light {
    sky: Sky,
    panel: orca_ui::sk::Color4f,
    elevation: f64,
    bearing: f64,
}

/// Keep the last drawn sky so a reversal can start midway through a turn.
#[derive(Default)]
pub struct Horizon {
    target: Option<(Ink, bool)>,
    shown: Option<Light>,
    from: Option<(Light, u32)>,
}

impl Horizon {
    fn draw(
        &mut self,
        tweens: &mut orca_ui::anim::Tweens,
        elevation: f64,
        bearing: Option<f64>,
        held: bool,
    ) -> Light {
        use orca_interface::motion::duration;
        const TURN: Key = key("sky.horizon");
        let sky = sky_at(elevation);
        let live = bearing.is_some();
        let previous = self.target.replace((sky.ink, live));
        // Switching to or from the real sun also moves the gradient when the
        // foreground stays the same. Its bearing changes slightly every frame.
        let changed = !held && previous.is_some_and(|(_, was_live)| was_live != live);
        let crossed = previous.is_some_and(|(ink, _)| ink != sky.ink);
        if tweens.reduced {
            self.from = None;
        } else if changed || crossed {
            let ms = if changed { duration::SKY } else { duration::ENTER };
            self.from = self.shown.take().map(|light| (light, ms));
            tweens.set(TURN, 0.0);
        } else if held && matches!(self.from, Some((_, duration::SKY))) {
            // A hand on the dial takes over immediately.
            self.from = None;
        }
        let mut light = Light {
            panel: Theme::panel_for(sky.ink),
            sky,
            elevation,
            // The gradient points away from the sun.
            bearing: bearing.unwrap_or(orca_interface::chrome::STILL_ANGLE + 180.0),
        };
        if let Some((from, ms)) = &self.from {
            let part = tweens.to(TURN, 1.0, *ms as f32, |t| t * t * (3.0 - 2.0 * t));
            if part < 1.0 {
                light.panel = orca_interface::theme::mix(light.panel, from.panel, part);
                let t = f64::from(part);
                light.sky = orca_interface::sky::mix_sky(&from.sky, &light.sky, t);
                light.sky.stars = from.sky.stars + (light.sky.stars - from.sky.stars) * t;
                if part < 0.5 {
                    light.sky.ink = from.sky.ink;
                }
                if *ms == duration::SKY {
                    let arc = (light.bearing - from.bearing + 180.0).rem_euclid(360.0) - 180.0;
                    light.bearing = (from.bearing + arc * t).rem_euclid(360.0);
                    light.elevation = from.elevation + (elevation - from.elevation) * t;
                }
            } else {
                self.from = None;
            }
        }
        self.shown = Some(light.clone());
        light
    }
}

impl Shell {
    fn presence_of(&self, player: Player) -> Option<Presence> {
        self.statuses.as_ref()?.iter().find(|status| status.player == player).map(|s| s.presence)
    }

    /// What can be done about the chosen player from its row.
    fn act(&self) -> Option<Act> {
        let selected = self.selected();
        if self.presence_of(selected) == Some(Presence::NotRunning) {
            return Some(Act::Open);
        }
        let started_elsewhere = self.statuses.iter().flatten().any(|status| {
            status.player == selected && status.presence != Presence::NotRunning && !status.direct
        });
        started_elsewhere.then_some(Act::Restart)
    }

    /// Where the sun stands, and the side it is on while the sky follows it.
    fn sun(&mut self) -> (f64, Option<f64>) {
        if let Some(minutes) = self.sky_minutes() {
            return (self.sky_day().elevation_at(minutes), None);
        }
        if self.store.flag(store::SKY_LIVE, false)
            && let Some((lat, lon)) = self.store.sky_place()
        {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as i64);
            let at = orca_interface::sun::sun_position(now, lat, lon);
            return (at.elevation, Some(at.azimuth));
        }
        (SUNRISE_ELEVATION, None)
    }

    /// The night sky the window shows now, as Stars.svelte's `frameNow`: the real sky over the
    /// place that is set, or the sky of a time held on the dial, today. None at Sunrise (no
    /// place and no time held), under a cover, and while the sky is light.
    fn night(
        &mut self,
        elevation: f64,
        stars: f64,
        base: &Theme,
        covered: bool,
    ) -> Option<orca_interface::nightsky::Night> {
        use orca_interface::{heavens, nightsky};
        if covered {
            return None;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |since| since.as_secs_f64());
        let local = crate::localtime::minutes_now();
        let held = self.sky_minutes();
        let live = self.store.flag(store::SKY_LIVE, false) && self.store.sky_place().is_some();
        let when = match held {
            // `instantOf`: that time today, on the local clock.
            Some(minutes) => now + (minutes - local) * 60.0,
            // Stars still visible while returning to Sunrise fade at the saved place.
            None if live || stars > 0.0 => now,
            None => return None,
        };
        if stars <= 0.0 && heavens::glow_of(elevation) <= 0.0 {
            return None;
        }
        // `placeOrDefault`: the place that is set, else one on the listener's own meridian.
        let place = self.store.sky_place().unwrap_or_else(|| {
            let utc = (now / 60.0).rem_euclid(1_440.0);
            let east = (local - utc + 720.0).rem_euclid(1_440.0) - 720.0;
            heavens::default_place(east)
        });
        let mut night = match nightsky::shared_maps(nightsky::default_sky_dir()) {
            Ok(maps) => nightsky::Night::at(maps, when, place, stars, elevation),
            Err(_) => nightsky::Night::seeded(stars, base.fg),
        };
        night.angle = held.map(|minutes| {
            orca_interface::sky::gradient_angle(orca_interface::dial::angle_of(minutes))
        });
        Some(night)
    }

    /// What the Pod's player is called in the shell, for covers.
    pub(crate) fn pod_player(&self) -> Option<Player> {
        crate::shell::player_named(&self.view.as_ref()?.player.provider)
    }

    /// Asks for the covers the Pod's screen shows.
    fn want_covers(&mut self) {
        let Some(view) = &self.view else { return };
        let player = crate::shell::player_named(&view.player.provider);
        let mut keys: Vec<String> = Vec::new();
        keys.extend(view.queue.current.iter().filter_map(|item| key_of(item, player)));
        keys.extend(view.queue.upcoming.iter().take(24).filter_map(|item| key_of(item, player)));
        for key in keys {
            self.covers.want(&self.core, &self.inbox, &key, player);
        }
    }

    /// The question or the report that stands over the screen, if one does.
    fn overlay_node(&mut self, ui: &mut Ui) -> Option<Node> {
        let now = self.overlay();
        let t = ui.frame.tweens.presence(
            transition::keys::DIALOG,
            now.is_some(),
            ways::DIALOG_IN,
            ways::DIALOG_OUT,
        );
        // A question that was answered is drawn once more as it was, while it goes out.
        let (shown, words) = match now {
            Some(Overlay::Question(ask)) => {
                let words = self.words_of(ask);
                self.last_dialog = Some((Overlay::Question(ask), Some(words.clone())));
                (Overlay::Question(ask), Some(words))
            }
            Some(Overlay::Crash) => {
                self.last_dialog = Some((Overlay::Crash, None));
                (Overlay::Crash, None)
            }
            Some(Overlay::Logs) => {
                self.last_dialog = Some((Overlay::Logs, None));
                (Overlay::Logs, None)
            }
            None if t > 0.0 => self.last_dialog.clone()?,
            None => return None,
        };
        let mut node = match (shown, words) {
            (Overlay::Question(_), Some(words)) => question(ui, &words),
            (Overlay::Logs, _) => self.logs_node(ui),
            _ => {
                let note = self.crash.as_ref()?;
                let when = date_text(note.when_ms);
                let crash = Crash {
                    when,
                    with_log: self.crash_with_log,
                    sending: self.crash_sending,
                    failure: self.gaps.typed.failure.clone(),
                    sent: self.gaps.typed.sent.clone(),
                };
                let typed = &mut self.gaps.typed;
                report::crash_with(ui, &crash, &mut typed.note, &mut typed.reply)
            }
        };
        node = Effect::grow(t).apply(node);
        node.item.inert = now.is_none();
        // `dialog.showModal()`: the screen beneath is out of the keyboard's reach.
        node.item.modal = now.is_some();
        Some(node)
    }

    /// One screen of the window, built from the state as it is now: the one that is there, and
    /// the ones that are leaving while it arrives. A Pod's screens need the Pod, and a screen
    /// whose Pod is gone has nothing to be drawn from.
    fn screen_node(&mut self, ui: &mut Ui, id: u64, player: Option<Player>) -> Option<Node> {
        Some(match id {
            ids::SETTINGS => self.settings_node(ui),
            ids::INTRO => self.intro_node(ui),
            ids::NAME => name::name(ui, &mut self.name_field),
            ids::JOIN => {
                let waiting = self.connecting_since.is_some_and(|since| since.elapsed() >= WAIT)
                    || (self.connecting() && self.connecting_since.is_none());
                let joining = self.starting == Some(Starting::Join) && !self.abandoned;
                let join = Join {
                    notice: self.join_notice.clone(),
                    busy: self.closing || self.abandoned,
                    waiting: waiting && (joining || self.connecting()),
                    friends_on: self.friends_on,
                    connecting: joining || self.connecting(),
                    hosted: name::Hosted {
                        notice: self.gaps.list_notice.clone(),
                        pods: self.gaps.listed.clone(),
                    },
                };
                name::join_with(ui, &mut self.join_field, &join, Some(&mut self.gaps.join))
            }
            ids::FRIENDS => friends::friends(ui, &self.friends, &mut self.friends_field),
            ids::STANDBY => {
                // A screen whose Pod is gone is drawn from the Pod as it last stood, as it
                // fades out.
                let view = self
                    .view
                    .clone()
                    .or_else(|| self.ended.clone())
                    .or_else(|| self.row.gone.clone())?;
                // The card of a Pod that ended: of the one this side ended, or of the one the
                // host ended, as it last stood open (pod/Recap.svelte, screens/Pod.svelte).
                let stood = if view.stage == "over" && self.ended.is_none() {
                    self.row.last_open.clone()
                } else {
                    self.ended.clone()
                };
                let card = stood.and_then(|stood| recap_of(&stood));
                let card = card.map(|card| recap_card(ui, &card));
                standby::standby(ui, Some(&view), true, card)
            }
            ids::INVITE => {
                // After Let in the face is the Pod as it stood, inert, until the player is in.
                let held = self.gaps.admitted.as_ref().map(|(view, _)| view.clone());
                let view =
                    held.clone().or_else(|| self.view.clone()).or_else(|| self.row.gone.clone())?;
                let mut node = invite::invite(ui, &view, self.said_now());
                node.item.inert = held.is_some();
                node
            }
            ids::POD => {
                let view = self.view.clone().or_else(|| self.row.gone.clone())?;
                self.pod_node(ui, &view, player)
            }
            _ => self.home_node(ui),
        })
    }

    /// The intro: the page that leaves slides back and fades on the exit curve while each
    /// part of the one that arrives lands on the spring, the first part first (`pages.ts`).
    fn intro_node(&mut self, ui: &mut Ui) -> Node {
        self.intro_sync();
        let now = Instant::now();
        // A document read in place is a page of its own, numbered past the intro's.
        let at = match self.intro.reading {
            Some(which) => 1000 + which as usize,
            None => self.intro.at,
        };
        let go = self.intro_move.get_or_insert(crate::shell::IntroMove {
            from: at,
            to: at,
            since: now - Duration::from_secs(10),
        });
        if go.to != at {
            go.from = go.to;
            go.to = at;
            go.since = now;
        }
        let (from, ms) = (go.from, now.duration_since(go.since).as_secs_f64() * 1000.0);
        let mut node = intro_screen(ui, &self.intro, &self.installation.view);
        if from == at || ms > INTRO_MS {
            return node;
        }
        let way = if at > from { 1.0 } else { -1.0 };
        let opened = |code: usize, intro: &mut intro::Intro| {
            if code >= 1000 {
                intro.reading = Some(if code == 1000 {
                    intro::Reading::Terms
                } else {
                    intro::Reading::Privacy
                });
            } else {
                intro.reading = None;
                intro.at = code;
            }
        };
        let leaving = transition::presence_at(1.0, false, ways::PAGE_OUT, ways::PAGE_OUT, ms);
        let mut before = self.intro.clone();
        opened(from, &mut before);
        let mut old = intro_screen(ui, &before, &self.installation.view);
        let old = router::find_mut(&mut old, "step").map(std::mem::take);
        router::cross_intro(&mut node, old, way, ms as f32, leaving);
        node
    }

    /// Home, with the player's menu as far as it has come out.
    fn home_node(&mut self, ui: &mut Ui) -> Node {
        let selected = self.selected();
        let t = ui.frame.tweens.presence(
            transition::keys::PANEL ^ 0x4d45_4e55,
            self.menu_open,
            ways::MENU_IN,
            ways::MENU_OUT,
        );
        let menu = (self.menu_open || t > 0.0).then(|| {
            Player::ALL
                .iter()
                .map(|player| (mark_of(*player), presence_word(self.presence_of(*player))))
                .collect()
        });
        let model = Home {
            player: mark_of(selected),
            presence: presence_word(self.presence_of(selected)),
            version: self.version.clone(),
            act: self.act(),
            menu,
            failure: self.create_notice.clone().or_else(|| self.notice.clone()),
            said: self.replaced.clone(),
        };
        // A Pod is being made here: the rest is inert, and once WAIT has gone by the buttons
        // say Connecting and Cancel (Home.svelte, `creating` and `waiting`).
        let creating = self.starting == Some(Starting::Create) && !self.abandoned;
        let waiting =
            creating && self.connecting_since.is_some_and(|since| since.elapsed() >= WAIT);
        let wait = home::Wait { creating, waiting };
        let mut node =
            home::home_with(ui, &model, wait, Some(&mut self.gaps.home), &self.installation.view);
        if let Some(menu) = router::find_mut(&mut node, "player-menu") {
            router::modify(menu, |n| Effect::grow(t).apply(n));
            menu.item.inert |= !self.menu_open;
        }
        node
    }

    /// The pages of Settings cross when the tab changes (`transition:label`, a blur and a
    /// fade over the time of a state change).
    fn cross_pages(&mut self, ui: &mut Ui, root: &mut Node) {
        let pane = self.settings_pane;
        let inner = self.more.beyond.inner;
        let id = inner.map_or(pane as u64, |page| Pane::ALL.len() as u64 + page as u64);
        let shown = self.pages.show(
            ui.frame.tweens,
            transition::keys::PAGE,
            id,
            (pane, inner),
            ways::LABEL_IN,
            ways::LABEL_OUT,
        );
        let mut leaving = Vec::new();
        let mut now = 1.0;
        for ((shown_pane, shown_inner), t) in shown {
            if (shown_pane, shown_inner) == (pane, inner) {
                now = t;
                continue;
            }
            // The page that leaves is built as it was, from the same state with its pane.
            let mut view = self.settings_view();
            view.pane = shown_pane;
            self.more.beyond.inner = shown_inner;
            let page = settings::page(
                ui,
                &view,
                &mut self.settings_name,
                &mut self.code_field,
                &mut self.more.beyond,
            );
            self.more.beyond.inner = inner;
            leaving.push((page, t));
        }
        router::cross_pages(root, now, leaving);
    }

    /// The whole window.
    fn build(&mut self, frame: &mut Frame) -> Node {
        let fonts = frame.fonts;
        let (elevation, bearing) = self.sun();
        if let Some(lab) = self.dev.lab.clone()
            && let Some(root) = orca_interface::lab::build(frame, fonts, &lab, elevation)
        {
            return root;
        }
        self.covers.begin_frame();
        self.want_covers();
        let held = self.sky_minutes().is_some();
        let Light { sky, panel: dial_panel, elevation, bearing } =
            self.horizon.draw(frame.tweens, elevation, bearing, held);
        let bearing = Some(bearing);
        let ground = painted(&sky, bearing);

        // The artwork of what plays is the environment while a Pod shows it.
        let player = self.pod_player();
        let in_pod = self.in_pod_screen() && !self.pod_settings;
        let artwork = self.environment_art(frame.tweens, player, in_pod);
        // A cover that could light the window, and one that does (the dial offers the switch).
        let could = in_pod
            && self
                .view
                .as_ref()
                .and_then(|view| view.queue.current.as_ref())
                .and_then(|item| key_of(item, player))
                .and_then(|key| self.covers.backdrop(&key))
                .is_some();
        // Input follows the switch immediately, even halfway through a fade.
        let covered = artwork.is_some() && self.store.flag(store::COVER_LIGHT, true);
        let light = crate::artfade::cover_light(frame.tweens, artwork.is_some(), covered);
        let artwork = artwork.filter(|_| light > 0.0).map(|(behind, front, progress)| Backdrop {
            behind,
            front,
            progress,
            light,
        });
        let base = Theme::painted(sky.ink, &ground);
        // The night sky behind the screen (Stars.svelte in Frame.svelte): out as the sky goes
        // dark, not while a cover lights the window over it.
        orca_interface::nightsky::set_current(self.night(
            elevation,
            sky.stars,
            &base,
            light >= 1.0,
        ));
        let sky_theme = if self.compact_on { compact_screen::luminous(&base) } else { base };
        let cover_theme = luminous(&base);
        let theme = sky_theme.toward_cover(cover_theme, light);
        // The phone gets the chosen mode once, not a theme update on every frame.
        self.tell_phone(
            &sky,
            ground.ground,
            if covered { &cover_theme } else { &sky_theme },
            covered,
        );
        let mut ui = Ui { fonts, theme, frame };

        let mut actions: Vec<Node> = Vec::new();
        if self.available.is_some()
            && !self.show_intro()
            && !self.pod_settings
            && self.screen != Screen::Settings
        {
            let label = format!(
                "Version {} is ready to install",
                self.available.clone().unwrap_or_default()
            );
            actions.push(icon_button(&mut ui, UPDATE, "update", Icon::Update, &label));
        }

        if self.switching.is_some() {
            // Between the two sizes nothing but the environment shows: a full layout in a small
            // window, or the small one in a full window, would be on screen for as long as the
            // window takes.
            let seen = painted(&sky, bearing).ground;
            let mut root = window(ground, Node::default(), None);
            if let Some(artwork) = artwork {
                let under = orca_ui::tree::rgba(seen[0], seen[1], seen[2], 1.0);
                root.children.insert(1, artwork.node(under));
                root.item.look.lcd = true;
            }
            return root;
        }
        let overlay;
        if self.compact_on && self.view.is_some() {
            // The compact player is the whole window, with no title bar.
            let view = self.view.clone().unwrap_or_default();
            let cover = self.stage_art(ui.frame.tweens, &view, player).flatten();
            // The side's faces cross over the state time (lib/enter.ts, `body`).
            let which = compact_screen::Which::of(&view);
            // An accepted offer that is no longer one is not waited for (the page's effect).
            if !matches!(which, compact_screen::Which::Offer { .. }) {
                self.row.accepting = false;
            }
            let faces = self.compact_faces.show(
                ui.frame.tweens,
                COMPACT_FACES,
                which.id(),
                which,
                ways::BODY,
                ways::BODY,
            );
            let notice = self.said_now().map(str::to_owned);
            let feel = compact_screen::Feel {
                faces: &faces,
                notice: notice.as_deref(),
                accepting: self.row.accepting,
            };
            let mut root = compact_screen::compact(
                &mut ui,
                &ground,
                &view,
                &self.telemetry_json,
                self.compact_on_top,
                compact_screen::Art::Live { cover, environment: artwork },
                &feel,
            );
            root.item.look.lcd = true;
            if let Some(node) = self.overlay_node(&mut ui) {
                root.children.push(node);
            }
            return root;
        }
        let in_pod = self.in_pod_screen();
        if let Some(group) = self.pod_bar.draw(
            &mut ui,
            self.view.as_ref().filter(|_| in_pod),
            self.face,
            self.pod_settings,
        ) {
            actions.push(group);
        }
        let id = if in_pod {
            let view = self.view.clone().unwrap_or_default();
            let hosting = view.role == "host";
            if self.pod_settings {
                ids::SETTINGS
            } else if view.stage == "over"
                || (!hosting && (view.stage == "connecting" || view.stage == "waiting"))
            {
                ids::STANDBY
            } else if hosting && self.face == Face::Invite {
                ids::INVITE
            } else {
                ids::POD
            }
        } else {
            if self.show_intro() && !self.connecting() {
                ids::INTRO
            } else if self.screen == Screen::Settings && !self.connecting() {
                ids::SETTINGS
            } else if self.screen == Screen::Name && !self.connecting() {
                ids::NAME
            } else if self.screen == Screen::Join || self.connecting() {
                ids::JOIN
            } else if self.screen == Screen::Friends {
                ids::FRIENDS
            } else if self.ended.is_some() {
                ids::STANDBY
            } else {
                ids::HOME
            }
        };
        if id != ids::POD {
            // The Pod's screen is on its way out or gone: the next one's seats come in afresh.
            self.row.seen.clear();
            self.row.offer_mode = 0;
        }
        let first = id == ids::INTRO && self.intro.at == 0 && self.intro.reading.is_none();
        self.installation_page((id == ids::HOME || first).then_some(id));
        let screen = self.screen_node(&mut ui, id, player).unwrap_or_default();
        // The screens cross: the one that is there arrives and the ones before it leave.
        let shown = self.screens.show(
            ui.frame.tweens,
            transition::keys::SCREEN,
            id,
            id,
            ways::SCREEN_IN,
            ways::SCREEN_OUT,
        );
        let mut leaving = Vec::new();
        let mut now = 1.0;
        for (shown_id, t) in shown {
            if shown_id == id {
                now = t;
            } else if let Some(old) = self.screen_node(&mut ui, shown_id, player) {
                leaving.push((old, t));
            }
        }
        overlay = self.overlay_node(&mut ui);
        let hovered = ui.frame.hovered == Some(bar::SUNDIAL);
        let dial = self.dial_view(hovered, covered, could, ui.frame.focused);
        ui.theme.panel = orca_interface::theme::mix(cover_theme.panel, dial_panel, light);
        let title = title_bar_with(&mut ui, elevation, actions, dial.as_ref(), light);
        ui.theme = theme;
        let mut root = window(ground, screen, Some(title));
        router::cross_screens(&mut root, now, leaving);
        if id == ids::SETTINGS {
            self.cross_pages(&mut ui, &mut root);
        } else {
            self.pages = Default::default();
            ui.frame.tweens.forget(settings::keys::GLIDE);
        }
        if let Some(artwork) = artwork {
            let seen = painted(&sky, bearing).ground;
            let under = orca_ui::tree::rgba(seen[0], seen[1], seen[2], 1.0);
            // The artwork lies over the sky and under the screen and the title bar.
            root.children.insert(1, artwork.node(under));
            root.item.look.lcd = true;
        }
        if let Some(node) = overlay {
            root.children.push(node);
        }
        root
    }

    /// The players in the order the list of Music player shows them: those whose state is read.
    fn listed_players(&self) -> Vec<Player> {
        let Some(list) = &self.statuses else { return Vec::new() };
        Player::ALL
            .iter()
            .copied()
            .filter(|player| list.iter().any(|status| status.player == *player))
            .collect()
    }

    /// The services that have a sign-in, in the order the list shows them.
    fn sign_ins(&self) -> Vec<orca_app::accounts::Account> {
        self.accounts.iter().filter(|account| !account.through_player).copied().collect()
    }

    fn player_pane(&self) -> PlayerPane {
        let rows = self
            .listed_players()
            .into_iter()
            .filter_map(|player| {
                let presence = match self.presence_of(player)? {
                    Presence::Connected => panes::Presence::Connected,
                    Presence::Running => panes::Presence::Running,
                    Presence::NotRunning => panes::Presence::NotRunning,
                };
                let through = self
                    .accounts
                    .iter()
                    .any(|a| a.player == player && a.through_player && !a.signed_in);
                Some(PlayerRow {
                    player: mark_of(player),
                    presence,
                    open: presence == panes::Presence::NotRunning || through,
                })
            })
            .collect();
        let accounts = self
            .sign_ins()
            .iter()
            .map(|account| {
                let state = if !account.available {
                    SignIn::NotInBuild
                } else if account.waiting {
                    SignIn::Waiting
                } else if account.signed_in {
                    SignIn::SignedIn
                } else {
                    SignIn::SignedOut
                };
                (mark_of(account.player), state)
            })
            .collect();
        PlayerPane {
            spotify_queue: self.store.flag(store::SPOTIFY_QUEUE, false),
            selected: mark_of(self.selected()),
            rows,
            accounts,
            in_pod: self.view.is_some(),
        }
    }

    /// Who the picture choices are for: the listener as the Profile pane of Settings has them.
    pub fn picture_profile(&mut self) -> Profile {
        self.sync_picture();
        let felt = self.felt_now();
        orca_interface::confirm::set(felt);
        let discord = self.core.discord_account();
        let source = match self.more.beyond.picture.from.clone() {
            Some(name) => Source::Service(name),
            None => Source::Color,
        };
        let signed_in = self
            .accounts
            .iter()
            .filter(|account| account.signed_in)
            .map(|account| display_name(account.player).to_owned())
            .collect();
        Profile {
            saved: self.name.clone(),
            hue: f64::from(self.store.hue()),
            source,
            signed_in,
            missing: Vec::new(),
            discord_available: discord.available,
            in_pod: self.view.is_some(),
        }
    }

    fn settings_view(&mut self) -> Settings {
        let profile = self.picture_profile();
        Settings {
            pane: self.settings_pane,
            profile,
            player: self.player_pane(),
            sky: SkyPane {
                follow_sun: self.store.flag(store::SKY_LIVE, false),
                cover_light: self.store.flag(store::COVER_LIGHT, true),
                locating: self.more.locating,
                problem: self.more.problem.clone(),
                said: self.more.said.clone(),
            },
            friends: FriendsPane {
                list: self.friends.clone(),
                month: self.month.clone(),
                extra: self.extras.clone(),
            },
            privacy: PrivacyPane {
                usage: self.usage.map(|enabled| Usage { enabled }),
                discord_on: self.store.flag(store::DISCORD, false),
                lyrics: Some(self.core.lyrics_state().on),
                discord_available: self.discord.as_ref().map(|state| state.available),
                discord_shown: self.discord.as_ref().is_some_and(|state| state.shown),
                discord_retrying: self.discord.as_ref().is_some_and(|state| state.retrying),
                discord_connection_failed: self
                    .discord
                    .as_ref()
                    .is_some_and(|state| state.connection_failed),
                preview: self.more.preview,
                see_open: self.more.see_open,
            },
            updates: UpdatesPane {
                update: self.update.clone(),
                auto_checks: self.store.flag(store::UPDATE_CHECKS, true),
                shortcut: self.shortcut,
                shortcut_notice: self.more.shortcut_notice.clone(),
                progress: self.more.progress.clone(),
            },
            help: HelpPane {
                info: self.info.clone(),
                in_pod: self.view.is_some(),
                license_notice: self.more.license_notice.clone(),
            },
        }
    }

    fn settings_node(&mut self, ui: &mut Ui) -> Node {
        let view = self.settings_view();
        self.place_focus(ui.frame.focused);
        self.sync_liminal();
        settings::settings_with(
            ui,
            &view,
            &mut self.settings_name,
            &mut self.code_field,
            &mut self.more.beyond,
        )
    }

    fn pod_node(&mut self, ui: &mut Ui, view: &PodView, player: Option<Player>) -> Node {
        // The queue as this side shows it: the host's with the moves asked for on top.
        let replayed = crate::reorder::replay(&view.queue.upcoming, &self.moves).map(|rows| {
            let mut changed = view.clone();
            changed.queue.upcoming = rows;
            changed
        });
        let view = replayed.as_ref().unwrap_or(view);
        let mut telemetry = self.telemetry.clone();
        if let Some((tuning, _)) = self.draft {
            telemetry.get_or_insert_with(orca_interface::screens::pod::Telemetry::default).tuning =
                Some(tuning);
        }
        if self.panel == Some(Panel::Chat)
            && let Some(last) = view.chat.last()
        {
            self.chat_seen = last.n;
        }
        // No synced lyrics for the track: the panel shuts, and the lyrics button says why it
        // cannot open (decision 0029).
        let lyrics_state = self.core.lyrics_state();
        let none = lyrics_state.on && lyrics_state.shown == orca_app::lyrics::Shown::NotFound;
        if none && self.panel == Some(Panel::Lyrics) {
            self.panel = None;
            self.lyrics.closed();
        }
        // A panel comes in over the queue and goes out again, the queue under it fading the
        // other way (`transition:screen`, `queue`).
        if self.panel.is_some() {
            self.last_panel = self.panel;
        }
        let panel_t = ui.frame.tweens.presence(
            transition::keys::PANEL,
            self.panel.is_some(),
            ways::SCREEN_IN,
            ways::SCREEN_OUT,
        );
        let queue_t = ui.frame.tweens.presence(
            transition::keys::QUEUE,
            self.panel.is_none(),
            ways::QUEUE_IN,
            ways::QUEUE_OUT,
        );
        let which = self.panel.or(if panel_t > 0.0 { self.last_panel } else { None });
        let room = panel_room::room(ui, BAR).0;
        let now = Instant::now();
        let (body, opened, leaving, arriving) = if which == Some(Panel::Add) {
            let seen = self.prepare_library(ui.frame);
            self.body_begin(now, ui.frame.tweens.reduced);
            let (parts, opened) = self.add_body(view, now, seen);
            let (body, leaving, arriving) = self.body_end(parts);
            (body, opened, leaving, arriving)
        } else {
            (std::rc::Rc::new(Vec::new()), None, None, 1.0)
        };
        let (chip, results) = (self.chip_ms(now), self.results_id());
        let panel = match which {
            Some(Panel::Add) => Some(add::add(
                ui,
                Add {
                    tab: self.add_tab,
                    search: if self.add_tab == Tab::Library {
                        &mut self.stock.filter
                    } else {
                        &mut self.add_search
                    },
                    note: &mut self.add_note,
                    library: self.finds.player().is_some(),
                    notes: view.reactions,
                    room,
                    opened,
                    said: self.stock.said.clone(),
                    body,
                    leaving,
                    arriving,
                    hint: self.finds.hint(),
                    chip,
                    results,
                },
            )),
            Some(Panel::Sync) => {
                Some(sync_panel::sync(ui, view, telemetry.as_ref(), self.presets.as_ref()))
            }
            Some(Panel::Chat) => {
                Some(chat::chat_said(ui, view, &mut self.chat_field, room, self.gaps.chat.said))
            }
            Some(Panel::Voice) => {
                if self.panel == which {
                    let interval = if ui.frame.tweens.reduced { 1000 } else { 125 };
                    ui.frame.command(Command::WakeAt(now + Duration::from_millis(interval)));
                }
                Some(voice::menu(
                    ui,
                    view,
                    &self.call.timeline,
                    now,
                    &self.call.details(
                        self.telemetry.as_ref().and_then(|t| t.tuning).map_or(0, |t| t.offset_ms),
                        self.telemetry.as_ref().is_some_and(|t| t.utc_checked),
                        view.role == "host",
                    ),
                    self.call.audible,
                ))
            }
            Some(Panel::Control) => Some(self.phone_panel(ui, room)),
            Some(Panel::Lyrics) => {
                let elapsed = self.view_at.elapsed().as_millis() as u64;
                Some(self.lyrics.panel(ui, &self.core, view, elapsed, &mut self.out))
            }
            _ => None,
        };
        let notice = self.said_now().map(str::to_owned);
        let friend = self.friend_ctx();
        let row = self.people_row(ui, view, notice.as_deref(), &friend);
        let stage_art = self.stage_art(ui.frame.tweens, view, player);
        let can_open_player = player.is_some();
        self.follow_heart(view);
        let reacting: [bool; 4] = std::array::from_fn(|at| {
            self.reacting.get(&at).is_some_and(|since| since.elapsed() >= crate::shell::WAIT)
        });
        let heart = self.heart_view(Instant::now());
        let (dedication, crossing) =
            self.follow_stage(view, heart.as_ref(), Instant::now(), ui.frame.tweens.reduced);
        let covers = &self.covers;
        let art = |item: &Item| key_of(item, player).and_then(|key| covers.cover(&key));
        let held = self.carry.as_ref().map(|carried| carried.held.clone());
        let attaching = self.attaching.as_ref().map(|attach| lane::Attaching {
            item: &attach.item,
            field: &attach.field,
            notice: attach.notice.as_deref(),
            room,
        });
        let waiting = crate::reorder::waiting(&self.moves, Instant::now());
        let motion = lane::Motion {
            reflow: &self.queue_reflow,
            held: held.as_ref(),
            attaching,
            waiting: &waiting,
            clearing: self.clearing,
            said: &self.news.said,
            fresh: &self.news.fresh,
        };
        let shown = Pod {
            view,
            telemetry: telemetry.as_ref(),
            elapsed_ms: self.view_at.elapsed().as_millis() as u64,
            art: &art,
            queue_shown: self.queue_shown,
            panel_open: which,
            chat_seen: self.chat_seen,
            scrub_ms: self.scrub.map(|held| held.ms),
            level: self.level.map(|held| held.level),
            motion: &motion,
            row,
            can_open_player,
            stage_art,
            heart: heart.as_ref(),
            reacting,
            dedication: &dedication,
            crossing: crossing.as_ref(),
            lyrics: true,
            lyrics_none: none,
        };
        let mut node = pod(ui, &shown, panel, BAR);
        if let Some(panel) = router::find_mut(&mut node, "panel") {
            router::modify(panel, |n| Effect::fade(panel_t).apply(n));
            panel.item.inert = self.panel.is_none();
        }
        if which.is_some()
            && let Some(queue) = router::find_mut(&mut node, "queue-cell")
        {
            queue.item.look.opacity = queue_t;
            queue.item.inert = queue_t <= 0.0;
        }
        node
    }

    fn discord_status_visible(&self) -> bool {
        self.settings_pane == Pane::Privacy
            && (self.screen == Screen::Settings || self.pod_settings)
            && self.store.flag(store::DISCORD, false)
            && self.discord.as_ref().is_none_or(|state| state.available)
    }

    // Only poll the visible directory. A read schedules its own retry beyond
    // the service timeout. A reply schedules the next ordinary refresh.
    pub(crate) fn presence_due(&self) -> Option<Instant> {
        if !self.seen || self.friends_on != Some(true) || self.starting.is_some() {
            return None;
        }
        if self.pod_settings || self.screen == Screen::Settings {
            if self.settings_pane != Pane::Friends || self.more.beyond.friend.is_some() {
                return None;
            }
        } else if self.view.is_some() {
            return None;
        } else if self.screen == Screen::Join {
            return self.gaps.listed_due;
        } else if self.screen != Screen::Friends {
            return None;
        }
        if self.friends.busy || self.more.friends_busy || self.removing.is_some() {
            return None;
        }
        self.gaps.friends_due
    }

    /// When the window next has to be drawn though nothing changed.
    fn wake(&self, frame: &mut Frame) {
        let now = Instant::now();
        let mut at: Option<Instant> = None;
        let mut soonest = |when: Instant| at = Some(at.map_or(when, |was| was.min(when)));
        if self.discord_status_visible() {
            soonest(self.next_discord);
        }
        if let Some(since) = self.connecting_since
            && since + WAIT > now
        {
            soonest(since + WAIT);
        }
        if let Some((_, until)) = &self.said
            && *until > now
        {
            soonest(*until);
        }
        if let Some(go) = &self.intro_move
            && go.from != go.to
            && now.duration_since(go.since).as_secs_f64() * 1000.0 <= INTRO_MS
        {
            soonest(now + Duration::from_millis(8));
        }
        if self.panel == Some(Panel::Add) {
            if self.finds.reach_read
                && let Some(until) = self.finds.rest_until
            {
                soonest(until);
            }
            // A row that is on its way into the queue says so once a moment has passed.
            if let Some(since) = self.finds.sending.values().min()
                && *since + crate::finds::SLOW > now
            {
                soonest(*since + crate::finds::SLOW);
            }
            if let Some(at) = self.library_wake(now) {
                soonest(at);
            }
        }
        if self.panel == Some(Panel::Lyrics)
            && let Some(at) = self.lyrics.wake(now)
        {
            soonest(at);
        }
        if let Some(at) = self.presence_due() {
            soonest(at);
        }
        if let Some(at) = self.heart_wake(now) {
            soonest(at);
        }
        if let Some(at) = self.stage_wake(now) {
            soonest(at);
        }
        for since in self.reacting.values() {
            if *since + crate::shell::WAIT > now {
                soonest(*since + crate::shell::WAIT);
            }
        }
        // A cover that did not come is asked for again when its time is up.
        if let Some(at) = self.covers.next_retry() {
            soonest(at.max(now));
        }
        let held = [
            self.scrub.map(|held| held.until),
            self.level.map(|held| held.until),
            self.draft.map(|(_, until)| until),
        ];
        for until in held.into_iter().flatten().filter(|until| *until > now) {
            soonest(until);
        }
        let playing = self
            .view
            .as_ref()
            .is_some_and(|view| view.stage == "open" && view.playback.timeline.state == "playing");
        if playing && self.seen {
            soonest(now + POSITION_EVERY);
        }
        if self.store.flag(store::SKY_LIVE, false) {
            // A night sky that turns with the Earth is drawn again before any star in it lags
            // a third of a pixel (Stars.svelte, `redrawMs`); the light alone once a minute.
            let turning = self.sky_minutes().is_none()
                && orca_interface::nightsky::current().is_some_and(|night| night.is_lit());
            let every = if turning && !frame.tweens.reduced {
                let (w, h) = (frame.size.0 * frame.scale, frame.size.1 * frame.scale);
                let ms = orca_interface::heavens::redraw_ms(f64::from(w), f64::from(h), 0.35);
                Duration::from_millis(ms)
            } else {
                SKY_EVERY
            };
            soonest(now + every);
        }
        if let Some(late) = crate::reorder::next_late(&self.moves, now) {
            soonest(late);
        }
        if let Some(at) = self.art.due(now) {
            soonest(at);
        }
        if let Some(at) = self.friend_notice_until().filter(|at| *at > now) {
            soonest(at);
        }
        if let Some(since) = self.switching
            && since + SWITCH_PATIENCE > now
        {
            soonest(since + SWITCH_PATIENCE);
        }
        if let Some(until) = self.gaps.copied_until {
            soonest(until);
        }
        if let Some(due) = self.focus_due() {
            soonest(due);
        }
        if let Some(until) = self.gaps.changed_until {
            soonest(until);
        }
        if let Some((_, since)) = &self.gaps.admitted {
            soonest(*since + crate::gaps::ADMIT_HELD);
        }
        if self.gaps.intro_saved.is_some()
            || self.more.felt.as_ref().is_some_and(|(_, _, since)| {
                since.elapsed().as_secs_f32() * 1000.0 < crate::gaps::INTRO_SAVED_MS
            })
        {
            soonest(now + Duration::from_millis(8));
        }
        if self.gaps.dial.running() {
            frame.tweens.request_frame();
        }
        if let Some(at) = self.moves.iter().filter_map(|each| each.answered).min() {
            soonest(at + crate::reorder::SETTLE);
        }
        if let Some(until) = self.news.fresh_until {
            soonest(until);
        }
        if let Some(at) = at {
            frame.command(Command::WakeAt(at));
        }
    }

    /// What happens on the timers: the players looked for, the day's look for a new version.
    fn tick(&mut self) {
        let now = Instant::now();
        if self.switching.is_some_and(|since| now >= since + SWITCH_PATIENCE) {
            self.switching = None;
        }
        if let Some(due) = self.presence_due().filter(|due| now >= *due) {
            // A window restored after sleep must not offer old invitations.
            let expired = now.duration_since(due) >= Duration::from_secs(12);
            if self.screen == Screen::Join && !self.pod_settings {
                if expired {
                    self.clear_listed();
                }
                self.load_listed();
            } else {
                if expired {
                    self.clear_hosting();
                }
                self.load_friends();
            }
        }
        if now >= self.next_discord && self.discord_status_visible() {
            self.discord = Some(self.core.discord_state());
            self.next_discord = now + Duration::from_secs(2);
        }
        let generation = self.view.as_ref().map(|view| view.playback.timeline.generation);
        if self.scrub.is_some_and(|held| {
            now >= held.until || generation.is_some_and(|g| g != held.generation)
        }) {
            self.scrub = None;
        }
        // The player reported another volume: that is the truth again, unless a request went
        // out in the last 400 ms (pod/Controls.svelte).
        let reported = self.view.as_ref().and_then(|view| view.player.volume);
        if self.level.is_some_and(|held| {
            now >= held.until
                || (reported != held.reported
                    && now.duration_since(self.volume_sent) > Duration::from_millis(400))
        }) {
            self.level = None;
        }
        if self.draft.is_some_and(|(_, until)| now >= until) {
            self.draft = None;
        }
        self.follow_add(now);
        self.settle_moves(now);
        self.watch_queue(now);
        self.dial_tick(now);
        self.gaps_tick(now);
        if now >= self.next_update {
            self.look_for_update();
            self.next_update = now + crate::shell::DAY;
        }
    }

    fn flush(&mut self, frame: &mut Frame) {
        for command in std::mem::take(&mut self.out) {
            if command == Command::Show {
                self.seen = true;
                self.looker.show(true);
            }
            frame.command(command);
        }
    }

    /// A control of an open question or report was pressed. Whether the press was one of theirs.
    fn answer(&mut self, pressed: Key) -> bool {
        let Some(overlay) = self.overlay() else { return false };
        let yes = pressed == asks::CONFIRM || pressed == report::keys::PRIMARY;
        let no = pressed == asks::CANCEL || pressed == report::keys::SECONDARY;
        if overlay == Overlay::Logs && pressed == report::keys::DETAILS {
            self.more.logs.open = !self.more.logs.open;
            return true;
        }
        if !(yes || no) {
            return pressed == report::keys::LOG && overlay == Overlay::Crash && {
                self.crash_with_log = !self.crash_with_log;
                true
            };
        }
        match overlay {
            Overlay::Question(Ask::Quit) => {
                if yes {
                    self.core.spawn({
                        let core = self.core.clone();
                        async move { core.quit_orca().await }
                    });
                } else {
                    self.quit_asked = false;
                    self.leave_asked = false;
                }
            }
            Overlay::Question(Ask::Link) => {
                let link = self.opened.take();
                if let (true, Some(link)) = (yes, link) {
                    self.follow(link);
                }
            }
            Overlay::Question(Ask::Leave) => {
                if yes {
                    self.leave(Screen::Home, false);
                } else {
                    self.leave_asked = false;
                }
            }
            Overlay::Question(Ask::Close) => self.closing_answered(yes),
            Overlay::Question(Ask::EndPodForUpdate) => {
                self.end_pod_for_update = false;
                if yes {
                    self.install_update(true);
                }
            }
            Overlay::Question(Ask::Installation) => self.installation_answer(yes),
            Overlay::Question(Ask::ForgetFriends) => self.forget_answered(yes),
            Overlay::Logs => self.logs_answered(yes),
            Overlay::Question(Ask::Remove) => {
                if let Some((id, _)) = self.removing.take()
                    && yes
                {
                    self.more.beyond.friend = None;
                    self.friend_call(move |core| {
                        Box::pin(async move { core.friends_remove(id).await })
                    });
                }
            }
            Overlay::Crash => {
                let Some(note) = self.crash.clone() else { return true };
                if self.gaps.typed.sent.is_some() {
                    // The report went, and Close is all that is left.
                    self.crash_closed();
                } else if yes {
                    self.crash_sending = true;
                    self.gaps.typed.failure = None;
                    let with_log = self.crash_with_log;
                    let (said, reply) =
                        (self.gaps.typed.note.text.clone(), self.gaps.typed.reply.text.clone());
                    let (core, inbox) = (self.core.clone(), self.inbox.clone());
                    self.core.spawn(async move {
                        let result = core.crash_send(note.id, said, reply, with_log).await;
                        inbox.post(crate::inbox::Msg::Sent(result));
                    });
                } else {
                    self.core.crash_forget(&note.id);
                    self.crash_closed();
                }
            }
        }
        true
    }

    /// A friends call that changes something, then the list read again.
    fn friend_call<F>(&mut self, call: F)
    where
        F: FnOnce(
                orca_app::App,
            ) -> std::pin::Pin<
                Box<dyn std::future::Future<Output = Result<(), String>> + Send>,
            > + Send
            + 'static,
    {
        self.friends.busy = true;
        self.friends.notice = None;
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        self.core.spawn(async move {
            let result = call(core).await;
            inbox.post(crate::inbox::Msg::FriendsChanged(result));
        });
    }

    /// A control was pressed or activated from the keyboard.
    fn activate(&mut self, pressed: Key) {
        self.more.moves.last_pressed = Some(pressed);
        if self.answer(pressed) {
            return;
        }
        // The sun dial: its button opens and shuts the panel, and any other press shuts it.
        let reduced = self.gaps.reduced;
        if pressed == bar::SUNDIAL {
            self.dial_toggle(reduced);
            return;
        }
        // Enter on the sun, which Tab reaches, does nothing: the arrows turn it.
        if pressed == orca_interface::sundial::keys::SUN {
            return;
        }
        if self.gaps.dial.open && !self.dial_keys(pressed, reduced) {
            self.dial_show(false, reduced);
        } else if self.gaps.dial.open {
            return;
        }
        // The window's own controls.
        if pressed == bar::MINIMIZE {
            self.out.push(Command::Minimize);
            return;
        }
        if pressed == bar::MAXIMIZE {
            self.out.push(Command::ToggleMaximize);
            return;
        }
        if pressed == bar::CLOSE {
            self.close_requested();
            return;
        }
        if pressed == UPDATE {
            self.open_settings("update");
            return;
        }
        if self.compact_on {
            self.compact_keys(pressed);
            return;
        }
        if self.in_pod_screen() {
            self.pod_keys(pressed);
            return;
        }
        if self.show_intro() {
            self.intro_keys(pressed);
            return;
        }
        match self.screen {
            Screen::Settings => self.settings_keys(pressed),
            Screen::Name => {
                if pressed == name::keys::BACK {
                    self.screen = Screen::Home;
                } else if pressed == name::keys::GO && store::name_fits(&self.name_field.text) {
                    let value = self.name_field.text.clone();
                    self.named(&value);
                }
            }
            Screen::Join => self.join_keys(pressed),
            Screen::Friends => self.friends_keys(pressed),
            Screen::Home => {
                if self.connecting() {
                    self.join_keys(pressed);
                } else if self.ended.is_some() && pressed == standby::keys::HOME {
                    self.ended = None;
                } else {
                    self.home_keys(pressed);
                }
            }
        }
    }

    /// The player menu's arrows, Home and End move the focus along its rows (PlayerSelect.svelte).
    fn home_arrow(&mut self, key: &Pressed, focused: Option<Key>) -> bool {
        if !self.menu_open {
            return false;
        }
        let len = Player::ALL.len();
        let at = (0..len).find(|i| Some(sub(home::keys::MENU, *i as u64)) == focused);
        let to = match key {
            Pressed::Named(NamedKey::ArrowDown) => at.map_or(0, |at| (at + 1) % len),
            Pressed::Named(NamedKey::ArrowUp) => at.map_or(len - 1, |at| (at + len - 1) % len),
            Pressed::Named(NamedKey::Home) => 0,
            Pressed::Named(NamedKey::End) => len - 1,
            _ => return false,
        };
        self.out.push(Command::Focus(sub(home::keys::MENU, to as u64)));
        true
    }

    /// The installer replaced an older Orca: Home says so once, under the buttons. Any press
    /// on Home, the line itself included, puts it away; it is not kept for a later start.
    pub fn say_replaced(&mut self, version: &str) {
        self.replaced = Some(orca_interface::strings::home::replaced(version));
    }

    pub(crate) fn home_keys(&mut self, pressed: Key) {
        let seen = self.replaced.take().is_some();
        if seen && pressed == home::keys::SAID {
            return;
        }
        let busy = self.closing || self.abandoned;
        // A press anywhere else dismisses the menu, as the popover is light-dismissed.
        let item = (0..Player::ALL.len()).any(|i| pressed == sub(home::keys::MENU, i as u64));
        if self.menu_open && pressed != home::keys::PLAYER && !item {
            self.menu_open = false;
        }
        if self.installation_key(pressed) {
            return;
        }
        if pressed == home::keys::PLAYER {
            self.menu_open = !self.menu_open;
            if self.menu_open {
                // It opens with the focus on the chosen player, drawn when a key opened it.
                let at = Player::ALL.iter().position(|p| *p == self.selected()).unwrap_or(0);
                let row = sub(home::keys::MENU, at as u64);
                self.out.push(if self.row.pointer {
                    Command::FocusQuiet(row)
                } else {
                    Command::Focus(row)
                });
            }
        } else if pressed == home::keys::ACT {
            let selected = self.selected();
            let restart = self.act() == Some(Act::Restart);
            self.core.spawn({
                let (core, inbox) = (self.core.clone(), self.inbox.clone());
                async move {
                    let (said, result) = if restart {
                        ("restart", core.restart_player(selected).await)
                    } else {
                        ("open", core.open_player(selected).await)
                    };
                    let name = display_name(selected);
                    let note = result.err().map(|error| {
                        if said == "restart" {
                            crate::words::not_restarted(name, &error)
                        } else {
                            crate::words::not_opened(name, &error)
                        }
                    });
                    inbox.post(crate::inbox::Msg::PlayerNote(note));
                }
            });
        } else if pressed == home::keys::CREATE && !busy {
            self.want_create();
        } else if pressed == home::keys::JOIN && !busy {
            let creating = self.starting == Some(Starting::Create);
            let waiting = self.connecting_since.is_some_and(|since| since.elapsed() >= WAIT);
            if creating && waiting {
                // The button reads Cancel while the Pod is awaited (`oncancel`).
                self.cancel_start();
            } else if !creating {
                self.want_join();
            }
        } else if pressed == home::keys::SETTINGS {
            self.open_settings("home");
        } else if pressed == home::keys::FRIENDS {
            self.open_friends();
        } else {
            for (index, player) in Player::ALL.iter().enumerate() {
                if pressed == sub(home::keys::MENU, index as u64) {
                    self.remember_player(*player);
                    self.menu_open = false;
                }
            }
        }
    }

    fn join_keys(&mut self, pressed: Key) {
        if pressed == name::keys::BACK {
            if self.connecting() || self.starting == Some(Starting::Join) {
                self.cancel_start();
            } else {
                self.screen = Screen::Home;
            }
        } else if pressed == name::keys::CANCEL {
            self.cancel_start();
        } else if pressed == name::keys::GO {
            self.try_join();
        } else if pressed == name::keys::REFRESH {
            self.load_listed();
        } else {
            let ids = self.gaps.listed_ids.clone();
            for (at, host) in ids.into_iter().enumerate() {
                if pressed == sub(name::keys::ASK, at as u64) {
                    self.ask_host(host);
                    return;
                }
            }
        }
    }

    fn try_join(&mut self) {
        let text = self.join_field.text.trim().to_owned();
        if !text.is_empty() && !self.closing && !self.abandoned && !self.connecting() {
            self.start(Some(text));
        }
    }

    fn intro_keys(&mut self, pressed: Key) {
        if self.intro.at == 0 && self.intro.reading.is_none() && self.installation_key(pressed) {
            return;
        }
        if pressed == intro::keys::NEXT {
            if self.intro.at + 1 < self.intro.pages {
                self.intro.at += 1;
            } else {
                self.intro_done();
            }
        } else if pressed == intro::keys::BACK {
            self.intro.at = self.intro.at.saturating_sub(1);
        } else if pressed == intro::keys::SKIP {
            self.intro_done();
        } else if pressed == intro::keys::LOCATE {
            self.intro_locate();
        } else if pressed == intro::keys::FRIENDS_YES || pressed == intro::keys::FRIENDS_NO {
            self.intro_friends(pressed == intro::keys::FRIENDS_YES);
        } else if pressed == intro::keys::USAGE {
            if let Some(on) = self.usage {
                self.intro_usage(!on);
            }
        } else if pressed == intro::keys::DISCORD {
            if self.discord.as_ref().is_some_and(|state| state.available) {
                let on = !self.store.flag(store::DISCORD, false);
                self.intro_discord(on);
            }
        } else if pressed == intro::keys::TERMS {
            self.gaps.intro_reading = Some(intro::Reading::Terms);
        } else if pressed == intro::keys::PRIVACY {
            self.gaps.intro_reading = Some(intro::Reading::Privacy);
        } else if pressed == intro::keys::READ_BACK {
            self.gaps.intro_reading = None;
        } else if self.picture_key(pressed) {
            // The picture page's choices are the ones of Settings (more_picture.rs).
        } else if pressed == intro::keys::ARTIST {
            let core = self.core.clone();
            self.core.spawn(async move {
                let _ = core.open_page("artist");
            });
        }
    }

    fn intro_done(&mut self) {
        self.store.set(store::INTRO_SEEN, store::INTRO_VERSION);
        self.intro_owed = store::Owed::None;
        self.intro = intro::Intro::first();
    }

    fn settings_keys(&mut self, pressed: Key) {
        if pressed == settings::keys::BACK || pressed == GEAR {
            self.close_settings();
        } else if pressed == settings::keys::SAVE {
            self.save_name();
        } else {
            if self.more_keys(pressed) {
                return;
            }
            for (index, pane) in Pane::ALL.iter().enumerate() {
                if pressed == sub(settings::keys::TAB, index as u64) {
                    self.switch_pane(*pane, false);
                    return;
                }
            }
            match self.settings_pane {
                Pane::Profile => {}
                Pane::Player => self.player_keys_in_settings(pressed),
                Pane::Sky => self.sky_keys(pressed),
                Pane::Friends => self.friends_keys(pressed),
                Pane::Privacy => self.privacy_keys(pressed),
                Pane::Updates => self.updates_keys(pressed),
                Pane::Help => self.help_keys(pressed),
            }
        }
    }

    /// Music player: choose, open, sign in and out, clear the matches.
    fn player_keys_in_settings(&mut self, pressed: Key) {
        for (at, player) in self.listed_players().into_iter().enumerate() {
            let at = at as u64;
            if pressed == sub(panes::keys::PLAYER, at) {
                let changed = self.picked != Some(player);
                self.remember_player(player);
                if changed {
                    self.felt_at("player", "Saved");
                }
                return;
            }
            if pressed == sub(panes::keys::OPEN, at) {
                self.open_player(player, false);
                return;
            }
        }
        for (at, account) in self.sign_ins().into_iter().enumerate() {
            if pressed == sub(panes::keys::SIGN, at as u64) {
                if account.waiting {
                    self.cancel_sign_in();
                } else if account.signed_in {
                    self.sign_out(account.player);
                } else {
                    self.sign_in(account.player);
                }
                return;
            }
        }
        if pressed == panes::keys::SPOTIFY_QUEUE {
            let on = !self.store.flag(store::SPOTIFY_QUEUE, false);
            self.store.set_flag(store::SPOTIFY_QUEUE, on);
            self.core.set_spotify_queue(on);
        } else if pressed == panes::keys::CLEAR {
            match self.core.clear_matches() {
                Ok(0) => self.say("No matches were saved."),
                Ok(_) => self.say("Matches cleared."),
                Err(reason) if reason == "in_pod" => {
                    self.say(
                        "Matches can't be cleared during a Pod. Leave the Pod, then clear them.",
                    );
                }
                Err(reason) => {
                    self.say(format!(
                        "Couldn't clear the matches ({reason}). Restart Orca and try again."
                    ));
                }
            }
        }
    }

    fn sky_keys(&mut self, pressed: Key) {
        if pressed == panes::keys::SKY_LIVE {
            let on = !self.store.flag(store::SKY_LIVE, false);
            self.set_sun(on);
        } else if pressed == panes::keys::SKY_LOCATE {
            self.locate();
        } else if pressed == panes::keys::COVER_LIGHT {
            let on = !self.store.flag(store::COVER_LIGHT, true);
            self.store.set_flag(store::COVER_LIGHT, on);
        }
    }

    fn privacy_keys(&mut self, pressed: Key) {
        if pressed == panes::keys::USAGE {
            if let Some(on) = self.usage {
                self.set_usage(!on);
                self.felt_at("privacy", "Saved");
            }
        } else if pressed == panes::keys::LYRICS {
            let on = !self.core.lyrics_state().on;
            self.spawn(move |core, _| {
                Box::pin(async move {
                    core.lyrics_set(on).await;
                })
            });
            self.felt_at("privacy", "Saved");
        } else if pressed == panes::keys::DISCORD
            && self.discord.as_ref().is_some_and(|state| state.available)
        {
            let on = !self.store.flag(store::DISCORD, false);
            self.set_discord(on);
            self.felt_at("privacy", "Saved");
        }
    }

    fn updates_keys(&mut self, pressed: Key) {
        if pressed == panes::keys::CHECK {
            if matches!(self.update, Update::Found { .. }) {
                if self.view.is_some() {
                    self.end_pod_for_update = true;
                } else {
                    self.install_update(false);
                }
            } else if self.update != Update::Checking {
                self.check_updates();
            }
        } else if pressed == panes::keys::AUTO_CHECKS {
            let on = !self.store.flag(store::UPDATE_CHECKS, true);
            self.store.set_flag(store::UPDATE_CHECKS, on);
            self.felt_at("updates", "Saved");
        } else if pressed == key("settings.shortcut")
            && let Some(on) = self.shortcut
        {
            self.more.shortcut_notice = None;
            self.set_shortcut(!on);
            self.felt_at("updates", "Saved");
        }
    }

    fn help_keys(&mut self, pressed: Key) {
        if pressed == panes::keys::COPY_EMAIL {
            self.out.push(Command::Copy(panes::words::SUPPORT_EMAIL.to_owned()));
            self.say("Copied");
        } else if pressed == panes::keys::SEND_LOGS {
            self.open_logs();
        } else if pressed == panes::keys::SPONSOR {
            let core = self.core.clone();
            self.core.spawn(async move {
                let _ = core.open_page("sponsor");
            });
        } else if pressed == panes::keys::SHOW_INTRO && self.view.is_none() {
            self.intro_owed = store::Owed::All;
            self.intro = intro::Intro::first();
            self.pod_settings = false;
            self.screen = Screen::Home;
        }
    }

    fn save_name(&mut self) {
        let value = self.settings_name.text.clone();
        if store::name_fits(&value) && value.trim() != self.name {
            self.renamed(&value);
        }
    }

    fn friends_keys(&mut self, pressed: Key) {
        if pressed == friends::keys::BACK {
            self.screen = Screen::Home;
        } else if pressed == friends::keys::SETTINGS {
            self.open_settings("friends");
        } else if pressed == friends::keys::REFRESH {
            self.load_friends();
        } else if pressed == friends::keys::MAKE_CODE {
            let (core, inbox) = (self.core.clone(), self.inbox.clone());
            self.core.spawn(async move {
                let made = core.friends_code().await.and_then(|code| {
                    serde_json::to_value(&code).map_err(|e| e.to_string()).and_then(|value| {
                        value["code"].as_str().map(str::to_owned).ok_or("no code".to_owned())
                    })
                });
                inbox.post(crate::inbox::Msg::Code(made));
            });
        } else if pressed == friends::keys::COPY_CODE {
            if let Some(code) = self.friends.code.clone() {
                self.out.push(Command::Copy(code));
                self.code_copied();
            }
        } else if pressed == friends::keys::ADD {
            self.friend_ask();
        } else {
            self.friends_row(pressed);
        }
    }

    fn ask_friend(&mut self) {
        let in_settings = self.screen == Screen::Settings || self.pod_settings;
        let field = if in_settings { &mut self.code_field } else { &mut self.friends_field };
        let code = clean_code(&field.text);
        if code.is_empty() {
            return;
        }
        *field = Field::new("");
        self.friend_call(move |core| {
            Box::pin(async move { core.friends_ask(Some(code), None).await.map(|_| ()) })
        });
    }

    fn friends_row(&mut self, pressed: Key) {
        for (at, id) in self.incoming_ids.clone().into_iter().enumerate() {
            let at = at as u64;
            if pressed == sub(friends::keys::ACCEPT, at) {
                self.friend_call(move |core| {
                    Box::pin(async move { core.friends_answer(id, true).await })
                });
                return;
            }
            if pressed == sub(friends::keys::DECLINE, at) {
                self.friend_call(move |core| {
                    Box::pin(async move { core.friends_answer(id, false).await })
                });
                return;
            }
        }
        for (at, id) in self.outgoing_ids.clone().into_iter().enumerate() {
            if pressed == sub(friends::keys::CANCEL, at as u64) {
                let name = self
                    .friends
                    .outgoing
                    .get(at)
                    .map(|person| person.name.clone())
                    .unwrap_or_default();
                self.cancel_request(id, name);
                return;
            }
        }
        for (at, id) in self.friend_ids.clone().into_iter().enumerate() {
            let at = at as u64;
            if pressed == sub(friends::keys::JOIN, at) {
                self.ask_host(id);
                return;
            }
            if pressed == sub(friends::keys::REMOVE, at) {
                let name = self
                    .friends
                    .friends
                    .get(at as usize)
                    .map(|friend| friend.person.name.clone())
                    .unwrap_or_default();
                self.removing = Some((id, name));
                return;
            }
        }
    }

    /// Asks the host of a listed Pod, or a friend's, to let this person in.
    fn ask_host(&mut self, host: String) {
        self.join_notice = None;
        if !store::name_fits(&self.name) {
            self.after = crate::shell::After::Join;
            self.screen = Screen::Name;
            return;
        }
        self.open_join();
        let (core, inbox) = (self.core.clone(), self.inbox.clone());
        let (player, name, hue) = (self.selected(), self.name.clone(), self.store.hue());
        self.starting = Some(Starting::Join);
        self.connecting_since = Some(Instant::now());
        self.open = true;
        self.turn += 1;
        let turn = self.turn;
        self.core.spawn(async move {
            let result = match core.listed_ask(host).await {
                Ok(invitation) => core.pod_join(player, name, hue, invitation).await,
                Err(error) => Err(orca_app::pod::StartFailure::Network { detail: error }),
            };
            inbox.post(crate::inbox::Msg::Started { turn, player, invitation: true, result });
        });
    }

    fn pod_keys(&mut self, pressed: Key) {
        let Some(view) = self.view.clone() else { return };
        // A press anywhere else closes the guest's menu, as a popover is light-dismissed.
        if self.row.open && !self.row_owns(pressed, &view) {
            self.row.close();
        }
        if pressed == GEAR {
            if self.pod_settings {
                self.close_settings();
            } else {
                self.open_settings("pod");
            }
            return;
        }
        if self.pod_settings {
            self.settings_keys(pressed);
            return;
        }
        // The faces that are not the player.
        if view.stage == "over" {
            if pressed == standby::keys::HOME || pressed == standby::keys::CANCEL {
                self.leave(Screen::Home, false);
            } else if pressed == standby::keys::JOIN {
                self.leave(Screen::Join, false);
            }
            return;
        }
        let hosting = view.role == "host";
        if !hosting && (view.stage == "connecting" || view.stage == "waiting") {
            if pressed == standby::keys::CANCEL || pressed == standby::keys::HOME {
                self.leave(Screen::Home, false);
            }
            return;
        }
        if pressed == people::INVITE || pressed == people::INVITE_SEAT {
            if !view.full() {
                self.face = Face::Invite;
            }
            return;
        }
        if hosting && self.face == Face::Invite {
            self.invite_keys(pressed, &view);
            return;
        }
        if self.people_keys(pressed, &view) {
            return;
        }
        if self.panel_keys(pressed, &view) {
            return;
        }
        self.player_keys(pressed, &view);
    }

    /// Closes the panel beside the stage and gives the focus back to the control that opens it
    /// (`closePanel` of Pod.svelte): the panel's own buttons leave with it. Quietly after a
    /// pointer press, with its ring after a key.
    fn close_panel(&mut self, opener: Key) {
        self.panel = None;
        self.out.push(if self.gaps.ring {
            Command::Focus(opener)
        } else {
            Command::FocusQuiet(opener)
        });
    }

    /// What stands beside the stage: opening and closing, and each panel's controls. Whether
    /// the press was one of theirs.
    fn panel_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        let toggle =
            |now: Option<Panel>, panel| if now == Some(panel) { None } else { Some(panel) };
        if pressed == voice::OPEN {
            self.panel = toggle(self.panel, Panel::Voice);
            self.watch_call();
            return true;
        }
        if self.panel == Some(Panel::Voice) && pressed == voice::CUE {
            self.call.toggle_cue();
            self.watch_call();
            return true;
        }
        if self.panel == Some(Panel::Voice)
            && let Some(mode) = voice::choice(pressed)
        {
            if view.stage == "open" && view.voices.is_some() {
                self.choose_voice(if voice::mine(view) == Some(mode) { "off" } else { mode });
            }
            return true;
        }
        if pressed == controls::SYNC {
            self.panel = toggle(self.panel, Panel::Sync);
            self.read_presets();
            return true;
        }
        if pressed == controls::CHAT {
            self.panel = toggle(self.panel, Panel::Chat);
            // The field takes the focus once the panel is there (`Chat.svelte`, `on`).
            if self.panel == Some(Panel::Chat) && view.chat_on {
                self.out.push(Command::Focus(chat::keys::FIELD));
            }
            return true;
        }
        if pressed == controls::LYRICS {
            // The button of a track with no lyrics is off: it says why in its tooltip.
            if self.core.lyrics_state().shown == orca_app::lyrics::Shown::NotFound {
                return true;
            }
            self.panel = toggle(self.panel, Panel::Lyrics);
            self.lyrics.closed();
            return true;
        }
        if pressed == lyrics_panel::keys::SWITCH {
            // The switch asks the library, which looks lyrics up only while it is on.
            let on = !self.core.lyrics_state().on;
            self.spawn(move |core, _| {
                Box::pin(async move {
                    core.lyrics_set(on).await;
                })
            });
            return true;
        }
        if pressed == controls::PHONE {
            self.panel = toggle(self.panel, Panel::Control);
            if self.panel == Some(Panel::Control) {
                self.phone_opened();
            }
            return true;
        }
        if pressed == queue::ADD || pressed == queue::ADD_TRACKS {
            self.open_add();
            return true;
        }
        if pressed == chat::keys::SEND && self.panel == Some(Panel::Chat) {
            self.send_chat();
            return true;
        }
        if pressed == add::keys::BACK
            || pressed == voice::BACK
            || pressed == sync_panel::keys::BACK
            || pressed == chat::keys::BACK
            || pressed == lyrics_panel::keys::BACK
            || pressed == orca_interface::screens::pod::phone::keys::BACK
        {
            // The way back of an add panel with a list open in place closes the list first.
            if pressed == add::keys::BACK && self.back_from_open() {
                return true;
            }
            let opener = match self.panel {
                Some(Panel::Voice) => voice::OPEN,
                Some(Panel::Sync) => controls::SYNC,
                Some(Panel::Chat) => controls::CHAT,
                Some(Panel::Control) => controls::PHONE,
                Some(Panel::Lyrics) => controls::LYRICS,
                _ => queue::ADD,
            };
            self.close_panel(opener);
            return true;
        }
        match self.panel {
            Some(Panel::Add) => {
                if pressed == add::keys::SEARCH {
                    self.add_tab = Tab::Search;
                    self.out.push(Command::Focus(add::keys::FIELD));
                    return true;
                }
                return self.row_keys(pressed, view);
            }
            Some(Panel::Sync) => return self.sync_keys(pressed, view),
            Some(Panel::Control) => return self.phone_keys(pressed),
            _ => {}
        }
        false
    }

    /// The sync panel's presets and buttons.
    fn current_tuning(&self) -> Tuning {
        self.draft
            .map(|(tuning, _)| tuning)
            .or_else(|| self.telemetry.as_ref().and_then(|t| t.tuning))
            .unwrap_or_default()
    }

    fn set_tuning(&mut self, tuning: Tuning, commit: bool) {
        let tuning = tuning.clamped();
        self.draft = Some((tuning, Instant::now() + SETTLE));
        if commit {
            self.send_sync(orca_engine::Command::Tuning { tuning });
        }
    }

    pub(crate) fn sync_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        let presets = self.core.sync_presets();
        let sets = [presets.balanced, presets.precision, presets.smooth];
        for (at, preset) in sets.iter().enumerate() {
            if pressed == sub(sync_panel::keys::PRESET, at as u64) {
                // A preset leaves the shift the person set by hand alone.
                let offset_ms = self.current_tuning().offset_ms;
                self.set_tuning(Tuning { offset_ms, ..*preset }, true);
                return true;
            }
        }
        if pressed == sync_panel::keys::RESTORE {
            self.set_tuning(presets.balanced, true);
        } else if pressed == sync_panel::keys::RESYNC {
            self.send_sync(orca_engine::Command::Resync);
        } else if pressed == sync_panel::keys::RESET_CLOCK {
            self.send(serde_json::json!({"do": "reset_clock"}));
        } else if pressed == sync_panel::keys::FOLLOW {
            let following = view.player.follow != "independent";
            self.send(serde_json::json!({"do": "follow", "on": !following}));
        } else if pressed == sync_panel::keys::EXPORT {
            let report = self.diagnostics(view);
            self.out.push(Command::Copy(serde_json::to_string_pretty(&report).unwrap_or_default()));
            self.say("Copied to the clipboard");
        } else {
            return false;
        }
        true
    }

    /// The measurements without anything that names a person, a track or a Pod
    /// (SyncPanel.svelte, `exportDiagnostics`).
    fn diagnostics(&self, view: &PodView) -> serde_json::Value {
        let other = view.host.iter().chain(view.guests.iter()).find(|person| person.id != view.you);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        serde_json::json!({
            "app": "Orca",
            "exported_at": iso_text(now),
            "role": view.role,
            "stage": view.stage,
            "telemetry": self.telemetry_json,
            "player": {
                "provider": view.player.provider,
                "state": view.player.state,
                "caps": view.player.caps,
                "follow": view.player.follow,
                "preview": view.player.preview,
                "parked": view.player.parked,
            },
            "other_side": other.map(|p| serde_json::json!({
                "provider": p.provider, "presence": p.presence
            })),
            "playback": {
                "state": view.playback.timeline.state,
                "readiness": view.playback.readiness,
                "failure": view.playback.failure,
            },
            "queue": {
                "rev": view.queue.rev,
                "repeat": view.queue.repeat,
                "upcoming": view.queue.upcoming.len(),
            },
        })
    }

    /// A slider was pressed, moved over or let go: what the Svelte `Slider` hands its page
    /// through `oninput` while the knob is in the hand and `onchange` once it is let go.
    /// The rows to come as the window shows them: the host's with the moves asked for on top.
    fn shown_upcoming(&self) -> Vec<Item> {
        let Some(view) = &self.view else { return Vec::new() };
        crate::reorder::replay(&view.queue.upcoming, &self.moves)
            .unwrap_or_else(|| view.queue.upcoming.clone())
    }

    /// Reads the host's queue for what a screen reader is to be told of it.
    fn watch_queue(&mut self, now: Instant) {
        match &self.view {
            Some(view) => self.news.observe(view, &self.moves, now),
            None => self.news = crate::queue_news::Watch::default(),
        }
    }

    /// Says something about the queue to a screen reader.
    fn say_queue(&mut self, text: String) {
        self.news.say(text);
    }

    /// Moves the answered ones out once the host's list shows them or a moment has passed, and
    /// ends a carry that a lock has come over (the footer says why).
    fn settle_moves(&mut self, now: Instant) {
        if let Some(view) = &self.view {
            let upcoming = &view.queue.upcoming;
            self.moves.retain(|each| match each.answered {
                Some(at) => {
                    now.duration_since(at) < crate::reorder::SETTLE
                        && !crate::reorder::shown(upcoming, each)
                }
                None => true,
            });
            if self.carry.is_some() && queue_off(view).is_some() {
                self.carry = None;
            }
        } else {
            self.moves.clear();
            self.carry = None;
        }
    }

    /// A grip was pressed, moved over or let go (`pod/Queue.svelte`, `grab`, `carry`,
    /// `dropped`). `rect` is the grip's reach, which is as high as its row.
    pub(crate) fn carried(
        &mut self,
        key: Key,
        at: orca_ui::sk::Point,
        rect: orca_ui::sk::Rect,
        scroll: f32,
        phase: Carrying,
    ) {
        if phase == Carrying::Cancelled {
            // Escape: the row goes back where it was, and the reader is told.
            if self.carry.take().is_some() {
                self.say_queue(orca_interface::screens::pod::words::MOVE_CANCELLED.to_owned());
            }
            return;
        }
        let rows = self.shown_upcoming();
        let Some(view) = self.view.clone() else { return };
        if queue_off(&view).is_some() {
            self.carry = None;
            return;
        }
        if phase == Carrying::Taken {
            let Some(from) = (0..rows.len()).find(|index| sub(queue::GRIP, *index as u64) == key)
            else {
                return;
            };
            // Where the first row to come would stand with the list at its top: the list may be
            // scrolled when the row is taken, and is moved along while it is carried.
            self.carry = Some(crate::reorder::Carried {
                base: rect.top - from as f32 * lane::ROW + scroll,
                grip: at.y - rect.top,
                held: Held { id: rows[from].id.clone(), to: from, dy: 0.0 },
            });
        }
        let Some(carried) = &mut self.carry else { return };
        // Where the row is in the list now, whatever was added or removed above it.
        let Some(from) = rows.iter().position(|row| row.id == carried.held.id) else {
            self.carry = None;
            return;
        };
        let top = lane::first_top(carried.base, scroll);
        carried.held.to = lane::gap_at(at.y - top, rows.len());
        carried.held.dy = at.y - carried.grip - (top + from as f32 * lane::ROW);
        if phase != Carrying::Dropped {
            return;
        }
        let (id, to) = (carried.held.id.clone(), carried.held.to);
        self.carry = None;
        let index = lane::landing(from, to);
        if index == from {
            return;
        }
        self.ask_move(&rows, &id, index);
    }

    /// Asks the Pod to put a row at a place among the others, and shows it there until the Pod
    /// has answered (`pod/Queue.svelte`, `moveTo`).
    fn ask_move(&mut self, rows: &[Item], id: &str, index: usize) {
        let id = id.to_owned();
        self.news.moved(&id);
        let place = crate::reorder::Place::at(rows, &id, index);
        self.moves_asked += 1;
        let asked = self.moves_asked;
        self.moves.push(crate::reorder::Move {
            key: asked,
            item: id.clone(),
            place: place.clone(),
            answered: None,
            asked: Instant::now(),
            remove: false,
        });
        let command = serde_json::json!({"do": "move", "item": id, "place": place.json()});
        let Ok(command) = serde_json::from_value::<orca_engine::Command>(command) else {
            self.moves.retain(|each| each.key != asked);
            return;
        };
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = core.pod_command(command).await;
                if let Err(refusal) = &result {
                    let said = serde_json::to_value(refusal).unwrap_or(serde_json::Value::Null);
                    inbox.post(crate::inbox::Msg::Declined(turn, said));
                }
                inbox.post(crate::inbox::Msg::Moved { key: asked, ok: result.is_ok() });
            })
        });
    }

    /// Asks the Pod to remove a row. The row stays where it is until the Pod has said so, and
    /// steps back if that takes longer than a moment (`pod/Queue.svelte`, `intend`).
    fn ask_remove(&mut self, id: &str) {
        let Ok(command) = serde_json::from_value::<orca_engine::Command>(
            serde_json::json!({"do": "remove", "item": id}),
        ) else {
            return;
        };
        self.moves_asked += 1;
        let asked = self.moves_asked;
        self.moves.push(crate::reorder::Move {
            key: asked,
            item: id.to_owned(),
            place: crate::reorder::Place::End,
            answered: None,
            asked: Instant::now(),
            remove: true,
        });
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = core.pod_command(command).await;
                if let Err(refusal) = &result {
                    let said = serde_json::to_value(refusal).unwrap_or(serde_json::Value::Null);
                    inbox.post(crate::inbox::Msg::Declined(turn, said));
                }
                inbox.post(crate::inbox::Msg::Moved { key: asked, ok: result.is_ok() });
            })
        });
    }

    pub(crate) fn slide_to(&mut self, key: Key, at: f32, last: bool) {
        let now = Instant::now();
        let Some(view) = self.view.clone() else { return };
        if key == controls::POSITION {
            // pod/Controls.svelte: the knob is shown where it is held; the seek is asked once,
            // at the release, and the knob stays there until the Pod has followed or 1.5 s.
            let length = view.playback.duration_ms.max(1);
            let ms = (f64::from(at) * length as f64).round() as u64;
            self.scrub = Some(crate::shell::Scrub {
                ms,
                until: now + SCRUB_FOR,
                generation: view.playback.timeline.generation,
            });
            if last {
                self.send(serde_json::json!({"do": "seek", "position_ms": ms}));
            }
        } else if key == controls::VOLUME {
            // One request in 80 ms while the knob moves, and always the last.
            let level = (at * 100.0).round() / 100.0;
            let reported = self.level.map_or(view.player.volume, |held| held.reported);
            self.level = Some(crate::shell::Level { level, until: now + SCRUB_FOR, reported });
            if last || now.duration_since(self.volume_sent) >= VOLUME_EVERY {
                self.volume_sent = now;
                self.send(serde_json::json!({"do": "volume", "level": level}));
            }
        } else if let Some(presets) = self.presets {
            let Some((_, limit)) = self.sync_slider(key, presets.limits) else { return };
            if !at.is_finite() || limit.step <= 0.0 {
                return;
            }
            let steps = (f64::from(at) * (limit.most - limit.least) / limit.step).round();
            let value = (limit.least + steps * limit.step).clamp(limit.least, limit.most);
            let mut next = self.current_tuning();
            if key == sync_panel::keys::THRESHOLD {
                next.threshold_ms = value as u32;
            } else if key == sync_panel::keys::INTERVAL {
                next.cooldown_ms = value as u32;
            } else {
                next.offset_ms = value as i32;
            }
            self.set_tuning(next, last);
        }
    }

    fn sync_slider(
        &self,
        key: Key,
        limits: sync_panel::Limits,
    ) -> Option<(f64, sync_panel::Limit)> {
        let tuning = self.current_tuning();
        if key == sync_panel::keys::THRESHOLD {
            Some((f64::from(tuning.threshold_ms), limits.threshold_ms))
        } else if key == sync_panel::keys::INTERVAL {
            Some((f64::from(tuning.cooldown_ms), limits.cooldown_ms))
        } else if key == sync_panel::keys::OFFSET {
            Some((f64::from(tuning.offset_ms), limits.offset_ms))
        } else {
            None
        }
    }

    /// The keys of a range control on the seek and volume sliders (`Slider.svelte`): arrows by
    /// the step, Page Up and Page Down by a tenth of the range, Home and End to its ends. The
    /// seek is asked at once, the volume sent at once.
    fn slider_key(&mut self, event: &Event, frame: &Frame) -> bool {
        let Event::Key { key: Pressed::Named(named), mods, .. } = event else { return false };
        if mods.ctrl || mods.alt || mods.shift {
            return false;
        }
        let Some(focused) = frame.focused else { return false };
        let Some(view) = self.view.clone() else { return false };
        let (value, least, most, step) = if focused == controls::POSITION {
            let at = self.scrub.map_or_else(
                || {
                    orca_interface::screens::pod::words::position_after(
                        &view,
                        self.view_at.elapsed().as_millis() as u64,
                    )
                },
                |held| held.ms,
            );
            (at as f64, 0.0, view.playback.duration_ms.max(1) as f64, 1000.0)
        } else if focused == controls::VOLUME {
            // Without a reported volume the slider is off and takes no key.
            let Some(reported) = view.player.volume else { return false };
            (self.level.map_or(reported, |held| f64::from(held.level)), 0.0, 1.0, 0.01)
        } else {
            return false;
        };
        let Some(next) = ranged(*named, value, least, most, step) else { return false };
        self.slide_to(focused, ((next - least) / (most - least)) as f32, true);
        true
    }

    /// The arrow keys on a focused slider of the sync panel move it by its step.
    fn slide(&mut self, event: &Event, frame: &Frame) -> bool {
        let Event::Key { key: Pressed::Named(named), .. } = event else { return false };
        if self.panel != Some(Panel::Sync) {
            return false;
        }
        let Some(focused) = frame.focused else { return false };
        self.sync_slider_key(focused, *named)
    }

    pub(crate) fn sync_slider_key(&mut self, focused: Key, named: NamedKey) -> bool {
        let Some(presets) = self.presets else { return false };
        let Some((value, limit)) = self.sync_slider(focused, presets.limits) else { return false };
        let Some(next) = ranged(named, value, limit.least, limit.most, limit.step) else {
            return false;
        };
        self.slide_to(focused, ((next - limit.least) / (limit.most - limit.least)) as f32, true);
        true
    }

    fn invite_keys(&mut self, pressed: Key, view: &PodView) {
        let link = view.invitation.as_ref().and_then(|invitation| invitation.link.clone());
        let code = view.invitation.as_ref().and_then(|invitation| invitation.code.clone());
        if pressed == invite::keys::END {
            self.leave(Screen::Home, false);
        } else if pressed == invite::keys::QUEUE {
            self.face = Face::Player;
        } else if pressed == invite::keys::ADMIT {
            self.gaps.admitted = Some((view.clone(), Instant::now()));
            self.send(serde_json::json!({"do": "answer", "admit": true}));
        } else if pressed == invite::keys::DECLINE {
            self.send(serde_json::json!({"do": "answer", "admit": false}));
        } else if pressed == invite::keys::ASK_FIRST {
            self.send(serde_json::json!({"do": "confirm_everyone", "on": !view.confirm_everyone}));
        } else if pressed == invite::keys::NEW_LINK {
            self.send(serde_json::json!({"do": "new_link"}));
        } else if pressed == invite::keys::NEW_CODE {
            self.send(serde_json::json!({"do": "new_code"}));
        } else if pressed == invite::keys::COPY_CODE {
            if let Some(code) = code {
                self.out.push(Command::Copy(code));
                self.say("Copied");
            }
        } else if pressed == invite::keys::COPY_LINK
            && let Some(link) = link
        {
            // The short link is made first; the long one is copied if it cannot be made.
            let long = crate::invite_link::https_form(&link);
            let (core, inbox) = (self.core.clone(), self.inbox.clone());
            self.core.spawn(async move {
                let text = core.link_shorten(&link).await.unwrap_or(long);
                inbox.post(crate::inbox::Msg::Copy(text));
            });
        }
    }

    /// The buttons of a queue row and the form for a link (`pod/Queue.svelte`). Whether the press
    /// was one of theirs.
    fn queue_keys(&mut self, pressed: Key, view: &PodView) -> bool {
        if pressed == queue::LINK_GO {
            self.attach_link(view);
            return true;
        }
        if pressed == queue::LINK_CANCEL {
            self.attaching = None;
            return true;
        }
        let rows = self.shown_upcoming();
        for (at, item) in rows.iter().enumerate() {
            if pressed == sub(queue::TOP, at as u64) {
                self.ask_move(&rows, &item.id, 0);
                return true;
            }
            if pressed == sub(queue::REMOVE, at as u64) {
                self.ask_remove(&item.id);
                return true;
            }
            if pressed == sub(queue::WORD, at as u64) {
                self.row_word(item, view);
                return true;
            }
        }
        if pressed == sub(queue::WORD, u64::MAX)
            && let Some(item) = &view.queue.current
        {
            self.row_word(item, view);
            return true;
        }
        false
    }

    /// The word button of a row: use the other recording, or open the form for a link.
    fn row_word(&mut self, item: &Item, view: &PodView) {
        match lane::word_of(view, item) {
            Some(lane::Word::UseIt) => {
                self.send(serde_json::json!({"do": "accept_alternative", "item": item.id}));
            }
            Some(lane::Word::PasteLink) => {
                self.attaching = Some(crate::reorder::Attach::new(&item.id));
                self.out.push(Command::Focus(queue::LINK));
            }
            None => {}
        }
    }

    /// Reads the link that was typed and gives the track to the row (`pod/Queue.svelte`,
    /// `attach`): a link of another service is refused here, the Pod's refusal and the
    /// catalog's failure are said under the field, and the form closes when the Pod agrees.
    fn attach_link(&mut self, view: &PodView) {
        let Some(attach) = &mut self.attaching else { return };
        let text = attach.field.borrow().text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        attach.notice = None;
        let item = attach.item.clone();
        let provider = view.player.provider.clone();
        let service = orca_interface::screens::pod::words::service(&provider).to_owned();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = match core.track_link(&text).await {
                    Err(failure) => Err(crate::finds::find_failure(&failure, Some(&service))),
                    Ok(linked) => {
                        let theirs = serde_json::to_value(linked.link.provider).ok();
                        if theirs.as_ref().and_then(|value| value.as_str()) != Some(&provider) {
                            Err(crate::words::refusal(
                                &serde_json::json!({"kind": "wrong_service"}),
                            ))
                        } else {
                            let command = serde_json::json!({
                                "do": "attach",
                                "item": item,
                                "link": serde_json::to_value(&linked.link).unwrap_or_default(),
                            });
                            match serde_json::from_value::<orca_engine::Command>(command) {
                                Err(_) => Err("The request wasn't valid.".to_owned()),
                                Ok(command) => core.pod_command(command).await.map_err(|refusal| {
                                    let said = serde_json::to_value(&refusal).unwrap_or_default();
                                    crate::words::refusal(&said)
                                }),
                            }
                        }
                    }
                };
                inbox.post(crate::inbox::Msg::Attached { item, result });
            })
        });
    }

    /// Delete removes the focused row and Alt with an arrow moves it one place
    /// (`pod/Queue.svelte`, `keyed`). Whether the key was a row's.
    fn row_key(
        &mut self,
        named: NamedKey,
        mods: orca_ui::window::Mods,
        focused: Option<Key>,
    ) -> bool {
        let Some(focused) = focused else { return false };
        let Some(view) = self.view.clone() else { return false };
        if !self.in_pod_screen() || self.panel.is_some() || queue_off(&view).is_some() {
            return false;
        }
        let rows = self.shown_upcoming();
        let Some(at) = (0..rows.len()).find(|at| sub(queue::ROW, *at as u64) == focused) else {
            return false;
        };
        match named {
            NamedKey::Delete => self.ask_remove(&rows[at].id),
            NamedKey::ArrowUp | NamedKey::ArrowDown if mods.alt => {
                let to = if named == NamedKey::ArrowUp { at.checked_sub(1) } else { Some(at + 1) };
                if let Some(to) = to.filter(|to| *to < rows.len()) {
                    // The focus follows the row to its new place.
                    self.out.push(Command::Focus(sub(queue::ROW, to as u64)));
                    self.ask_move(&rows, &rows[at].id, to);
                }
            }
            _ => return false,
        }
        true
    }

    fn player_keys(&mut self, pressed: Key, view: &PodView) {
        if self.queue_keys(pressed, view) {
            return;
        }
        let going = matches!(view.playback.timeline.state.as_str(), "playing" | "preparing");
        if pressed == controls::PREVIOUS {
            self.send(serde_json::json!({"do": "previous"}));
        } else if pressed == controls::NEXT {
            self.send(serde_json::json!({"do": "next"}));
        } else if pressed == controls::PLAY {
            self.send(serde_json::json!({"do": if going { "pause" } else { "play" }}));
        } else if pressed == controls::MUTE {
            self.send(serde_json::json!({"do": "mute", "muted": !view.player.muted}));
        } else if pressed == controls::QUEUE {
            self.queue_shown = !self.queue_shown;
            self.store.set_flag(store::QUEUE_HIDDEN, !self.queue_shown);
        } else if pressed == stage::HEART {
            self.toggle_heart();
        } else if pressed == stage::OPEN_PLAYER {
            if let Some(player) = self.pod_player() {
                self.open_player(player, false);
            }
        } else if pressed == stage::FOLLOW {
            self.send(serde_json::json!({"do": "follow", "on": true}));
        } else if pressed == stage::RESYNC {
            self.send_sync(orca_engine::Command::Resync);
        } else if pressed == controls::COMPACT {
            self.compact(true);
        } else if pressed == queue::CLEAR {
            // One button for both words: it asks, and when asked it takes the question back.
            self.clearing = !self.clearing;
        } else if pressed == queue::CLEAR_GO {
            self.clearing = false;
            if queue_off(view).is_none() {
                self.news.cleared(Instant::now());
                self.send(serde_json::json!({"do": "clear"}));
            }
        } else if pressed == queue::SHUFFLE {
            self.news.shuffled(Instant::now());
            self.send(serde_json::json!({"do": "shuffle"}));
        } else if pressed == queue::BALANCE {
            // Off, with its reason in the tooltip, when locked, alone or balanced already: no
            // request goes out, and the host is asked only when there is something to do.
            if balance_off(view).is_none() {
                self.news.balanced(Instant::now());
                self.send(serde_json::json!({"do": "balance"}));
            }
        } else if pressed == queue::REPEAT {
            let next = match view.queue.repeat.as_str() {
                "off" => "queue",
                "queue" => "track",
                _ => "off",
            };
            self.send(serde_json::json!({"do": "repeat", "mode": next}));
        } else {
            // A row plays now (`jump`): not the one that plays, and not while playback is locked.
            if jump_off(view).is_none() {
                for (at, item) in self.shown_upcoming().iter().enumerate() {
                    if pressed == sub(queue::ROW, at as u64) {
                        self.send(serde_json::json!({"do": "jump", "item": item.id}));
                    }
                }
            }
            let reactions = ["love", "fire", "laugh", "wow"];
            for (at, reaction) in reactions.iter().enumerate() {
                if pressed == sub(stage::REACTION, at as u64)
                    && let Some(item) = &view.queue.current
                {
                    let mine =
                        item.reactions.iter().any(|r| r.reaction == *reaction && r.who == view.you);
                    self.react(
                        at,
                        serde_json::json!({
                            "do": "react", "item": item.id, "reaction": reaction, "on": !mine
                        }),
                    );
                }
            }
        }
    }

    pub(crate) fn compact_keys(&mut self, pressed: Key) {
        let Some(view) = self.view.clone() else { return };
        let going = matches!(view.playback.timeline.state.as_str(), "playing" | "preparing");
        if pressed == compact_screen::keys::PREVIOUS {
            self.send(serde_json::json!({"do": "previous"}));
        } else if pressed == compact_screen::keys::NEXT {
            self.send(serde_json::json!({"do": "next"}));
        } else if pressed == compact_screen::keys::PLAY {
            self.send(serde_json::json!({"do": if going { "pause" } else { "play" }}));
        } else if pressed == compact_screen::keys::PIN {
            self.keep_on_top(!self.compact_on_top);
        } else if pressed == compact_screen::keys::FULL {
            self.compact(false);
        } else if pressed == compact_screen::keys::CLOSE {
            self.close_requested();
        } else if pressed == compact_screen::keys::ADMIT {
            self.send(serde_json::json!({"do": "answer", "admit": true}));
        } else if pressed == compact_screen::keys::DECLINE {
            self.send(serde_json::json!({"do": "answer", "admit": false}));
        } else if pressed == compact_screen::keys::OFFER_ACCEPT {
            self.row.accepting = true;
            self.send(serde_json::json!({"do": "answer_offer", "accept": true}));
        } else if pressed == compact_screen::keys::OFFER_DECLINE {
            self.row.accepting = false;
            self.send(serde_json::json!({"do": "answer_offer", "accept": false}));
        } else if pressed == compact_screen::keys::HOME {
            self.leave(crate::shell::Screen::Home, false);
        }
    }

    /// Gives a typing event to the field that is on show, and says what came of it.
    fn typing(&mut self, event: &Event, frame: &mut Frame) -> bool {
        if self.overlay() == Some(Overlay::Logs) {
            return self.type_logs(event, frame);
        }
        match self.overlay() {
            Some(Overlay::Crash) if self.gaps.typed.sent.is_none() => {
                let typed = &mut self.gaps.typed;
                let a = typed.note.event(report::keys::NOTE, event, frame, false);
                let b = typed.reply.event(report::keys::REPLY, event, frame, false);
                return a.taken || b.taken;
            }
            Some(_) => return false,
            None => {}
        }
        if self.in_pod_screen() {
            if self.pod_settings {
                return self.type_settings(event, frame);
            }
            return self.type_panel(event, frame);
        }
        if self.show_intro() {
            return false;
        }
        match self.screen {
            Screen::Name if !self.connecting() => {
                let out = self.name_field.event(name::keys::FIELD, event, frame, false);
                if out.submit && store::name_fits(&self.name_field.text) {
                    let value = self.name_field.text.clone();
                    self.named(&value);
                }
                out.taken
            }
            Screen::Join | Screen::Home if self.screen == Screen::Join || self.connecting() => {
                let out = self.join_field.event(name::keys::FIELD, event, frame, false);
                if out.submit {
                    self.try_join();
                }
                out.taken
            }
            Screen::Settings => self.type_settings(event, frame),
            Screen::Friends => {
                let out = self.friends_field.event(friends::keys::FIELD, event, frame, false);
                if out.submit {
                    self.friend_ask();
                }
                out.taken
            }
            _ => false,
        }
    }

    /// The fields of the panel beside the stage.
    fn type_panel(&mut self, event: &Event, frame: &mut Frame) -> bool {
        if self.panel.is_none()
            && let Some(attach) = &self.attaching
        {
            let out = attach.field.borrow_mut().event(queue::LINK, event, frame, false);
            if out.submit
                && let Some(view) = self.view.clone()
            {
                self.attach_link(&view);
            }
            return out.taken;
        }
        match self.panel {
            Some(Panel::Add) => {
                let a = if self.add_tab == Tab::Library {
                    let outcome = self.stock.filter.event(add::keys::FILTER, event, frame, false);
                    if outcome.changed {
                        self.filter_playlists();
                    }
                    outcome
                } else {
                    let outcome = self.add_search.event(add::keys::FIELD, event, frame, false);
                    // A catalog reply can reach the inbox before the next frame.
                    if outcome.changed {
                        self.finds.watch(&self.add_search.text, Instant::now());
                    }
                    outcome
                };
                let b = self.add_note.event(add::keys::NOTE, event, frame, false);
                a.taken || b.taken
            }
            Some(Panel::Chat) => {
                let out = self.chat_field.event(chat::keys::FIELD, event, frame, false);
                if out.submit {
                    self.send_chat();
                }
                out.taken
            }
            Some(Panel::Sync) => self.slide(event, frame),
            Some(Panel::Control) => self.phone_event(event, frame),
            _ => false,
        }
    }

    /// The chat field was submitted or Send was pressed (pod/Chat.svelte, `send`): the line
    /// goes, and stays in the field until the Pod has taken it.
    fn send_chat(&mut self) {
        let on = self.view.as_ref().is_some_and(|view| view.chat_on);
        let Some(said) = self.gaps.chat.begin(&self.chat_field.text, on) else { return };
        let Ok(command) = serde_json::from_value::<orca_engine::Command>(
            serde_json::json!({"do": "chat", "text": said}),
        ) else {
            self.gaps.chat.done(false, &self.chat_field.text);
            return;
        };
        let turn = self.turn;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = core.pod_command(command).await;
                if let Err(refusal) = &result {
                    let said = serde_json::to_value(refusal).unwrap_or(serde_json::Value::Null);
                    inbox.post(crate::inbox::Msg::Declined(turn, said));
                }
                inbox.post(crate::inbox::Msg::ChatDone { turn, ok: result.is_ok() });
            })
        });
    }

    fn type_settings(&mut self, event: &Event, frame: &mut Frame) -> bool {
        if self.settings_pane == Pane::Friends {
            let out = self.code_field.event(friends::keys::FIELD, event, frame, false);
            if out.submit {
                self.ask_friend();
            }
            return out.taken;
        }
        if self.settings_pane == Pane::Sky && self.store.flag(store::SKY_LIVE, false) {
            let lat = self.more.beyond.sky.lat.event(panes::keys::SKY_LAT, event, frame, false);
            let lon = self.more.beyond.sky.lon.event(panes::keys::SKY_LON, event, frame, false);
            if lat.submit || lon.submit {
                self.place_enter();
            }
            return lat.taken || lon.taken;
        }
        if self.settings_pane == Pane::Profile {
            let url = self.more.beyond.liminal_url.event(
                orca_interface::screens::settings::liminal::keys::URL,
                event,
                frame,
                false,
            );
            if url.submit {
                self.liminal_enter();
            }
            if url.taken {
                return true;
            }
        }
        let out = self.settings_name.event(settings::keys::NAME, event, frame, false);
        if out.submit {
            self.save_name();
        }
        out.taken
    }
}

/// A Pod in the two states it is first drawn in, for warming the card (`Shell::warm`).
const WARM_PLAYING: &str = include_str!("../../desktop/fixtures/pod/playing.json");
const WARM_WAITING: &str = include_str!("../../desktop/fixtures/pod/host-waiting.json");

/// How long a page of the intro takes to arrive: the longest stagger and the spring.
const INTRO_MS: f64 = 1200.0;

/// Which screen is on show, for the crossing of one with the next (`screenKey` of App.svelte,
/// with Settings in a Pod and out of it as one).
mod ids {
    pub const SETTINGS: u64 = 1;
    pub const POD: u64 = 2;
    pub const INVITE: u64 = 3;
    pub const STANDBY: u64 = 4;
    pub const INTRO: u64 = 5;
    pub const NAME: u64 = 6;
    pub const JOIN: u64 = 7;
    pub const FRIENDS: u64 = 8;
    pub const HOME: u64 = 9;
}

impl App for Shell {
    fn dismissable(&self) -> bool {
        self.row.open || self.menu_open || self.gaps.dial.open
    }

    fn view(&mut self, frame: &mut Frame) -> Node {
        self.gaps.reduced = frame.tweens.reduced;
        self.tick();
        self.watch_call();
        self.more_frame(frame);
        let node = self.build(frame);
        self.wake(frame);
        self.flush(frame);
        if !self.marks_page {
            self.marks_page = true;
            self.core.advance(orca_app::startup::Stage::Page);
        }
        node
    }

    fn event(&mut self, event: Event, frame: &mut Frame) {
        self.gaps.reduced = frame.tweens.reduced;
        self.gaps.ring = frame.focus_visible;
        match &event {
            Event::Woken => {
                self.drain();
                self.apply_tray();
            }
            Event::Seen(seen) => {
                self.seen = *seen;
                self.looker.show(*seen);
            }
            Event::CopyFailed => self.code_not_copied(),
            Event::CloseRequested => self.close_requested(),
            Event::Key { key: Pressed::Named(NamedKey::Escape), .. } => {
                if let Some(Overlay::Question(_)) = self.overlay() {
                    self.activate(asks::CANCEL);
                } else if let Some(Overlay::Logs) = self.overlay() {
                    self.logs_escape();
                } else if self.panel == Some(Panel::Add) && self.stock.menu.take().is_some() {
                    // An open menu of playlists closes first, as a popover does.
                } else if self.panel == Some(Panel::Add)
                    && self.add_tab == Tab::Search
                    && self.stock.open.is_none()
                    && frame.focused == Some(add::keys::FIELD)
                {
                    // Escape in the search field closes the panel.
                    self.close_panel(queue::ADD);
                } else if self.panel == Some(Panel::Chat)
                    && frame.focused == Some(chat::keys::FIELD)
                    && self.chat_field.text.is_empty()
                {
                    // Escape in an empty chat field closes the panel (`Chat.svelte`).
                    self.close_panel(controls::CHAT);
                } else if self.panel == Some(Panel::Voice) {
                    self.close_panel(voice::OPEN);
                } else if self.panel == Some(Panel::Lyrics) {
                    // Escape closes the lyrics panel from anywhere in it.
                    self.close_panel(controls::LYRICS);
                } else if self.row.open || self.menu_open {
                    self.row.close();
                    self.menu_open = false;
                }
            }
            Event::PointerDown(pressed) => {
                if self.panel == Some(Panel::Add) {
                    self.dismiss_menu(*pressed);
                }
            }
            Event::Key { key, .. } if self.menu_arrow_now(key, frame.focused) => {}
            Event::Key { key, .. } if self.home_arrow(key, frame.focused) => {}
            Event::Key { key, .. } if self.settings_arrow(key, frame.focused) => {}
            Event::Away => {
                self.row.close();
                self.menu_open = false;
                // The sun dial's panel is a popover too: a press on bare ground shuts it.
                if self.gaps.dial.open {
                    self.dial_show(false, frame.tweens.reduced);
                }
            }
            Event::Compacted => self.switching = None,
            Event::CompactFailed { what, why } => self.compact_failed(*what, why),
            Event::Activate(pressed) => {
                // A press of the pointer, or a key on a control the keyboard had reached.
                self.row.pointer = !frame.focus_visible;
                self.activate(*pressed)
            }
            // A click on a row does nothing; a double click plays it, as Enter does.
            Event::Double(pressed) => self.activate(*pressed),
            Event::Slide { key, at, last } => self.slide_to(*key, *at, *last),
            Event::Carry { key, at, rect, scroll, phase } => {
                let reduced = frame.tweens.reduced;
                if !self.dial_carried(*key, *at, *rect, *phase, reduced) {
                    self.carried(*key, *at, *rect, *scroll, *phase);
                }
            }
            // A code the window could not copy stands selected: Ctrl+C copies it by hand.
            Event::Key { key: Pressed::Character(letter), mods, .. }
                if mods.ctrl
                    && letter.eq_ignore_ascii_case("c")
                    && self.friends.copied == orca_interface::screens::friends::Copied::Failed
                    && self.friends.code.is_some() =>
            {
                if let Some(code) = self.friends.code.clone() {
                    self.out.push(Command::Copy(code));
                    self.code_copied();
                }
            }
            Event::Key { key: Pressed::Named(named), mods, .. }
                if self.row_key(*named, *mods, frame.focused) => {}
            _ => {
                if self.dial_key(&event, frame.tweens.reduced) {
                    self.flush(frame);
                    return;
                }
                if self.slider_key(&event, frame) {
                    self.flush(frame);
                    return;
                }
                if self.typing(&event, frame) {
                    self.flush(frame);
                    return;
                }
            }
        }
        self.flush(frame);
    }

    fn created(&mut self, displays: &[(u32, u32)]) {
        self.marks.mark("window_created");
        self.displays = displays.to_vec();
        self.core.advance(orca_app::startup::Stage::Request);
        // The loading window of the WebView program has no counterpart: the window itself is
        // the first thing on screen, so startup need not wait for a picture of it.
        self.core.splash_painted();
        if let Some(waker) = self.inbox.waker() {
            match crate::tray::Tray::build(&self.core, waker) {
                Ok(tray) => self.tray = Some(tray),
                Err(error) => {
                    log::warn!(target: "orca::shell", "the tray icon could not be made: {error}")
                }
            }
        }
        self.read_facts();
        self.start_liminal();
    }

    fn changed(&mut self) -> bool {
        self.take_moved()
    }

    fn warm_first(&mut self, frame: &mut Frame) -> Vec<Node> {
        orca_interface::nightsky::preload(
            (frame.size.0 * frame.scale).into(),
            (frame.size.1 * frame.scale).into(),
        );
        let (elevation, _) = self.sun();
        let mut ui = Ui { fonts: frame.fonts, theme: Theme::of(&sky_at(elevation)), frame };
        let day = (*self.sky_day()).clone();
        // Submit the expensive glass pipelines before a press can arrive. The opening
        // stages still run while the maps for the stars and Milky Way decode.
        let mut night = orca_interface::sundial::night_rehearsal(&mut ui, day.clone()).into_iter();
        let mut frames = Vec::new();
        frames.extend(night.by_ref().take(1));
        frames.extend(orca_interface::sundial::rehearsal(&mut ui, day, elevation));
        frames.extend(night);
        frames
    }

    fn warm(&mut self, frame: &mut Frame) -> Vec<Node> {
        let fonts = frame.fonts;
        let (elevation, _) = self.sun();
        let mut ui = Ui { fonts, theme: Theme::of(&sky_at(elevation)), frame };
        let day = (*self.sky_day()).clone();
        let mut screens = Vec::new();
        let was = self.settings_pane;
        for pane in Pane::ALL {
            self.settings_pane = pane;
            screens.push(self.settings_node(&mut ui));
            if pane == Pane::Profile {
                // The live crossing blurs the middle inside a separate opacity layer.
                // A blur on the entire screen misses those pipelines.
                let home = std::mem::take(&mut self.gaps.home);
                let leaving = self.home_node(&mut ui);
                self.gaps.home = home;
                let mut root =
                    window(painted(&sky_at(elevation), None), self.settings_node(&mut ui), None);
                router::cross_screens(&mut root, 0.1, vec![(leaving, 0.7)]);
                screens.push(root);
            }
        }
        self.settings_pane = was;
        // The Pod, as it first shows: a playing one, with each panel that stands beside the
        // queue, the invitation and the waiting screen. The shell's own state is put back.
        if let Ok(view) = PodView::from_json(WARM_PLAYING) {
            let (panel, seen) = (self.panel, self.chat_seen);
            screens.push(self.pod_node(&mut ui, &view, None));
            for beside in [Panel::Chat, Panel::Sync] {
                self.panel = Some(beside);
                screens.push(self.pod_node(&mut ui, &view, None));
            }
            // The phone's panel, with the choices and with a code (the path of its squares is
            // drawn by nothing else).
            let phone = std::mem::take(&mut self.phone);
            self.panel = Some(Panel::Control);
            self.phone.known = true;
            screens.push(self.pod_node(&mut ui, &view, None));
            self.phone.opened = Some("http://warm.invalid/#warm".into());
            screens.push(self.pod_node(&mut ui, &view, None));
            self.phone = phone;
            (self.panel, self.chat_seen) = (panel, seen);
            // A row in the hand: its shadow and the blur behind it are drawn by nothing
            // else, and drawing them the first time cost the first frame of a drag 7 to 12 ms
            // (2026-12-17, row drag in the test machine).
            if let Some(first) = view.queue.upcoming.first() {
                let carry = self.carry.take();
                self.carry = Some(crate::reorder::Carried {
                    base: 0.0,
                    grip: 0.0,
                    held: Held { id: first.id.clone(), to: 0, dy: lane::ROW / 2.0 },
                });
                screens.push(self.pod_node(&mut ui, &view, None));
                self.carry = carry;
            }
        }
        self.row.seen.clear();
        self.row.offer_mode = 0;
        // The sun dial's panel, which the browser rehearses in a second dial nobody sees
        // (`Sundial.svelte`, "The rehearsal"): both grounds, open half way and wide, with and
        // without a cover, a pointer on it and the sun moved, the sun at four hours.
        let ground = ui.theme;
        for elevation in [elevation, -30.0] {
            ui.theme = Theme::of(&sky_at(elevation));
            for (p, minutes, covered, hovered, moved) in [
                (0.5, 360.0, false, false, false),
                (1.0, 720.0, false, true, true),
                (1.0, 1080.0, false, false, false),
                (1.0, 0.0, false, false, true),
                (1.0, 480.0, true, true, false),
            ] {
                screens.push(orca_interface::sundial::panel(
                    &mut ui,
                    &orca_interface::sundial::DialView {
                        p,
                        open: true,
                        day: day.clone(),
                        minutes,
                        covered,
                        light: if covered {
                            orca_interface::sundial::words::COVERED.into()
                        } else {
                            orca_interface::sundial::words::REST.into()
                        },
                        hovered,
                        toggle: Some(if covered {
                            orca_interface::sundial::words::SHOW
                        } else {
                            orca_interface::sundial::words::HIDE
                        }),
                        back: moved.then_some(orca_interface::sundial::words::BACK_TO_SUNRISE),
                    },
                ));
            }
        }
        ui.theme = ground;
        if let Ok(view) = PodView::from_json(WARM_WAITING) {
            screens.push(invite::invite(&mut ui, &view, None));
            screens.push(standby::standby(&mut ui, Some(&view), true, None));
        }
        // Revisit the large sky textures after the screen layers have competed
        // for Skia's cache. Keep the normal budget and allow later eviction.
        screens.extend(orca_interface::sundial::night_dismissal(&mut ui, day.clone()));
        screens.push(orca_interface::sundial::night_frame(&mut ui, day, -22.0));
        screens
    }

    fn presented(&mut self) {
        self.marks.mark("first_frame");
        self.core.interface_ready();
        if let Err(error) = self.core.start_background_work(&self.displays) {
            log::warn!(target: "orca::shell", "background work did not start: {error}");
        }
        self.marks.mark("services_up");
    }
}

/// The time as `toISOString` writes it, in UTC (`2026-12-16T14:07:00.000Z`).
pub fn iso_text(ms: u64) -> String {
    let seconds = (ms / 1000) as i64;
    let (days, of_day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 { month_part + 3 } else { month_part - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3600,
        (of_day % 3600) / 60,
        of_day % 60,
        ms % 1000
    )
}

/// A day as the Friends settings write it, in this computer's time zone and language
/// (`toLocaleDateString`, `Dec 13, 2026` in English (United States)).
pub fn day_text(ms: u64) -> String {
    crate::localtime::text(ms, false).unwrap_or_else(|| day_text_utc(ms))
}

/// The same in UTC, for a computer that gives no answer.
pub fn day_text_utc(ms: u64) -> String {
    let full = date_text_utc(ms);
    full.rsplit_once(',').map_or(full.as_str(), |(day, _)| day).to_owned()
}

/// A date as the report shows it, in this computer's time zone and language, as the page
/// writes it (`toLocaleString`): `Dec 13, 2026, 6:02 PM` in English (United States).
pub fn date_text(ms: u64) -> String {
    crate::localtime::text(ms, true).unwrap_or_else(|| date_text_utc(ms))
}

/// The same in UTC, for a computer that gives no answer.
pub fn date_text_utc(ms: u64) -> String {
    let seconds = (ms / 1000) as i64;
    let (days, of_day) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // Howard Hinnant's days-to-civil.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 { month_part + 3 } else { month_part - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let hour = of_day / 3600;
    let (twelve, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!(
        "{} {day}, {year}, {twelve}:{:02} {half} UTC",
        MONTHS[(month - 1) as usize],
        (of_day % 3600) / 60
    )
}

#[cfg(test)]
#[path = "dial_gpu_tests.rs"]
mod dial_gpu_tests;

#[cfg(test)]
#[path = "privacy_tests.rs"]
mod privacy_tests;

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn only_the_first_intro_page_and_home_manage_the_installed_copy() {
        use super::*;
        use crate::installation::Reply;
        use orca_interface::screens::installation::{CopyState, REMOVE};

        let mut shell = crate::more::tests::shell();
        shell.installation.view.copy = CopyState::Installed("2.5.0".into());
        shell.activate(REMOVE);
        assert_eq!(shell.overlay(), Some(Overlay::Question(Ask::Installation)));
        assert_eq!(shell.words_of(Ask::Installation).title, "Uninstall Orca?");
        shell.activate(asks::CANCEL);
        assert!(shell.overlay().is_none());
        assert!(!shell.installation.view.busy);
        shell.activate(intro::keys::NEXT);
        shell.activate(REMOVE);
        assert!(shell.overlay().is_none());
        shell.intro_done();
        shell.activate(REMOVE);
        assert_eq!(shell.overlay(), Some(Overlay::Question(Ask::Installation)));
        shell.activate(asks::CANCEL);

        // A check on Home is independent of a newer offer for the running copy.
        shell.available = Some("4.0.0".into());
        let found = orca_app::update::UpdateState {
            current: "2.5.1".into(),
            latest: Some("3.0.0".into()),
            installable: true,
        };
        shell.handle(crate::inbox::Msg::Installation(Reply::Checked(0, Ok(found))));
        assert_eq!(shell.installation.view.copy, CopyState::Installed("2.5.1".into()));
        assert_eq!(shell.words_of(Ask::Installation).confirm, "Update to 3.0.0");
        shell.activate(asks::CANCEL);
        assert!(shell.overlay().is_none());
        assert_eq!(shell.available.as_deref(), Some("4.0.0"));
        assert_eq!(shell.update, Update::Idle);
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn installed_actions_wait_for_confirmation_and_show_update_progress() {
        use super::*;
        use crate::inbox::Msg;
        use crate::installation::Reply;
        use orca_app::update::{Progress, UpdateState};
        use orca_interface::screens::installation::{CopyState, REMOVE};

        let mut shell = crate::more::tests::shell();
        shell.intro_done();
        shell.installation.view.copy = CopyState::Installed("2.5.0".into());
        shell.activate(REMOVE);
        assert!(!shell.installation.view.busy);
        shell.activate(asks::CONFIRM);
        assert_eq!(shell.installation.view.notice.as_deref(), Some("Uninstalling Orca"));
        tokio::task::yield_now().await;
        shell.drain();
        assert!(!shell.installation.view.busy);

        let offer = UpdateState {
            current: "2.5.0".into(),
            latest: Some("3.0.0".into()),
            installable: true,
        };
        shell.handle(Msg::Installation(Reply::Checked(0, Ok(offer))));
        assert!(!shell.installation.view.busy);
        shell.activate(asks::CONFIRM);
        assert!(shell.installation.updating);
        shell.handle(Msg::Event(orca_app::Event::UpdateProgress(Progress {
            step: "verifying",
            received: 100,
            total: Some(100),
        })));
        assert_eq!(shell.installation.view.notice.as_deref(), Some(panes::words::STEP_VERIFYING));
        tokio::task::yield_now().await;
        shell.drain();
        assert!(!shell.installation.updating);
        assert!(!shell.installation.view.busy);
    }

    #[cfg(debug_assertions)]
    #[tokio::test]
    async fn portable_install_is_single_shot_and_debug_refuses_the_change() {
        use orca_interface::screens::installation::{CopyState, INSTALL, REMOVE};
        let mut shell = crate::more::tests::shell();
        shell.installation.view.copy = CopyState::Portable;
        shell.activate(INSTALL);
        shell.activate(INSTALL);
        shell.activate(REMOVE);
        assert!(shell.installation.view.busy);
        assert!(shell.overlay().is_none());
        tokio::task::yield_now().await;
        let replies = shell.inbox.take();
        assert_eq!(replies.len(), 1);
        for reply in replies {
            shell.handle(reply);
        }
        assert!(!shell.installation.view.busy);
        assert_eq!(shell.installation.view.copy, CopyState::Hidden);
        assert_eq!(
            shell.installation.view.notice.as_deref(),
            Some("Couldn't install Orca: debug_build")
        );
    }

    #[tokio::test]
    async fn discord_status_refreshes_in_idle_privacy_settings_only() {
        use super::*;
        use orca_ui::{anim::Tweens, text::Fonts};
        let mut shell = crate::more::tests::shell();
        shell.screen = Screen::Settings;
        shell.settings_pane = Pane::Privacy;
        shell.store.set_flag(store::DISCORD, true);
        shell.discord = Some(orca_app::discord::DiscordState {
            available: true,
            shown: false,
            retrying: true,
            connection_failed: true,
        });
        shell.next_discord = Instant::now() + Duration::from_millis(200);
        let fonts = Fonts::new().expect("fonts");
        let refreshes = |shell: &Shell| {
            let mut tweens = Tweens::default();
            let mut commands = Vec::new();
            let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
            shell.wake(&mut frame);
            commands
                .iter()
                .any(|cmd| matches!(cmd, Command::WakeAt(at) if *at == shell.next_discord))
        };
        assert!(refreshes(&shell));
        shell.screen = Screen::Home;
        assert!(!refreshes(&shell));
        shell.pod_settings = true;
        assert!(refreshes(&shell));
        shell.store.set_flag(store::DISCORD, false);
        assert!(!refreshes(&shell));
    }

    #[tokio::test]
    async fn spotify_queue_is_opt_in_from_player_settings() {
        let mut shell = crate::more::tests::shell();
        shell.settings_pane = super::Pane::Player;
        assert!(!shell.player_pane().spotify_queue);
        shell.settings_keys(super::panes::keys::SPOTIFY_QUEUE);
        assert!(shell.player_pane().spotify_queue);
        shell.settings_keys(super::panes::keys::SPOTIFY_QUEUE);
        assert!(!shell.player_pane().spotify_queue);
    }

    #[tokio::test]
    async fn departing_pages_leave_the_glide_alone_and_pod_actions_leave_inert() {
        use super::*;
        use orca_ui::{anim::Tweens, text::Fonts};
        let mut shell = crate::more::tests::shell();
        let fonts = Fonts::new().expect("fonts");
        let mut tweens = Tweens::default();
        let mut commands = Vec::new();
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        let mut ui = Ui { frame: &mut frame, fonts: &fonts, theme: Theme::of(&sky_at(30.0)) };
        let start = Instant::now();
        let mut visit = |ms, pane| {
            ui.frame.tweens.frame(start + Duration::from_millis(ms));
            shell.settings_pane = pane;
            let mut root = shell.settings_node(&mut ui);
            shell.cross_pages(&mut ui, &mut root);
            ui.frame.tweens.get(settings::keys::GLIDE).expect("highlight")
        };
        assert_eq!(visit(0, Pane::Profile), 0.0);
        visit(10, Pane::Player);
        let midway = visit(60, Pane::Player);
        assert!(midway > 0.0 && midway < 38.0);
        assert!(visit(100, Pane::Player) > midway);
        assert_eq!(visit(250, Pane::Player), 38.0);

        let view = PodView { role: "host".into(), ..Default::default() };
        let mut bar = |ms, shown: bool| {
            ui.frame.tweens.frame(start + Duration::from_millis(ms));
            shell.pod_bar.draw(&mut ui, shown.then_some(&view), Face::Invite, false)
        };
        assert!(bar(300, false).is_none());
        assert_eq!(bar(310, true).expect("Pod actions").item.look.opacity, 0.0);
        let arriving = bar(410, true).expect("Pod actions");
        assert!(!arriving.item.inert && arriving.item.look.opacity > 0.0);
        assert_eq!(bar(560, true).expect("Pod actions").item.look.opacity, 1.0);
        bar(570, false);
        let leaving = bar(640, false).expect("Pod actions");
        assert!(leaving.item.inert && leaving.item.look.opacity < 1.0);
        assert_eq!(leaving.children.len(), 2);
        assert!(bar(720, false).is_none());
    }

    #[tokio::test]
    async fn sharing_location_eases_from_the_sky_already_on_screen() {
        use super::*;
        use orca_ui::{anim::Tweens, text::Fonts};
        let mut shell = crate::more::tests::shell();
        shell.intro.at = 2;
        let fonts = Fonts::new().expect("fonts");
        let mut tweens = Tweens::default();
        let mut commands = Vec::new();
        let mut frame = Frame::still(&fonts, &mut tweens, (1100.0, 740.0), 1.0, &mut commands);
        let start = Instant::now();
        let mut draw = |shell: &mut Shell, ms| {
            frame.tweens.frame(start + Duration::from_millis(ms));
            shell.build(&mut frame);
            frame.tweens.get(key("sky.horizon"))
        };
        assert_eq!(draw(&mut shell, 0), None);
        shell.intro_placed(Err("off".into()));
        assert_eq!(draw(&mut shell, 10), None);
        shell.store.set(store::SKY_HELD, "720".to_owned());
        shell.intro_placed(Ok([0.0, 0.0]));
        assert!(shell.store.sky_held().is_none());
        let duration = u64::from(orca_interface::motion::duration::SKY);
        assert_eq!(draw(&mut shell, 20), Some(0.0));
        assert_eq!(draw(&mut shell, 20 + duration / 2), Some(0.5));
        assert_eq!(draw(&mut shell, 20 + duration), Some(1.0));
    }

    #[test]
    fn location_fades_the_colours_and_takes_the_short_way_around_north() {
        use super::*;
        let mut clock = orca_ui::anim::Tweens::default();
        let mut horizon = Horizon::default();
        let start = Instant::now();
        clock.frame(start);
        let initial = horizon.draw(&mut clock, SUNRISE_ELEVATION, None, false);
        let target = sky_at(3.0);
        assert_eq!(target.ink, initial.sky.ink);
        assert_eq!(horizon.draw(&mut clock, 3.0, Some(12.0), false), initial);
        let half = Duration::from_millis(u64::from(orca_interface::motion::duration::SKY) / 2);
        clock.frame(start + half);
        let mid = horizon.draw(&mut clock, 3.0, Some(12.0), false);
        assert_eq!(mid.sky, orca_interface::sky::mix_sky(&initial.sky, &target, 0.5));
        assert_eq!(mid.bearing, 340.0);
        assert!(clock.moving());
        assert_eq!(horizon.draw(&mut clock, SUNRISE_ELEVATION, None, false), mid);
        clock.frame(start + half * 3);
        assert_eq!(horizon.draw(&mut clock, SUNRISE_ELEVATION, None, false), initial);
        assert!(!clock.moving());
        horizon.draw(&mut clock, -30.0, Some(30.0), false);
        clock.frame(start + half * 4);
        assert_eq!(horizon.draw(&mut clock, -30.0, Some(30.0), false).sky.stars, 0.5);
        assert_eq!(horizon.draw(&mut clock, -25.0, None, true).sky, sky_at(-25.0));
        clock.reduced = true;
        assert_eq!(horizon.draw(&mut clock, 3.0, Some(12.0), false).sky, target);
    }

    #[test]
    fn horizon_turn_keeps_the_plate_and_sky_together_across_reversals() {
        use super::{Duration, Horizon, Instant, sky_at};
        let mut clock = orca_ui::anim::Tweens::default();
        let mut turn = Horizon::default();
        let start = Instant::now();
        let day = sky_at(1.0);
        let dark = sky_at(-1.0);
        clock.frame(start);
        let draw = |turn: &mut Horizon, clock: &mut orca_ui::anim::Tweens, elevation| {
            let light = turn.draw(clock, elevation, None, true);
            (light.sky, light.panel)
        };
        let initial = draw(&mut turn, &mut clock, 1.0);
        assert_eq!(draw(&mut turn, &mut clock, -1.0), initial);
        clock.frame(start + Duration::from_millis(55));
        let early = draw(&mut turn, &mut clock, -1.0);
        assert!(!early.0.pale());
        assert!(early.1.r < initial.1.r);
        clock.frame(start + Duration::from_millis(110));
        let mid = draw(&mut turn, &mut clock, -1.0);
        assert_eq!(mid.0, orca_interface::sky::mix_sky(&day, &dark, 0.5));
        assert!(mid.1.r < early.1.r);
        assert_eq!(draw(&mut turn, &mut clock, 1.0), mid);
        clock.frame(start + Duration::from_millis(330));
        assert_eq!(draw(&mut turn, &mut clock, 1.0), initial);
        assert!(!clock.moving());
        draw(&mut turn, &mut clock, -1.0);
        clock.reduced = true;
        assert_eq!(draw(&mut turn, &mut clock, -1.0).0, dark);
    }

    use super::{date_text_utc as date_text, day_text_utc as day_text, iso_text};

    #[test]
    fn a_date_reads_as_the_report_writes_it_in_utc() {
        assert_eq!(date_text(1_797_184_937_812), "Dec 13, 2026, 6:02 PM UTC");
        assert_eq!(date_text(0), "Jan 1, 1970, 12:00 AM UTC");
        assert_eq!(date_text(951_782_400_000), "Feb 29, 2000, 12:00 AM UTC");
    }

    #[test]
    fn a_day_and_an_iso_time_read_as_the_page_writes_them() {
        assert_eq!(day_text(1_797_184_937_812), "Dec 13, 2026");
        assert_eq!(iso_text(1_797_184_937_812), "2026-12-13T18:02:17.812Z");
        assert_eq!(iso_text(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }
}

/// Where a range control's value goes on a key, as the browser's does (`Slider.svelte`): the
/// arrows by `step`, Page Up and Page Down by a tenth of the range (at least a step), Home and
/// End to the ends, all kept inside the range. `None` for any other key.
fn ranged(key: NamedKey, value: f64, least: f64, most: f64, step: f64) -> Option<f64> {
    let page = step.max((most - least) / 10.0);
    let to = match key {
        NamedKey::ArrowRight | NamedKey::ArrowUp => value + step,
        NamedKey::ArrowLeft | NamedKey::ArrowDown => value - step,
        NamedKey::PageUp => value + page,
        NamedKey::PageDown => value - page,
        NamedKey::Home => least,
        NamedKey::End => most,
        _ => return None,
    };
    Some(to.clamp(least, most))
}

#[cfg(test)]
mod range_tests {
    use super::ranged;
    use winit::keyboard::NamedKey;

    #[test]
    fn keys_move_a_range_as_the_browser_does() {
        assert_eq!(ranged(NamedKey::ArrowRight, 5000.0, 0.0, 100_000.0, 1000.0), Some(6000.0));
        assert_eq!(ranged(NamedKey::PageDown, 5000.0, 0.0, 100_000.0, 1000.0), Some(0.0));
        assert_eq!(ranged(NamedKey::PageUp, 5000.0, 0.0, 100_000.0, 1000.0), Some(15_000.0));
        assert_eq!(ranged(NamedKey::End, 5.0, 0.0, 1.0, 0.01), Some(1.0));
        assert_eq!(ranged(NamedKey::Home, 0.5, 0.0, 1.0, 0.01), Some(0.0));
        assert_eq!(ranged(NamedKey::ArrowUp, 1.0, 0.0, 1.0, 0.01), Some(1.0));
        assert_eq!(ranged(NamedKey::Enter, 1.0, 0.0, 1.0, 0.01), None);
    }
}
