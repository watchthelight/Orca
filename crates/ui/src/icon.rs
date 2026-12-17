// <wtl> project: orca | file: crates/ui/src/icon.rs | author: watchthelight </wtl>
//! The interface's icons (apps/desktop/src/ui/Icon.svelte): one 20 pixel grid and one stroke
//! weight of 1.5, drawn in the text colour with round ends and joins. The transport's shapes
//! are filled, as they are on every player. `tests/icon.rs` holds the table to the Svelte one
//! while both exist.

use skia_safe as sk;

/// An icon by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Plus,
    People,
    Heart,
    HeartOn,
    Fire,
    Laugh,
    Wow,
    ArrowRight,
    ArrowLeft,
    ChevronDown,
    ChevronRight,
    Chat,
    Send,
    Check,
    Update,
    X,
    Settings,
    Search,
    Link,
    Grip,
    Queue,
    Phone,
    Top,
    Bars,
    Play,
    Pause,
    Next,
    Previous,
    Shuffle,
    Balance,
    Repeat,
    RepeatOne,
    Volume,
    Muted,
    Compact,
    Expand,
    Minimize,
    Maximize,
    Restore,
    Cover,
    Pin,
    PinOn,
    Lyrics,
}

impl Icon {
    /// Every icon, in the order of the Svelte table.
    pub const ALL: [Icon; 43] = [
        Icon::Plus,
        Icon::People,
        Icon::Heart,
        Icon::HeartOn,
        Icon::Fire,
        Icon::Laugh,
        Icon::Wow,
        Icon::ArrowRight,
        Icon::ArrowLeft,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Chat,
        Icon::Send,
        Icon::Check,
        Icon::Update,
        Icon::X,
        Icon::Settings,
        Icon::Search,
        Icon::Link,
        Icon::Grip,
        Icon::Queue,
        Icon::Phone,
        Icon::Top,
        Icon::Bars,
        Icon::Play,
        Icon::Pause,
        Icon::Next,
        Icon::Previous,
        Icon::Shuffle,
        Icon::Balance,
        Icon::Repeat,
        Icon::RepeatOne,
        Icon::Volume,
        Icon::Muted,
        Icon::Compact,
        Icon::Expand,
        Icon::Minimize,
        Icon::Maximize,
        Icon::Restore,
        Icon::Cover,
        Icon::Pin,
        Icon::PinOn,
        Icon::Lyrics,
    ];

