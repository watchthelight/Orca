// <wtl> project: orca | file: crates/interface/src/confirm.rs | author: watchthelight </wtl>
//! The moment a success is felt in Settings (ui/Confirm.svelte, strings/confirm.ts): "Saved" or
//! "Signed in to Spotify" beside the heading of the group that was changed. The program tells
//! which group and how far into the moment it is before it builds the screen, and the headings
//! ask for their own chip. A group the program did not name gets nothing.

use std::cell::RefCell;

use orca_ui::tree::Node;

use crate::controls::Ui;

/// What was last felt: the group's name in the page (`at`), the words, and how far into the
/// moment it is in milliseconds.
#[derive(Clone, Debug)]
pub struct Felt {
    pub at: &'static str,
    pub said: String,
    pub ms: f32,
}

thread_local! {
    static FELT: RefCell<Option<Felt>> = const { RefCell::new(None) };
}

/// Sets what is felt for the screen that is built next (`None`: nothing).
pub fn set(felt: Option<Felt>) {
    FELT.with(|cell| *cell.borrow_mut() = felt);
}

/// The chip for the group called `at`, while its moment runs.
pub fn chip(ui: &Ui, at: &str) -> Option<Node> {
    FELT.with(|cell| {
        let felt = cell.borrow();
        let felt = felt.as_ref().filter(|felt| felt.at == at)?;
        Some(crate::screens::intro::confirm_chip(ui, &felt.said, felt.ms))
    })
}

/// The chip of a group whose name is the category's own (the page puts its chip at the right
/// end of the category's title row): the one of any of `ats`.
pub fn chip_of_any(ui: &Ui, ats: &[&str]) -> Option<Node> {
    ats.iter().find_map(|at| chip(ui, at))
}

#[cfg(test)]
mod tests {
    use super::{Felt, set};

    #[test]
    fn what_is_set_is_the_only_one_asked_for() {
        set(Some(Felt { at: "name", said: "Saved".into(), ms: 10.0 }));
        super::FELT.with(|cell| assert_eq!(cell.borrow().as_ref().map(|f| f.at), Some("name")));
        set(None);
        super::FELT.with(|cell| assert!(cell.borrow().is_none()));
    }
}
