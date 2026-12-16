// <wtl> project: orca | file: apps/desktop/src-tauri/src/scheme.rs | author: watchthelight </wtl>
//! Tells Windows that this program opens `orca:` links.
//!
//! An installer writes that when it installs Orca. The `Orca.exe` of a release has no
//! installer, so the program writes it when it starts: four values under
//! `Software\Classes\orca` of the person who runs it. That part of the registry is the
//! person's own, so no administrator right is asked for, and nothing outside that key is
//! touched. The copy that was started last is the one Windows opens.
//!
//! A development build writes nothing, and neither does a copy that runs next to others
//! (`ORCA_DEV_MANY`): a test must not take the links of the Orca somebody uses.
//!
//! What arrives through such a link is read in `opened_link`, which trusts none of it.

use std::path::Path;

/// The key of the scheme, under the registry of the person who runs Orca.
const KEY: &str = r"Software\Classes\orca";

/// One value to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The key, under the person's own part of the registry.
    pub(crate) key: String,
    /// The value's name. The empty name is a key's default value.
    pub(crate) name: &'static str,
    /// The text to put there.
    pub(crate) text: String,
}

/// What Windows needs to open `orca:` links with the program at this path.
///
/// None when the path cannot be written into a command line: text that is not Unicode, or a
/// quotation mark, which would end the quoted program name early. Windows allows no quotation
/// mark in a file name, so that is a path somebody made up.
pub(crate) fn entries(program: &Path) -> Option<Vec<Entry>> {
    let program = program.to_str()?;
    if program.is_empty() || program.contains('"') {
        return None;
    }
    Some(vec![
        Entry { key: KEY.to_owned(), name: "", text: "URL:Orca".to_owned() },
        // Its presence is what makes the key a link scheme. The text stays empty.
        Entry { key: KEY.to_owned(), name: "URL Protocol", text: String::new() },
        Entry { key: format!(r"{KEY}\DefaultIcon"), name: "", text: format!("\"{program}\",0") },
        // The address is one quoted argument. Whoever wrote the link chose every byte of it,
        // and `opened_link` reads it with that in mind.
        Entry {
            key: format!(r"{KEY}\shell\open\command"),
            name: "",
            text: format!("\"{program}\" \"%1\""),
        },
    ])
}

/// Registers this program for `orca:` links, unless this is a development build or a copy
/// that runs next to others. A failure is said on the error stream and nothing else happens:
/// a code or a pasted link still joins a Pod.
pub(crate) fn register() {
    if cfg!(debug_assertions) || crate::dev_many() {
        return;
    }
    let Ok(program) = std::env::current_exe() else { return };
    if orca_install::preserve_handler(&program) {
        return;
    }
    let Some(entries) = entries(&program) else { return };
    for entry in &entries {
        if let Err(error) = write(entry) {
            log::warn!(target: "orca::shell", "could not register the orca: link scheme: {error}");
            return;
        }
    }
}

/// Writes one value, if it does not stand there already.
fn write(entry: &Entry) -> windows_registry::Result<()> {
    let key = windows_registry::CURRENT_USER.create(&entry.key)?;
    if key.get_string(entry.name).is_ok_and(|text| text == entry.text) {
        return Ok(());
    }
    key.set_string(entry.name, &entry.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_quotes_the_program_and_the_address() {
        let entries = entries(Path::new(r"C:\Program Files\Orca\Orca.exe")).expect("entries");
        let command = entries.last().expect("command");
        assert_eq!(command.key, r"Software\Classes\orca\shell\open\command");
        assert_eq!(command.name, "");
        assert_eq!(command.text, r#""C:\Program Files\Orca\Orca.exe" "%1""#);
        assert!(entries.iter().any(|entry| entry.name == "URL Protocol" && entry.text.is_empty()));
        assert!(entries.iter().all(|entry| entry.key.starts_with(r"Software\Classes\orca")));
    }

    #[test]
    fn a_path_with_a_quotation_mark_is_refused() {
        assert_eq!(entries(Path::new("C:\\a\" \"b\\Orca.exe")), None);
        assert_eq!(entries(Path::new("")), None);
    }
}