    /// The name the Svelte table gives it.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Plus => "plus",
            Icon::People => "people",
            Icon::Heart => "heart",
            Icon::HeartOn => "heart-on",
            Icon::Fire => "fire",
            Icon::Laugh => "laugh",
            Icon::Wow => "wow",
            Icon::ArrowRight => "arrow-right",
            Icon::ArrowLeft => "arrow-left",
            Icon::ChevronDown => "chevron-down",
            Icon::ChevronRight => "chevron-right",
            Icon::Chat => "chat",
            Icon::Send => "send",
            Icon::Check => "check",
            Icon::Update => "update",
            Icon::X => "x",
            Icon::Settings => "settings",
            Icon::Search => "search",
            Icon::Link => "link",
            Icon::Grip => "grip",
            Icon::Queue => "queue",
            Icon::Phone => "phone",
            Icon::Top => "top",
            Icon::Bars => "bars",
            Icon::Play => "play",
            Icon::Pause => "pause",
            Icon::Next => "next",
            Icon::Previous => "previous",
            Icon::Shuffle => "shuffle",
            Icon::Balance => "balance",
            Icon::Repeat => "repeat",
            Icon::RepeatOne => "repeat-one",
            Icon::Volume => "volume",
            Icon::Muted => "muted",
            Icon::Compact => "compact",
            Icon::Expand => "expand",
            Icon::Minimize => "minimize",
            Icon::Maximize => "maximize",
            Icon::Restore => "restore",
            Icon::Cover => "cover",
            Icon::Pin => "pin",
            Icon::PinOn => "pin-on",
            Icon::Lyrics => "lyrics",
        }
    }

    /// The outline drawn as a line and the one filled, in the 20 by 20 grid, as SVG path data.
    pub fn shapes(self) -> (Option<&'static str>, Option<&'static str>) {
        match self {
            Icon::Plus => (Some("M10 4.5v11M4.5 10h11"), None),
            Icon::People => (
                Some(
                    "M7.5 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM3 16c0-2.5 2-4.5 4.5-4.5S12 13.5 12 16M13 4.2a2.5 2.5 0 0 1 0 4.6M14.5 11.8c1.5.6 2.5 2.2 2.5 4.2",
                ),
                None,
            ),
            Icon::Heart => (
                Some("M10 16s-6-3.6-6-8a3.2 3.2 0 0 1 6-1.6A3.2 3.2 0 0 1 16 8c0 4.4-6 8-6 8z"),
                None,
            ),
            Icon::HeartOn => (
                None,
                Some("M10 16s-6-3.6-6-8a3.2 3.2 0 0 1 6-1.6A3.2 3.2 0 0 1 16 8c0 4.4-6 8-6 8z"),
            ),
            Icon::Fire => (
                Some(
                    "M10 16.5c-3 0-5-2-5-4.8 0-2.6 2-4 2.6-6.7 1.6 1 2.4 2.5 2.4 4 .9-.6 1.4-1.6 1.5-2.8 2 1.4 3.5 3.4 3.5 5.6 0 2.7-2 4.7-5 4.7z",
                ),
                None,
            ),
            Icon::Laugh => (
                Some(
                    "M10 16.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM7 8.5h.01M13 8.5h.01M6.8 11.2c.7 1.6 1.9 2.4 3.2 2.4s2.5-.8 3.2-2.4z",
                ),
                None,
            ),
            Icon::Wow => (
                Some("M10 3.5l1.9 4 4.3.5-3.2 2.9.9 4.3L10 13l-3.9 2.2.9-4.3-3.2-2.9 4.3-.5z"),
                None,
            ),
            Icon::ArrowRight => (Some("M4.5 10h11M11 5.5l4.5 4.5-4.5 4.5"), None),
            Icon::ArrowLeft => (Some("M15.5 10h-11M9 5.5 4.5 10 9 14.5"), None),
            Icon::ChevronDown => (Some("M5.5 8 10 12.5 14.5 8"), None),
            Icon::ChevronRight => (Some("M8 5.5 12.5 10 8 14.5"), None),
            Icon::Chat => (
                Some(
                    "M4.5 5.5h11a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H9l-3.5 2.5v-2.5h-1a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1z",
                ),
                None,
            ),
            Icon::Send => (Some("M4 10h10.5M10.5 5.5 15 10l-4.5 4.5"), None),
            Icon::Check => (Some("M4.5 10.5 8 14l7.5-8"), None),
            Icon::Update => (Some("M10 3.5v9M6 8.5l4 4 4-4M4.5 16h11"), None),
            Icon::X => (Some("M5.5 5.5l9 9M14.5 5.5l-9 9"), None),
            Icon::Settings => (
                Some(
                    "M10 5.6a4.4 4.4 0 1 0 0 8.8 4.4 4.4 0 0 0 0-8.8zM10 3.1v2.5M10 14.4v2.5M3.1 10h2.5M14.4 10h2.5M13.11 6.89l1.77-1.77M5.12 14.88l1.77-1.77M13.11 13.11l1.77 1.77M5.12 5.12l1.77 1.77",
                ),
                None,
            ),
            Icon::Search => {
                (Some("M9 4.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9zM12.3 12.3l3.7 3.7"), None)
            }
            Icon::Link => (
                Some(
                    "M8.6 11.4a3 3 0 0 0 4.2 0l2.2-2.2a3 3 0 0 0-4.2-4.2l-.9.9M11.4 8.6a3 3 0 0 0-4.2 0L5 10.8A3 3 0 0 0 9.2 15l.9-.9",
                ),
                None,
            ),
            Icon::Grip => (Some("M5 7h10M5 10h10M5 13h10"), None),
            Icon::Queue => (Some("M4 6h12M4 10h12M4 14h7"), None),
            Icon::Phone => (
                Some(
                    "M7.5 3.5h5a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1zM9 14.5h2",
                ),
                None,
            ),
            Icon::Top => (Some("M5 4.5h10M10 16V8M6.5 11.5 10 8l3.5 3.5"), None),
            Icon::Bars => (Some("M6 9v6M10 5v10M14 10.5V15"), None),
            Icon::Play => (
                None,
                Some(
                    "M7 4.2v11.6a.6.6 0 0 0 .92.5l9.1-5.8a.6.6 0 0 0 0-1L7.92 3.7A.6.6 0 0 0 7 4.2z",
                ),
            ),
            Icon::Pause => (
                None,
                Some(
                    "M5.8 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6H5.8a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6zM11.6 4h2.6a.6.6 0 0 1 .6.6v10.8a.6.6 0 0 1-.6.6h-2.6a.6.6 0 0 1-.6-.6V4.6a.6.6 0 0 1 .6-.6z",
                ),
            ),
            Icon::Next => (
                Some("M15 5v10"),
                Some(
                    "M4.5 5.2v9.6a.5.5 0 0 0 .78.42l7.2-4.8a.5.5 0 0 0 0-.84l-7.2-4.8a.5.5 0 0 0-.78.42z",
                ),
            ),
            Icon::Previous => (
                Some("M5 5v10"),
                Some(
                    "M15.5 5.2v9.6a.5.5 0 0 1-.78.42l-7.2-4.8a.5.5 0 0 1 0-.84l7.2-4.8a.5.5 0 0 1 .78.42z",
                ),
            ),
            Icon::Shuffle => (
                Some(
                    "M3.5 6.5h2.2a4 4 0 0 1 3.4 1.9l1.8 3.2a4 4 0 0 0 3.4 1.9h2.2M14.5 4.5l2 2-2 2M14.5 11.5l2 2-2 2M3.5 13.5h2.2a4 4 0 0 0 2.4-.8M16.5 6.5h-2.2a4 4 0 0 0-2.4.8",
                ),
                None,
            ),
            // Scales: equal turns. A post, a foot, a beam and a pan hung from each end.
            Icon::Balance => {
                (Some("M10 4v11.5M6.5 16h7M4 6.5h12M4 6.5 2.2 11h3.6zM16 6.5 14.2 11h3.6z"), None)
            }
            Icon::Repeat => (
                Some(
                    "M4.5 9.5V8A2.5 2.5 0 0 1 7 5.5h8.5M13.5 3.5l2 2-2 2M15.5 10.5V12a2.5 2.5 0 0 1-2.5 2.5H4.5M6.5 12.5l-2 2 2 2",
                ),
                None,
            ),
            Icon::RepeatOne => (
                Some(
                    "M4.5 9.5V8A2.5 2.5 0 0 1 7 5.5h8.5M13.5 3.5l2 2-2 2M15.5 10.5V12a2.5 2.5 0 0 1-2.5 2.5H4.5M6.5 12.5l-2 2 2 2M9.3 8.9l1-.7v3.8",
                ),
                None,
            ),
            Icon::Volume => (
                Some(
                    "M3.5 8v4h2.7l3.8 3.2V4.8L6.2 8zM13 7.3a3.6 3.6 0 0 1 0 5.4M15.2 5.3a6.4 6.4 0 0 1 0 9.4",
                ),
                None,
            ),
            Icon::Muted => {
                (Some("M3.5 8v4h2.7l3.8 3.2V4.8L6.2 8zM12.5 7.5l5 5M17.5 7.5l-5 5"), None)
            }
            Icon::Compact => (
                Some(
                    "M16.5 8.5V6a1.5 1.5 0 0 0-1.5-1.5H5A1.5 1.5 0 0 0 3.5 6v8A1.5 1.5 0 0 0 5 15.5h3",
                ),
                Some(
                    "M11.3 11h4.9a.8.8 0 0 1 .8.8v3.4a.8.8 0 0 1-.8.8h-4.9a.8.8 0 0 1-.8-.8v-3.4a.8.8 0 0 1 .8-.8z",
                ),
            ),
            Icon::Expand => {
                (Some("M11.5 4.5h4v4M15.5 4.5 11 9M8.5 15.5h-4v-4M4.5 15.5 9 11"), None)
            }
            Icon::Minimize => (Some("M5.5 10h9"), None),
            Icon::Maximize => (
                Some("M6.5 5.5h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1z"),
                None,
            ),
            Icon::Restore => (
                Some(
                    "M6 8h5.5a.5.5 0 0 1 .5.5V14a.5.5 0 0 1-.5.5H6a.5.5 0 0 1-.5-.5V8.500a.5.5 0 0 1 .5-.5zM8 8V6a.5.5 0 0 1 .5-.5H14a.5.5 0 0 1 .5.5v5.5a.5.5 0 0 1-.5.5h-2",
                ),
                None,
            ),
            Icon::Cover => (
                Some(
                    "M5.5 4.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1zM10 7.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z",
                ),
                None,
            ),
            Icon::Pin => (Some("M7 3.5h6M8 3.5v4.3l-2.2 3.2h8.4L12 7.8V3.5M10 11v5.5"), None),
            Icon::PinOn => (
                Some("M10 11.5v5"),
                Some(
                    "M6.6 2.75h6.8a.75.75 0 0 1 0 1.5h-.65v3.32l2.07 3a.75.75 0 0 1-.62 1.18H5.8a.75.75 0 0 1-.62-1.18l2.07-3V4.25H6.6a.75.75 0 0 1 0-1.5z",
                ),
            ),
            Icon::Lyrics => (
                Some(
                    "M10 3.5a2 2 0 0 1 2 2v3.5a2 2 0 0 1-4 0V5.5a2 2 0 0 1 2-2zM6 9.5a4 4 0 0 0 8 0M10 13.5v3M7.5 16.5h5",
                ),
                None,
            ),
        }
    }

    /// Draws the icon `size` pixels square with its top left at `at`.
    pub fn draw(self, canvas: &sk::Canvas, at: sk::Point, size: f32, colour: sk::Color4f) {
        let (line, area) = self.shapes();
        canvas.save();
        canvas.translate(at);
        canvas.scale((size / 20.0, size / 20.0));
        if let Some(area) = area.and_then(sk::Path::from_svg) {
            let mut paint = sk::Paint::new(colour, None);
            paint.set_anti_alias(true);
            canvas.draw_path(&area, &paint);
        }
        if let Some(line) = line.and_then(sk::Path::from_svg) {
            let mut paint = sk::Paint::new(colour, None);
            paint.set_anti_alias(true);
            paint.set_style(sk::PaintStyle::Stroke);
            paint.set_stroke_width(1.5);
            paint.set_stroke_cap(sk::PaintCap::Round);
            paint.set_stroke_join(sk::PaintJoin::Round);
            canvas.draw_path(&line, &paint);
        }
        canvas.restore();
    }
}
