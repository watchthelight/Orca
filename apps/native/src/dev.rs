// <wtl> project: orca | file: apps/native/src/dev.rs | author: watchthelight </wtl>
//! The development switches that shape the window. Debug builds only: a release build never
//! reads them. The ones that shape the shell (`ORCA_DEV_PLAYER`, `ORCA_DEV_ACCOUNTS`,
//! `ORCA_DEV_DATA_DIR`, `ORCA_DEV_MANY`) are read by the shell library where they always were.
//!
//! - `ORCA_DEV_LAB=<state>`: shows a state of the design laboratory (`orca_interface::lab`).
//! - `ORCA_DEV_SIZE=<width>x<height>`: the window's size in logical pixels. A size below the
//!   least the window allows lowers that least.
//! - `ORCA_DEV_AT=<x>,<y>`: where the window's corner goes, in the units of the display.

/// What the switches ask for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dev {
    pub lab: Option<String>,
    pub size: Option<(f32, f32)>,
    pub at: Option<(f64, f64)>,
}

/// The state of the laboratory a name asks for, if it is a name the laboratory could mean.
#[cfg(any(debug_assertions, test))]
pub fn lab_name(text: &str) -> Option<String> {
    let fits = !text.is_empty()
        && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_=&.,".contains(&byte));
    fits.then(|| text.to_owned())
}

/// A pair of numbers `a<separator>b`.
#[cfg(any(debug_assertions, test))]
pub fn pair(text: &str, separator: char) -> Option<(f64, f64)> {
    let (first, second) = text.split_once(separator)?;
    Some((first.trim().parse().ok()?, second.trim().parse().ok()?))
}

impl Dev {
    #[cfg(debug_assertions)]
    pub fn from_env() -> Self {
        let read = |name: &str| std::env::var(name).ok();
        Self {
            lab: read("ORCA_DEV_LAB").and_then(|text| lab_name(&text)),
            size: read("ORCA_DEV_SIZE")
                .and_then(|text| pair(&text, 'x'))
                .map(|(w, h)| (w as f32, h as f32)),
            at: read("ORCA_DEV_AT").and_then(|text| pair(&text, ',')),
        }
    }

    #[cfg(not(debug_assertions))]
    pub fn from_env() -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{lab_name, pair};

    #[test]
    fn a_lab_name_is_the_kind_of_name_the_laboratory_takes() {
        assert_eq!(lab_name("playing&compact=1").as_deref(), Some("playing&compact=1"));
        assert_eq!(lab_name("home-menu").as_deref(), Some("home-menu"));
        assert_eq!(lab_name(""), None);
        assert_eq!(lab_name("a b"), None);
        assert_eq!(lab_name("a\"b"), None);
    }

    #[test]
    fn pairs_read_with_a_blank_around() {
        assert_eq!(pair("360x160", 'x'), Some((360.0, 160.0)));
        assert_eq!(pair("-1600, 80", ','), Some((-1600.0, 80.0)));
        assert_eq!(pair("360", 'x'), None);
        assert_eq!(pair("axb", 'x'), None);
    }
}
