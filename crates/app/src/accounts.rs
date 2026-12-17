// <wtl> project: orca | file: crates/app/src/accounts.rs | author: watchthelight </wtl>
//! Signing a listener in to their own music service, so that Orca can search it and find the
//! tracks the other person adds.
//!
//! The sign-in happens in the listener's browser, with the authorization-code flow and PKCE
//! (`orca_catalog::AuthCodeSource`). Orca never sees a password and holds no client secret. What
//! it keeps is the refresh token, in the Windows Credential Manager under the Windows user.
//!
//! A service can be signed in to only when this build knows the client id of Orca's app at that
//! service. The id is not a secret. It is read from the environment when Orca starts
//! (`ORCA_SPOTIFY_CLIENT_ID`, `ORCA_TIDAL_CLIENT_ID`), or else it is the value those variables
//! had when the program was built.

use std::sync::{Arc, Mutex, PoisonError};

use orca_catalog::{
    AuthCodeSource, AuthConfig, Catalog, DEFAULT_SIGN_IN_WAIT, Library, PictureError, TidalCatalog,
    TokenSource, TokenStore, WindowsCredentialStore, discord_picture, discord_picture_stand_in,
    fetch_picture, tidal_picture_url,
};
use orca_protocol::ProviderKind;
use serde::Serialize;
use tokio::sync::Notify;
use windows::Foundation::Uri;
use windows::System::Launcher;
use windows::core::HSTRING;

use crate::players::Player;

/// How one service stands for the settings screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Account {
    pub player: Player,
    /// Reached through the player app, with no sign-in (Spotify, decision 0015). Then
    /// `signed_in` says whether the app runs with the port Orca opens.
    pub through_player: bool,
    /// Whether this build can sign in to the service at all.
    pub available: bool,
    pub signed_in: bool,
    /// A sign-in was started and the browser has not come back yet.
    pub waiting: bool,
}

/// Why a sign-in did not happen. The page has words for the first three and shows the detail
/// of the last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SignInFailure {
    /// This build has no client id for the service.
    Unavailable,
    /// Another sign-in waits for its browser.
    Busy,
    /// The listener gave up.
    Cancelled,
    Failed {
        detail: String,
    },
}

/// The sign-in of each service, shared by the settings commands and the start of a Pod. Only
/// TIDAL has one: Spotify is reached through the Spotify app (decision 0015), so its Web API,
/// which in development mode answers only the accounts on the dashboard's list, is not used.
#[derive(Debug, Default)]
pub struct Accounts {
    tidal: Option<AuthCodeSource>,
    /// The Discord sign-in, for the listener's Discord picture only (scope `identify`), with
    /// the stand-in address of a test machine when there is one.
    discord: Option<(AuthCodeSource, Option<String>)>,
    discord_waiting: Mutex<Option<Arc<Notify>>>,
    /// The sign-in that waits for its browser, and what ends the wait early.
    waiting: Mutex<Option<(Player, Arc<Notify>)>>,
}

impl Accounts {
    /// Reads the client ids and whatever was kept from an earlier sign-in. `quiet` leaves
    /// every service unavailable: a run with the stand-in players does not touch the
    /// credential store.
    pub fn open(quiet: bool) -> Self {
        let discord = discord_source(quiet);
        if quiet {
            return Self { discord, ..Self::default() };
        }
        let source = |config: AuthConfig| {
            let store: Arc<dyn TokenStore> = Arc::new(WindowsCredentialStore::new(config.provider));
            match AuthCodeSource::new(config, store) {
                Ok(source) => Some(source),
                Err(error) => {
                    log::warn!(target: "orca::shell", "sign-in is not available: {error}");
                    None
                }
            }
        };
        // A Spotify sign-in kept by an earlier version is of no use any more, and is deleted.
        if let Err(error) = WindowsCredentialStore::new(ProviderKind::Spotify).clear() {
            log::debug!(target: "orca::shell", "the old Spotify sign-in was not deleted: {error}");
        }
        Self {
            tidal: client_id("ORCA_TIDAL_CLIENT_ID", option_env!("ORCA_TIDAL_CLIENT_ID"))
                .map(AuthConfig::tidal)
                .and_then(source),
            waiting: Mutex::new(None),
            discord,
            discord_waiting: Mutex::new(None),
        }
    }

