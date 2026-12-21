// <wtl> project: orca | file: apps/native/src/more_picture.rs | author: watchthelight </wtl>
//! Profile's picture (ui/PictureChoice.svelte): take the profile picture of a music account or
//! of Discord, shrink it to the small WebP the protocol allows (picture.rs), keep it, and tell
//! the Pod and friends; or put the color back. Every call that waits on a service or on the
//! disk runs off the window's thread and comes back as a `Reply::Picture`. No Discord client
//! secret is kept anywhere: the sign-in is the program library's (a PKCE sign-in with the app's
//! public id), and the picture comes from the library's own `discord_picture`.

use orca_app::accounts::SignInFailure;
use orca_app::avatar::Source;
use orca_app::players::Player;
use orca_interface::screens::settings::picture::{
    Busy, DiscordBusy, DiscordChoice, Service, keys, words,
};
use orca_ui::anim::{Key, sub};

use crate::inbox::Msg;
use crate::more_pages::Reply;
use crate::picture;
use crate::pictures;
use crate::shell::{Shell, display_name};

/// A kept picture: where it came from, the file and its pixels.
#[derive(Debug)]
pub struct Kept {
    pub from: Option<String>,
    pub bytes: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub rgba: Vec<u8>,
}

/// What a call of the picture choices came back with.
#[derive(Debug)]
pub enum Pic {
    /// The kept picture as it was read when Settings opened.
    Loaded(crate::more_liminal::PictureJob, Option<Kept>),
    /// A picture was asked for, from `discord` or from the service called `service`.
    Chosen { discord: bool, service: String, result: Result<Kept, String> },
    /// The color was put back.
    Cleared(Result<(), String>),
    /// Discord was signed out of.
    DiscordOut(Result<(), String>),
    /// The picture of the member who is fronting in Liminal was taken from `address`
    /// (more_liminal.rs).
    Liminal { job: crate::more_liminal::PictureJob, address: String, result: Result<Kept, String> },
    /// The listener's own picture was put back in place of a member's.
    Restored(crate::more_liminal::PictureJob, Option<Kept>),
}

/// The name a source goes by.
pub(crate) fn source_name(source: Source) -> &'static str {
    match source {
        Source::Spotify => "Spotify",
        Source::Tidal => "TIDAL",
        Source::Discord => "Discord",
        Source::Liminal => "Liminal",
    }
}

fn source_key(name: &str) -> &'static str {
    match name {
        "Spotify" => "spotify",
        "TIDAL" => "tidal",
        "Liminal" => "liminal",
        _ => "discord",
    }
}

/// Why a Discord sign-in did not give a picture, as `failed` of strings/picture.ts takes it.
fn sign_in_why(failure: &SignInFailure) -> String {
    match failure {
        SignInFailure::Cancelled => "cancelled".into(),
        SignInFailure::Busy => "busy".into(),
        SignInFailure::Unavailable => "unavailable".into(),
        SignInFailure::Failed { detail } => detail.clone(),
    }
}

/// Shrinks `original` and keeps it as the picture from `name`. CPU work: off the window's thread.
pub(crate) fn keep(core: &orca_app::App, name: &str, original: Vec<u8>) -> Result<Kept, String> {
    let bytes = picture::shrink(&original)?;
    core.avatar_save(source_key(name), &bytes)?;
    let (width, height, rgba) = pictures::decode(&bytes).ok_or("the picture reads back wrong")?;
    Ok(Kept { from: Some(name.to_owned()), bytes, width, height, rgba })
}

