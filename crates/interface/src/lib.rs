// <wtl> project: orca | file: crates/interface/src/lib.rs | author: watchthelight </wtl>
//! Orca's interface in Rust (docs/decisions/0025-native-interface-on-skia.md,
//! docs/plans/native-interface-2.6.md). It is built next to the WebView interface, part by
//! part, and is not what the program shows until every screen has been laid over the one it
//! replaces. What is here so far knows nothing of drawing: it is the arithmetic the screens
//! stand on, moved over from `apps/desktop/src/lib` with its tests.

pub mod chrome;
pub mod cofront;
pub mod confirm;
pub mod controls;
pub mod dial;
pub mod doc;
pub mod field;
pub mod heavens;
pub mod lab;
pub mod longtext;
pub mod marks;
pub mod motion;
pub mod nightsky;
pub mod pod;
pub mod qr;
pub mod screens;
pub mod selectable;
pub mod sky;
pub mod strings;
pub mod sun;
pub mod sundial;
pub mod textarea;
pub mod theme;
pub mod transition;
pub mod widgets;