    /// How the Discord sign-in stands: whether this copy has one, and whether it is signed in
    /// or waits for the browser.
    pub fn discord_state(&self) -> DiscordAccount {
        DiscordAccount {
            available: self.discord.is_some(),
            signed_in: self.discord.as_ref().is_some_and(|(source, _)| source.is_signed_in()),
            waiting: self.discord_waiting.lock().unwrap_or_else(PoisonError::into_inner).is_some(),
        }
    }

    /// Opens Discord's sign-in page in the browser, asking for `identify` only, and waits for it.
    pub async fn discord_sign_in(&self) -> Result<(), SignInFailure> {
        let (source, _) = self.discord.as_ref().ok_or(SignInFailure::Unavailable)?;
        let stop = Arc::new(Notify::new());
        {
            let mut waiting = self.discord_waiting.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.is_some() {
                return Err(SignInFailure::Busy);
            }
            *waiting = Some(Arc::clone(&stop));
        }
        let outcome = async {
            let failed = |detail: String| SignInFailure::Failed { detail };
            let started = source.begin_sign_in().await.map_err(|error| failed(error.to_string()))?;
            open_in_browser(started.authorize_url()).map_err(failed)?;
            tokio::select! {
                done = started.finish(DEFAULT_SIGN_IN_WAIT) => done.map_err(|error| failed(error.to_string())),
                () = stop.notified() => Err(SignInFailure::Cancelled),
            }
        }
        .await;
        *self.discord_waiting.lock().unwrap_or_else(PoisonError::into_inner) = None;
        outcome
    }

    /// Forgets the Discord sign-in. The picture taken from it stays until another is chosen.
    pub async fn discord_sign_out(&self) -> Result<(), String> {
        match &self.discord {
            Some((source, _)) => source.sign_out().await.map_err(|error| error.to_string()),
            None => Ok(()),
        }
    }

    /// The listener's Discord picture as Discord has it now.
    pub async fn discord_picture(&self) -> Result<Vec<u8>, PictureError> {
        let (source, stand_in) = self.discord.as_ref().ok_or(PictureError::NotSignedIn)?;
        if !source.is_signed_in() {
            return Err(PictureError::NotSignedIn);
        }
        let tokens: Arc<dyn TokenSource> = Arc::new(source.clone());
        match stand_in {
            Some(base) => discord_picture_stand_in(tokens, base).await,
            None => discord_picture(tokens).await,
        }
    }

    fn source(&self, player: Player) -> Option<&AuthCodeSource> {
        match player {
            Player::Spotify
            | Player::YoutubeMusic
            | Player::Qobuz
            | Player::AppleMusic
            | Player::SoundCloud => None,
            Player::Tidal => self.tidal.as_ref(),
        }
    }

    fn waiting(&self) -> Option<(Player, Arc<Notify>)> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn list(&self) -> Vec<Account> {
        let waiting = self.waiting().map(|(player, _)| player);
        Player::ALL
            .into_iter()
            .map(|player| {
                let source = self.source(player);
                // Spotify, YouTube Music and Qobuz are signed in to in their own windows, not
                // in Orca.
                let through_player = matches!(
                    player,
                    Player::Spotify
                        | Player::YoutubeMusic
                        | Player::Qobuz
                        | Player::AppleMusic
                        | Player::SoundCloud
                );
                Account {
                    player,
                    through_player,
                    available: source.is_some() || through_player,
                    signed_in: source.is_some_and(AuthCodeSource::is_signed_in),
                    waiting: waiting == Some(player),
                }
            })
            .collect()
    }

