// <wtl> project: orca | file: apps/native/src/installation.rs | author: watchthelight </wtl>
//! The registered copy has a separate update offer from the running program in Settings.

use orca_app::InstallationState;
use orca_app::update::UpdateState;
use orca_interface::screens::installation::{CHECK, CopyState, INSTALL, Installation, REMOVE};
use orca_interface::screens::settings_panes::{Update, words};
use orca_ui::anim::Key;

use crate::inbox::Msg;
use crate::shell::Shell;
use crate::words::{CANCEL, Words};

type Reading = Result<Option<InstallationState>, String>;

#[derive(Debug)]
pub enum Reply {
    Read(u64, Reading),
    Checked(u64, Result<UpdateState, String>),
    Failed(String, Reading),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Install,
    Update(String),
    Remove,
}

impl Change {
    fn progress(&self) -> String {
        match self {
            Self::Install => "Installing Orca".into(),
            Self::Update(version) => words::installing_update(version),
            Self::Remove => "Uninstalling Orca".into(),
        }
    }

    fn failed(&self, reason: &str) -> String {
        match self {
            Self::Install => format!("Couldn't install Orca: {reason}"),
            Self::Update(_) => {
                format!("The new version wasn't installed: {reason}. This version keeps running.")
            }
            Self::Remove => format!("Couldn't uninstall Orca: {reason}"),
        }
    }
}

#[derive(Default)]
pub struct Manager {
    pub view: Installation,
    pub question: Option<Change>,
    pub updating: bool,
    page: Option<u64>,
    generation: u64,
}

impl Manager {
    pub fn words(&self) -> Words {
        match &self.question {
            Some(Change::Update(version)) => Words {
                title: "Update the installed copy?".into(),
                line: format!("Orca will verify version {version} and restart from the updated installation."),
                confirm: format!("Update to {version}"),
                cancel: CANCEL,
            },
            _ => Words {
                title: "Uninstall Orca?".into(),
                line: "Orca will close and remove the installed app and its shortcuts. Your profile and settings will stay on this PC.".into(),
                confirm: "Uninstall Orca".into(),
                cancel: CANCEL,
            },
        }
    }

    fn read(&mut self, reading: Reading) {
        self.view.copy = match reading {
            Ok(Some(InstallationState { version: Some(version) })) => CopyState::Installed(version),
            Ok(Some(_)) => CopyState::Portable,
            Ok(None) => CopyState::Hidden,
            Err(error) => {
                self.view.notice = Some(error);
                CopyState::Hidden
            }
        };
    }

    pub fn reply(&mut self, reply: Reply) {
        match reply {
            Reply::Read(generation, reading) => {
                if self.generation == generation {
                    self.read(reading);
                }
            }
            Reply::Failed(message, reading) => {
                self.view.busy = false;
                self.updating = false;
                self.view.notice = Some(message);
                self.read(reading);
            }
            Reply::Checked(generation, result) => {
                self.view.busy = false;
                // An answer for a page the user left must not open a dialog elsewhere.
                if self.generation != generation {
                    self.view.notice = None;
                    return;
                }
                self.view.notice = match result {
                    Ok(found) => {
                        self.view.copy = CopyState::Installed(found.current);
                        match found.latest {
                            None => Some("The installed copy is up to date.".into()),
                            Some(_) if !found.installable => {
                                Some(words::UPDATE_NOT_IN_DEBUG.into())
                            }
                            Some(version) => {
                                self.question = Some(Change::Update(version));
                                None
                            }
                        }
                    }
                    Err(error) => Some(format!("Couldn't check for updates: {error}. Try again.")),
                };
            }
        }
    }
}