impl Shell {
    /// Reads the kept picture, as Settings opens.
    pub fn read_picture(&mut self) {
        self.more.beyond.picture.ready = false;
        let job = self.more.followed.job.clone();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let kept = tokio::task::spawn_blocking(move || {
                    let saved = core.avatar_get()?;
                    let (width, height, rgba) = pictures::decode(&saved.bytes)?;
                    let from = saved.source.map(|source| source_name(source).to_owned());
                    Some(Kept { from, bytes: saved.bytes, width, height, rgba })
                })
                .await
                .ok()
                .flatten();
                inbox.post(Msg::More(Reply::Picture(Box::new(Pic::Loaded(job, kept)))));
            })
        });
    }

    /// What the choices show of the accounts, as they stand now. Cheap: called as the screen is
    /// built.
    pub fn sync_picture(&mut self) {
        let discord = self.core.discord_account();
        let view = &mut self.more.beyond.picture;
        view.services = self
            .accounts
            .iter()
            .filter(|account| matches!(account.player, Player::Spotify | Player::Tidal))
            .map(|account| Service {
                name: display_name(account.player).to_owned(),
                available: account.available || account.through_player,
                signed_in: account.signed_in,
            })
            .collect();
        view.discord =
            Some(DiscordChoice { available: discord.available, signed_in: discord.signed_in });
        if discord.waiting && view.discord_busy.is_none() {
            view.discord_busy = Some(DiscordBusy::Connect);
        }
    }

    /// The player behind the button at `index` of the service list.
    fn service_at(&self, index: usize) -> Option<Player> {
        self.accounts
            .iter()
            .filter(|account| matches!(account.player, Player::Spotify | Player::Tidal))
            .nth(index)
            .map(|account| account.player)
    }

    /// A press in the picture choices. Whether it was one.
    pub fn picture_key(&mut self, pressed: Key) -> bool {
        let view = &self.more.beyond.picture;
        if pressed == keys::COLOR {
            if view.busy.is_none() {
                self.more.beyond.picture.busy = Some(Busy::Color);
                self.spawn(|core, inbox| {
                    Box::pin(async move {
                        let result = core.avatar_clear();
                        inbox.post(Msg::More(Reply::Picture(Box::new(Pic::Cleared(result)))));
                    })
                });
            }
            return true;
        }
        if pressed == keys::DISCORD_OUT {
            if view.discord_busy.is_none() {
                self.more.beyond.picture.discord_busy = Some(DiscordBusy::SignOut);
                self.spawn(|core, inbox| {
                    Box::pin(async move {
                        let result = core.discord_sign_out().await;
                        inbox.post(Msg::More(Reply::Picture(Box::new(Pic::DiscordOut(result)))));
                    })
                });
            }
            return true;
        }
        if pressed == keys::DISCORD {
            self.discord_pressed();
            return true;
        }
        for index in 0..2u64 {
            if pressed == sub(keys::USE, index) {
                self.service_pressed(index as usize);
                return true;
            }
        }
        false
    }

    fn service_pressed(&mut self, index: usize) {
        let Some(player) = self.service_at(index) else { return };
        let signed_in = self.accounts.iter().any(|a| a.player == player && a.signed_in);
        if !signed_in {
            self.sign_in(player);
            return;
        }
        let view = &mut self.more.beyond.picture;
        if view.busy.is_some() {
            return;
        }
        view.busy = Some(Busy::Service(index));
        view.notice = None;
        let name = display_name(player).to_owned();
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let result = match core.account_picture(player).await {
                    Ok(original) => {
                        let (c, n) = (core.clone(), name.clone());
                        tokio::task::spawn_blocking(move || keep(&c, &n, original))
                            .await
                            .unwrap_or_else(|error| Err(error.to_string()))
                    }
                    Err(why) => Err(why),
                };
                let pic = Pic::Chosen { discord: false, service: name, result };
                inbox.post(Msg::More(Reply::Picture(Box::new(pic))));
            })
        });
    }

    /// Discord's button: connect (signing in first when need be) and take the picture, or take
    /// it again when it is the one in use.
    fn discord_pressed(&mut self) {
        let view = &mut self.more.beyond.picture;
        if view.discord_busy.is_some() || view.busy.is_some() {
            return;
        }
        let refresh = view.from.as_deref() == Some("Discord") && view.image.is_some();
        view.discord_busy = Some(if refresh { DiscordBusy::Refresh } else { DiscordBusy::Connect });
        view.discord_notice = None;
        self.spawn(move |core, inbox| {
            Box::pin(async move {
                let mut result = Err(String::new());
                let mut ready = core.discord_account().signed_in;
                if !ready {
                    match core.discord_sign_in().await {
                        Ok(()) => ready = true,
                        Err(failure) => result = Err(sign_in_why(&failure)),
                    }
                }
                if ready {
                    result = match core.discord_picture().await {
                        Ok(original) => {
                            let c = core.clone();
                            tokio::task::spawn_blocking(move || keep(&c, "Discord", original))
                                .await
                                .unwrap_or_else(|error| Err(error.to_string()))
                        }
                        Err(why) => Err(why),
                    };
                }
                let pic = Pic::Chosen { discord: true, service: "Discord".into(), result };
                inbox.post(Msg::More(Reply::Picture(Box::new(pic))));
            })
        });
    }

    /// The picture is the one in the Pod and with the friends service now.
    fn picture_changed(&mut self, bytes: Option<&[u8]>) {
        self.felt_at("picture", "Saved");
        self.tell_friends();
        if self.in_live_pod() {
            let image = bytes.map(|bytes| bytes.to_vec());
            self.send(serde_json::json!({"do": "set_picture", "image": image}));
        }
    }

    /// The picture is the one in the Pod and with the friends service now, without a word of it
    /// in Settings: a Liminal member's picture changes with the front.
    pub(crate) fn picture_applied(&mut self, bytes: Option<&[u8]>) {
        self.tell_friends();
        if self.in_live_pod() {
            let image = bytes.map(|bytes| bytes.to_vec());
            self.send(serde_json::json!({"do": "set_picture", "image": image}));
        }
    }

    /// What a picture call came back with.
    pub fn picture_reply(&mut self, pic: Pic) {
        match pic {
            Pic::Liminal { job, address, result } => {
                if job.current() {
                    self.liminal_picture_reply(&address, result);
                }
            }
            Pic::Restored(job, kept) => {
                if job.current() {
                    self.liminal_restored(kept);
                }
            }
            Pic::Loaded(job, kept) => {
                if !job.current() {
                    // A source change overtook this Settings read.
                    self.read_picture();
                    return;
                }
                let view = &mut self.more.beyond.picture;
                view.ready = true;
                match kept {
                    Some(kept) => {
                        view.image = pictures::image(kept.width, kept.height, &kept.rgba);
                        view.from = kept.from;
                    }
                    None => {
                        view.image = None;
                        view.from = None;
                    }
                }
            }
            Pic::Chosen { discord, service, result } => {
                let view = &mut self.more.beyond.picture;
                view.busy = None;
                view.discord_busy = None;
                match result {
                    Ok(kept) => {
                        view.image = pictures::image(kept.width, kept.height, &kept.rgba);
                        view.from = kept.from.clone();
                        view.notice = None;
                        if discord {
                            view.discord_notice = Some((words::DISCORD_REFRESHED.into(), false));
                        }
                        self.picture_changed(Some(&kept.bytes));
                    }
                    Err(why) => {
                        let said = words::failed(&service, &why);
                        if discord {
                            if why != "cancelled" {
                                view.discord_notice = Some((said, true));
                            }
                        } else {
                            view.notice = Some(said);
                        }
                    }
                }
            }
            Pic::Cleared(result) => {
                let view = &mut self.more.beyond.picture;
                view.busy = None;
                if result.is_ok() {
                    view.image = None;
                    view.from = None;
                    self.picture_changed(None);
                } else if let Err(why) = result {
                    view.notice = Some(format!("The picture could not be removed ({why})."));
                }
            }
            Pic::DiscordOut(result) => {
                let view = &mut self.more.beyond.picture;
                view.discord_busy = None;
                if let Err(why) = result {
                    view.discord_notice =
                        Some((format!("Sign-out from Discord failed ({why}). Try again."), true));
                }
            }
        }
    }
}