    /// Opens the service's sign-in page in the listener's browser and waits for the browser to
    /// come back, for three minutes at most.
    pub async fn sign_in(&self, player: Player) -> Result<(), SignInFailure> {
        let source = self.source(player).ok_or(SignInFailure::Unavailable)?;
        let stop = Arc::new(Notify::new());
        {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.is_some() {
                return Err(SignInFailure::Busy);
            }
            *waiting = Some((player, Arc::clone(&stop)));
        }
        let outcome = async {
            let failed = |detail: String| SignInFailure::Failed { detail };
            let started =
                source.begin_sign_in().await.map_err(|error| failed(error.to_string()))?;
            open_in_browser(started.authorize_url()).map_err(failed)?;
            tokio::select! {
                done = started.finish(DEFAULT_SIGN_IN_WAIT) => {
                    done.map_err(|error| failed(error.to_string()))
                }
                () = stop.notified() => Err(SignInFailure::Cancelled),
            }
        }
        .await;
        *self.waiting.lock().unwrap_or_else(PoisonError::into_inner) = None;
        outcome
    }

    /// Ends the wait of a sign-in that was started. Its listener closes with it.
    pub fn cancel(&self) {
        if let Some((_, stop)) = self.waiting() {
            stop.notify_one();
        }
        if let Some(stop) =
            self.discord_waiting.lock().unwrap_or_else(PoisonError::into_inner).clone()
        {
            stop.notify_one();
        }
    }

    /// Forgets the listener at one service: the kept refresh token goes.
    pub async fn sign_out(&self, player: Player) -> Result<(), String> {
        match self.source(player) {
            Some(source) => source.sign_out().await.map_err(|error| error.to_string()),
            None => Ok(()),
        }
    }

    /// The profile picture of the listener's account at one service, as the service has it. The
    /// bytes are the original file, on one of the service's own image hosts.
    pub async fn picture(&self, player: Player) -> Result<Vec<u8>, PictureError> {
        if player == Player::Spotify {
            // The picture the Spotify app shows for its listener (decision 0015).
            if !orca_players::attach::reachable(ProviderKind::Spotify).await {
                return Err(PictureError::PlayerClosed);
            }
            let profile = crate::library::spotify_profile()
                .await
                .map_err(|error| PictureError::Network(error.to_string()))?;
            let address = profile.picture.ok_or(PictureError::NoPicture)?;
            return fetch_picture(&address).await;
        }
        if matches!(
            player,
            Player::YoutubeMusic | Player::Qobuz | Player::AppleMusic | Player::SoundCloud
        ) {
            return Err(PictureError::NoPicture);
        }
        let source = self.source(player).filter(|s| s.is_signed_in());
        let tokens: Arc<dyn TokenSource> =
            Arc::new(source.ok_or(PictureError::NotSignedIn)?.clone());
        let address = match player {
            Player::Spotify
            | Player::YoutubeMusic
            | Player::Qobuz
            | Player::AppleMusic
            | Player::SoundCloud => {
                return Err(PictureError::PlayerClosed);
            }
            Player::Tidal => tidal_picture_url(tokens).await?,
        };
        fetch_picture(&address).await
    }

    /// The sign-in of `player`, when the listener is signed in.
    pub(crate) fn signed_in_source(&self, player: Player) -> Option<&AuthCodeSource> {
        self.source(player).filter(|source| source.is_signed_in())
    }

    /// The listener's library at `player`, on their own sign-in.
    pub(crate) fn library_of(&self, player: Player) -> Option<Arc<dyn Library>> {
        let tokens: Arc<dyn TokenSource> = Arc::new(self.signed_in_source(player)?.clone());
        let library: Arc<dyn Library> = match player {
            Player::Spotify
            | Player::YoutubeMusic
            | Player::Qobuz
            | Player::AppleMusic
            | Player::SoundCloud => {
                return None;
            }
            Player::Tidal => Arc::new(TidalCatalog::new(tokens).ok()?),
        };
        Some(library)
    }