impl Shell {
    /// As in the web interface, read the registration when the controls appear.
    pub fn installation_page(&mut self, page: Option<u64>) {
        let manager = &mut self.installation;
        if manager.page == page {
            return;
        }
        manager.page = page;
        manager.generation += 1;
        manager.question = None;
        if manager.view.busy {
            return;
        }
        manager.view.notice = None;
        if page.is_some() {
            let generation = manager.generation;
            manager.view.copy = CopyState::Hidden;
            self.spawn(move |core, inbox| {
                Box::pin(async move {
                    inbox.post(Msg::Installation(Reply::Read(
                        generation,
                        core.installation_state(),
                    )));
                })
            });
        }
    }

    pub fn installation_key(&mut self, key: Key) -> bool {
        if !matches!(key, INSTALL | CHECK | REMOVE) {
            return false;
        }
        if self.installation.view.busy
            || self.overlay().is_some()
            || self.starting.is_some()
            || self.view.is_some()
            || self.closing
            || self.abandoned
        {
            return true;
        }
        match (&self.installation.view.copy, key) {
            (CopyState::Portable, INSTALL) => self.change_copy(Change::Install),
            (CopyState::Installed(_), REMOVE) => self.installation.question = Some(Change::Remove),
            (CopyState::Installed(_), CHECK) => {
                self.installation.view.busy = true;
                self.installation.view.notice = Some(words::CHECKING_UPDATES.into());
                let generation = self.installation.generation;
                self.spawn(move |core, inbox| {
                    Box::pin(async move {
                        let result = core.update_check(true).await;
                        if result.is_err() {
                            inbox.post(Msg::Installation(Reply::Read(
                                generation,
                                core.installation_state(),
                            )));
                        }
                        inbox.post(Msg::Installation(Reply::Checked(generation, result)));
                    })
                });
            }
            _ => {}
        }
        true
    }

    pub fn installation_answer(&mut self, yes: bool) {
        if let Some(change) = self.installation.question.take()
            && yes
        {
            self.change_copy(change);
        }
    }

    fn change_copy(&mut self, change: Change) {
        if matches!(self.update, Update::Installing { .. }) {
            self.installation.view.notice = Some("An update is already in progress.".into());
            return;
        }
        self.installation.view.busy = true;
        self.installation.updating = matches!(change, Change::Update(_));
        self.installation.view.notice = Some(change.progress());
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = match change {
                    Change::Install => core.install_orca(),
                    Change::Remove => core.uninstall_orca(),
                    Change::Update(_) => core.update_install(Some(false), true).await,
                };
                // Successful changes close the window. Re-read after failure in case another
                // process changed the registration while the question was open.
                if let Err(error) = result {
                    inbox.post(Msg::Installation(Reply::Failed(
                        change.failed(&error),
                        core.installation_state(),
                    )));
                }
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_check_cannot_open_an_update_question_on_another_page() {
        let mut manager = Manager { generation: 2, ..Manager::default() };
        manager.view.busy = true;
        let mut state = UpdateState {
            current: "3.0.0".into(),
            latest: Some("3.1.0".into()),
            installable: true,
        };
        manager.reply(Reply::Checked(1, Ok(state.clone())));
        assert!(manager.question.is_none());
        assert!(!manager.view.busy);
        state.latest = None;
        manager.reply(Reply::Checked(2, Ok(state)));
        assert_eq!(manager.view.notice.as_deref(), Some("The installed copy is up to date."));
        assert_eq!(manager.view.copy, CopyState::Installed("3.0.0".into()));
    }

    #[test]
    fn a_failed_change_refreshes_the_registration_and_allows_retry() {
        let mut manager = Manager::default();
        manager.view.busy = true;
        manager.reply(Reply::Failed(
            Change::Remove.failed("in use"),
            Ok(Some(InstallationState { version: None })),
        ));
        assert_eq!(manager.view.copy, CopyState::Portable);
        assert!(!manager.view.busy);
        assert_eq!(manager.view.notice.as_deref(), Some("Couldn't uninstall Orca: in use"));
        manager.reply(Reply::Read(0, Err("registration unavailable".into())));
        assert_eq!(manager.view.copy, CopyState::Hidden);
        assert_eq!(manager.view.notice.as_deref(), Some("registration unavailable"));
    }
}
