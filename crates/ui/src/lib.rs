// <wtl> project: orca | file: crates/ui/src/lib.rs | author: watchthelight </wtl>
//! What Orca's Rust interface is drawn with: text as WebView2 draws it, the shapes the style
//! sheet asks for, and layout (docs/decisions/0025-native-interface-on-skia.md,
//! docs/plans/native-interface-2.6.md). Nothing here knows Orca's screens.

pub mod anim;
pub mod clip;
pub mod frame_log;
pub mod glide;
pub mod gpu;
pub mod icon;
pub mod layer;
mod placement;
pub mod scroll;
pub mod scrollbar;
pub mod shape;
pub mod text;
pub mod tipwin;
pub mod tooltip;
pub mod tree;
mod vsync;
pub mod window;

pub use skia_safe as sk;