    /// The catalog of `provider` on the listener's own sign-in, when there is one.
    pub fn catalog(&self, provider: ProviderKind) -> Option<Arc<dyn Catalog>> {
        let (player, source) = match provider {
            ProviderKind::Tidal => (Player::Tidal, self.tidal.as_ref()?),
            _ => return None,
        };
        if !source.is_signed_in() {
            return None;
        }
        let tokens: Arc<dyn TokenSource> = Arc::new(source.clone());
        let catalog: Arc<dyn Catalog> = match player {
            Player::Spotify
            | Player::YoutubeMusic
            | Player::Qobuz
            | Player::AppleMusic
            | Player::SoundCloud => {
                return None;
            }
            Player::Tidal => Arc::new(TidalCatalog::new(tokens).ok()?),
        };
        Some(catalog)
    }
}

/// How the Discord sign-in stands, for Settings and the intro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DiscordAccount {
    pub available: bool,
    pub signed_in: bool,
    pub waiting: bool,
}

/// The Discord sign-in, when this copy has Orca's Discord app id (the one the Discord status
/// uses). A debug build in a test machine can be pointed at a stand-in on this computer with
/// `ORCA_DEV_DISCORD=http://127.0.0.1:<port>`; it keeps its sign-in apart from a real one. A
/// quiet start has a Discord sign-in only with a stand-in.
fn discord_source(quiet: bool) -> Option<(AuthCodeSource, Option<String>)> {
    let id = client_id("ORCA_DISCORD_CLIENT_ID", option_env!("ORCA_DISCORD_CLIENT_ID"))?;
    let config = AuthConfig::discord(id);
    #[cfg(debug_assertions)]
    if let Some(base) =
        std::env::var("ORCA_DEV_DISCORD").ok().filter(|b| b.starts_with("http://127.0.0.1:"))
    {
        let store: Arc<dyn TokenStore> =
            Arc::new(WindowsCredentialStore::named("discord-stand-in"));
        return AuthCodeSource::discord_stand_in(config, &base, store)
            .ok()
            .map(|source| (source, Some(base)));
    }
    if quiet {
        return None;
    }
    let store: Arc<dyn TokenStore> = Arc::new(WindowsCredentialStore::named("discord"));
    match AuthCodeSource::discord(config, store) {
        Ok(source) => Some((source, None)),
        Err(error) => {
            log::warn!(target: "orca::shell", "the Discord sign-in is not available: {error}");
            None
        }
    }
}

/// The client id from the environment of this run, or else the one the build was given.
fn client_id(variable: &str, built_in: Option<&'static str>) -> Option<String> {
    std::env::var(variable)
        .ok()
        .or_else(|| built_in.map(str::to_owned))
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty())
}

