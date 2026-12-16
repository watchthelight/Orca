// <wtl> project: orca | file: crates/ui/examples/widths.rs | author: watchthelight </wtl>
//! Prints the advance the shaper gives each argument in DM Sans:
//! `widths <weight> <size> [tabular] <text>...`.

use orca_ui::text::{Face, Fonts, Style};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (Some(weight), Some(size)) = (arguments.first(), arguments.get(1)) else { return };
    let mut style =
        Style::new(Face::Sans, weight.parse().unwrap_or(400.0), size.parse().unwrap_or(14.0), 20.0);
    let mut words = &arguments[2..];
    if words.first().is_some_and(|w| w == "tabular") {
        style = style.tabular();
        words = &words[1..];
    }
    let Ok(fonts) = Fonts::new() else { return };
    for text in words {
        let width = fonts.shape(text, &style).width;
        println!("{text:20} {width:.6} ({:.3} 64ths)", width * 64.0);
    }
}