/// Hands an address to Windows, which opens it in the listener's browser. The address is one
/// this program built for a service's sign-in page, never one that came from outside.
pub(crate) fn open_in_browser(address: &str) -> Result<(), String> {
    let launched = Uri::CreateUri(&HSTRING::from(address))
        .and_then(|link| Launcher::LaunchUriAsync(&link))
        .and_then(|launch| launch.join())
        .map_err(|error| error.to_string())?;
    if launched { Ok(()) } else { Err("Windows did not open the browser".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_client_id_counts_as_none() {
        assert_eq!(client_id("ORCA_TEST_NO_SUCH_VARIABLE", None), None);
        assert_eq!(client_id("ORCA_TEST_NO_SUCH_VARIABLE", Some("  ")), None);
        assert_eq!(client_id("ORCA_TEST_NO_SUCH_VARIABLE", Some(" abc ")), Some("abc".into()));
    }

    #[tokio::test]
    async fn a_quiet_start_offers_no_sign_in_and_no_catalog() {
        let accounts = Accounts::open(true);
        let list = accounts.list();
        assert_eq!(list.len(), 6);
        // Spotify, YouTube Music, Qobuz, Apple Music and SoundCloud go through their own windows and have no
        // sign-in in Orca; TIDAL's is off in a quiet start.
        let tidal = list.iter().find(|a| a.player == Player::Tidal).expect("tidal");
        assert!(!tidal.available && !tidal.signed_in && !tidal.through_player);
        let spotify = list.iter().find(|a| a.player == Player::Spotify).expect("spotify");
        assert!(spotify.through_player && !spotify.signed_in);
        let youtube = list.iter().find(|a| a.player == Player::YoutubeMusic).expect("youtube");
        assert!(youtube.through_player && youtube.available && !youtube.signed_in);
        assert_eq!(accounts.sign_in(Player::Spotify).await, Err(SignInFailure::Unavailable));
        assert_eq!(accounts.sign_in(Player::YoutubeMusic).await, Err(SignInFailure::Unavailable));
        assert_eq!(accounts.picture(Player::YoutubeMusic).await, Err(PictureError::NoPicture));
        let qobuz = list.iter().find(|a| a.player == Player::Qobuz).expect("qobuz");
        assert!(qobuz.through_player && qobuz.available && !qobuz.signed_in);
        assert_eq!(accounts.sign_in(Player::Qobuz).await, Err(SignInFailure::Unavailable));
        assert_eq!(accounts.picture(Player::Qobuz).await, Err(PictureError::NoPicture));
        let apple = list.iter().find(|a| a.player == Player::AppleMusic).expect("apple music");
        assert!(apple.through_player && apple.available && !apple.signed_in);
        assert_eq!(accounts.sign_in(Player::AppleMusic).await, Err(SignInFailure::Unavailable));
        assert_eq!(accounts.picture(Player::AppleMusic).await, Err(PictureError::NoPicture));
        let cloud = list.iter().find(|a| a.player == Player::SoundCloud).expect("soundcloud");
        assert!(cloud.through_player && cloud.available && !cloud.signed_in);
        assert_eq!(accounts.sign_in(Player::SoundCloud).await, Err(SignInFailure::Unavailable));
        assert_eq!(accounts.picture(Player::SoundCloud).await, Err(PictureError::NoPicture));
        assert!(accounts.catalog(ProviderKind::Tidal).is_none());
        assert_eq!(accounts.sign_out(Player::Tidal).await, Ok(()));
        assert_eq!(accounts.picture(Player::Tidal).await, Err(PictureError::NotSignedIn));
    }

    /// One search on each sign-in that Orca keeps on this machine. It wants both client ids in
    /// the environment. Run it only while no copy of Orca runs: a service may hand out a new
    /// sign-in when the kept one is used, and a running copy would be left holding the old one.
    /// It prints how many tracks came back and the first title, and never a token.
    #[tokio::test]
    #[ignore = "uses the sign-in kept on this machine and calls the live services"]
    async fn live_search_on_the_kept_sign_in() {
        let accounts = Accounts::open(false);
        let mut failed = Vec::new();
        for provider in [ProviderKind::Spotify, ProviderKind::Tidal] {
            let Some(catalog) = accounts.catalog(provider) else {
                eprintln!("LIVE {provider:?}: no sign-in kept, not searched");
                failed.push(provider);
                continue;
            };
            let started = std::time::Instant::now();
            match catalog.search("Subwoofer Lullaby C418", 5).await {
                Ok(found) => eprintln!(
                    "LIVE {provider:?}: {} tracks in {} ms, first {:?}",
                    found.len(),
                    started.elapsed().as_millis(),
                    found.first().map(|hit| hit.track.title.as_str())
                ),
                Err(error) => {
                    eprintln!("LIVE {provider:?}: no answer to use: {error}");
                    failed.push(provider);
                }
            }
        }
        assert!(failed.is_empty(), "no search on the sign-in for {failed:?}");
    }
}
