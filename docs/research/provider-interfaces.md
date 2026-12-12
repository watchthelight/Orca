<!-- <wtl> project: orca | file: docs/research/provider-interfaces.md | author: watchthelight </wtl> -->

# Provider interfaces and terms: Spotify and TIDAL

Research gate G0, dated 2026-12-11. Scope: which official interfaces Spotify and TIDAL offer to third parties, and what their developer terms say.

Headline finding 1: Spotify's Web API can observe and control playback for a two-person private app (play, pause, seek, next, previous, load by URI, queue read and add, ISRC), at the cost of a Premium app owner and a 5-user cap. TIDAL has an official playback-control API (`userPlaybackStates`, `playQueues`, `installations`), but every one of those endpoints is tier `INTERNAL` and cannot be called by a third-party app. TIDAL's only open playback route is previews. Connect is limited to device partners. Live tests on 2026-12-11 then showed that the TIDAL desktop app can be driven from outside through the Windows media controls and its registered link scheme, which is the route Orca uses (see [provider-capabilities.md](provider-capabilities.md)).

Headline finding 2: both providers' developer terms contain clauses that a Spotify plus TIDAL bridge may conflict with. TIDAL's are the stricter: they prohibit integrating TIDAL content with another service, transferring data to another service, and analyzing TIDAL content. Spotify's III.5 and III.9 are close equivalents, with a Grey status for metadata-only use. The project owner has to decide on these (see "Open decisions for the project owner").

## Spotify

### Official interfaces: Web API player endpoints

The Player reference lists 15 endpoints: Get Playback State, Transfer Playback, Get Available Devices, Get Currently Playing, Start/Resume, Pause, Skip Next, Skip Previous, Seek To Position, Set Repeat, Set Volume, Toggle Shuffle, Get Recently Played, Get Queue and Add Item to Queue. Reference: https://developer.spotify.com/documentation/web-api/reference/get-the-users-currently-playing-track

- Start/Resume takes `uris`, `context_uri`, `offset`, `position_ms` and `device_id`. It needs scope `user-modify-playback-state`. The docs say "This API only works for users who have Spotify Premium." Source: https://developer.spotify.com/documentation/web-api/reference/start-a-users-playback
- Premium for the other endpoints was not verified per endpoint. The read endpoints (state, currently playing) document no Premium requirement. The control endpoints are assumed Premium-only (UNVERIFIED per endpoint).
- The February 2026 changelog does not list any Player endpoint as removed. Source: https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide

### Timing from GET /me/player

- The response has `timestamp`, documented as "Unix Millisecond Timestamp when playback state was last changed (play, pause, skip, scrub, new song, etc.)". It also has `progress_ms`, "Progress into the currently playing track or episode", which is nullable. Source: https://developer.spotify.com/documentation/web-api/reference/get-information-about-the-users-current-playback
- Spotify publishes no accuracy or staleness figure (UNVERIFIED).
- Working assumption: `progress_ms` is valid at `timestamp`, so a client extrapolates from it. Polling is required because no push is offered.

### Search and identifiers

- The Search `limit` maximum fell from 50 to 10, and the default from 20 to 5. Source: https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide
- `external_ids` was removed from track and album objects in February 2026 and restored in March 2026: "The external_ids field is restored on albums and tracks after its removal in February 2026." Source: https://developer.spotify.com/documentation/web-api/references/changes/march-2026
- A `q=isrc:<code>` filter on the public Search endpoint is UNVERIFIED in the docs. It is the long-documented behaviour. The local Attune notes (not a primary source) report `isrc:` working through the desktop client's internal GraphQL search. Local file: `.research/attune/PROVIDER_ADAPTERS.md` (repo-relative).

### Access tiers, app registration and user limits

- Rename (2026-12-08): "Apps previously in Development Mode are now in the Personal Tier." "Extended Quota Access is now Business Tier." Source: https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers
- User cap: "The app owner and up to five other Spotify users you add in User Management." Source: https://developer.spotify.com/documentation/web-api/concepts/access-tiers
- Premium: "The app owner needs Spotify Premium." The February post says Premium is required for Development Mode. Source: https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security
- Test users: a Spotify moderator says only the owner needs Premium, but this came from a forum summary, not a primary page (UNVERIFIED). The Spotify-side user would be the app owner, so the point does not affect Orca.
- An individual can still create an app, for personal, non-commercial use. The cap was one Client ID per developer from February 2026, raised to 25 in July 2026. Source: https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates
- Business tier: the 250K monthly-active-user requirement is gone. "any registered business can apply, subject to Know Your Business (KYB) verification." Source: https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers
- Endpoint restrictions on the Personal tier: the February 2026 post said new Client IDs get "a smaller set of supported endpoints". Spotify postponed endpoint changes for existing apps and has not published the new date. Removed in February 2026: batch GETs (`/tracks`, `/albums` and similar), artist top tracks, new releases, browse categories, and `GET /users/{id}`. Some playlist and library endpoints were renamed. Source: https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security

### Auth flows and redirect rules

Source for the redirect rules: https://developer.spotify.com/documentation/web-api/concepts/redirect_uri

- Loopback HTTP is allowed with an explicit IP and port, such as `http://127.0.0.1:8000/callback` or `http://[::1]:8000/callback`.
- "localhost is not allowed."
- In PKCE requests only, any port works if the path matches a registered loopback URI.
- Custom schemes such as `my-app-login://callback` are allowed for desktop apps.
- PKCE without a client secret: the auth-flow page was not re-fetched for this record (UNVERIFIED). The redirect-URI page treats PKCE as the standard desktop route.

### Rate limits

A 429 with `Retry-After` is a normal rate limit. A 429 with `"reason": "QUOTA_EXCEEDED"` is a quota error: the client stops and does not retry automatically. Bucket sizes are unpublished. Source: https://developer.spotify.com/documentation/web-api/concepts/rate-limits

Since July 2026, personal-tier quota is counted per developer account, not per Client ID. Source: https://developer.spotify.com/blog/2026-07-23-web-api-quota-updates

### Local desktop control, Soloist and Web Playback SDK

- No official local API was found for the installed Spotify desktop client. The official route is the Web API (Connect).
- Spotify Soloist (new, official) is a headless Connect client for Linux, Apple Silicon Mac and x86_64 Windows. It appears as a Connect device. Playback goes through WASAPI on Windows. Sources: https://developer.spotify.com/blog/2026-08-13-introducing-spotify-soloist and https://developer.spotify.com/documentation/soloist/concepts/overview
  - Local WebSocket API: opt-in via `--ws 127.0.0.1:PORT`, with no authentication, TLS or Origin check. Source: https://developer.spotify.com/documentation/soloist/reference/websocket-api
  - Commands: `play` (optional `uri`), `pause`, `skip_next`, `skip_prev`, `seek` (`position_ms`), `set_volume`, `set_shuffle`, `set_repeat_*`, `add_to_queue` (track URIs only), `get_queue`, `activate` and `deactivate`.
  - Events: `position_sync` (`position_ms`, `timestamp_ms`, `speed`), `track_changed`, `playback_changed`, `queue_changed` and others.
  - Metadata: artwork URLs are included. No ISRC field is documented.
  - Limits: a Premium account is needed to create the API key, and builds expire after 90 days.
  - Soloist is its own playback device, not a remote for the Spotify desktop app. The Spotify-side user would have to listen through it.
  - Terms: the Soloist pages link to the Developer Terms and Policy but state no extra usage terms, so the Terms apply by link (UNVERIFIED beyond that).
- Web Playback SDK: the page shows no deprecation. It requires Premium, supports Chrome, Firefox, Safari and Edge on desktop, and says it "must not be used in commercial projects without Spotify's prior written approval." It does not mention EME, Widevine or Electron. Source: https://developer.spotify.com/documentation/web-playback-sdk
  - Whether Widevine works inside a Tauri/WebView2 window is UNVERIFIED. The SDK would also create a second Connect device rather than control the user's installed client.

### Limits and dated changes

| Date | Change |
|---|---|
| 2026-02 | Search `limit` maximum 50 -> 10, default 20 -> 5. `external_ids` removed from track and album objects. Batch GETs, artist top tracks, new releases, browse categories and `GET /users/{id}` removed. One Client ID per developer. |
| 2026-03 | `external_ids` restored on albums and tracks. |
| 2026-07 | Personal-tier quota counted per developer account, not per Client ID. Client ID cap raised to 25 per developer. |
| 2026-08-13 | Spotify Soloist announced. |
| 2026-12-08 | Development Mode renamed Personal Tier. Extended Quota Access renamed Business Tier. Developer Terms page marked "Last Updated: December 8, 2026". |
| 2027-01-07 | Terms and Policy changes take effect for existing developers. |

## TIDAL

### Official API

Base URL `openapi.tidal.com/v2`, media type JSON:API. Everything in this subsection comes from the live spec unless another source is named: https://tidal-music.github.io/tidal-api-reference/tidal-api-oas.json (version 2026.12.10.1).

- Tiers: of 474 operations, 372 are `INTERNAL`, 101 are `THIRD_PARTY` and 1 is `PARTNER` (`/trackFiles/{id}`). A client's own tier appears on the developer dashboard.
- Third-party read endpoints include `/tracks`, `/albums`, `/artists`, `/artworks`, `/searchResults`, `/searchSuggestions`, `/playlists`, `/videos`, `/userCollection{Tracks,Albums,Artists,Playlists,Videos}` and `/users/{id}`.
- Third-party write endpoints: `/playlists` (POST) and `/playlists/{id}/relationships/items` (POST) need `playlists.write`. User-collection item writes are also third-party.
- `/trackManifests/{id}` is third-party tier and needs scope `playback`. The Player SDK subsection explains why that does not mean full tracks.
- ISRC: `GET /tracks` accepts `filter[isrc]` and `filter[id]`, with client-credentials or PKCE auth. The track attributes include `isrc`. The Attune notes report a 20-value limit per request (not a primary source).
- Search: `GET /searchResults?filter[query]=` works with client credentials, or PKCE with `search.read`.
- Auth: OAuth 2.1 with client credentials, authorization code with mandatory PKCE, and refresh tokens. The authorize endpoint is `https://login.tidal.com/authorize` and the token endpoint is `https://auth.tidal.com/v1/oauth2/token`. Source: https://developer.tidal.com/documentation/api-sdk/api-sdk-authorization
- Scopes: `collection.read/write`, `playlists.read/write`, `playback`, `search.read/write`, `user.read`, `recommendations.read` and `entitlements.read` are third-party. `r_usr` and `w_usr` are internal. `switch_client` is partner (tier `PARTNER_TIDAL_CONNECT`).
- Registration: free with a normal TIDAL account. The first login requires accepting the Guidelines. The limit is 10 apps per account. TIDAL "may disable your app" if the information is not credible. Source: https://developer.tidal.com/documentation/api-sdk/api-sdk-manage-apps
- Production mode: new apps stay "in development" with quota limits. Moving out requires submission and review "including Your Offering's source code". Source: https://developer.tidal.com/documentation/guidelines/guidelines-developer-terms
- Rate limits: no numbers were found (UNVERIFIED).
- Redirect URI rules: this part of the page was not read (UNVERIFIED).

### Playback control and Connect

- The spec contains a remote-control API. `GET/PATCH /userPlaybackStates/{id}` (`playbackStatus` IDLE, PLAYING or PAUSED) is one example. Others are `activePlayer` and `availablePlayers` (installations), `playQueue`, and `/playQueues/{id}` with `relationships/current`, `future` and `past`, `changeEventStream` and `playQueues` PATCH/POST. All are `INTERNAL` tier and need `r_usr` or `w_usr`. A third-party client cannot call them.
- No position or seek attribute was found on `userPlaybackStates` in the schema. No seek is documented even for internal clients.
- TIDAL Connect: the portal says "We currently only support TIDAL Connect integrations for our device partners". Source: https://developer.tidal.com/documentation/connect
- Verdict from the source: there is no public play, pause, seek or load control for the TIDAL desktop app. Observing now-playing through the official API is not available either.

### Player SDK and Embed player

- The SDK overview says "The Player module in the SDK constitutes the only allowed way for third-party applications to incorporate playback of TIDAL content." Third-party apps "can include playback of TIDAL previews". Source: https://developer.tidal.com/documentation/api-sdk/api-sdk-overview
- The Developer Terms say full-length playback is only through TIDAL Embeds: "Full-length Playbacks are only available through the TIDAL Embed Player, and only TIDAL subscribers may access such full-length Playbacks. Non-TIDAL subscribers may access only up to 30-second Playbacks." The Terms also say Playbacks go through "an official, unmodified version of the TIDAL Player module". Source: https://developer.tidal.com/documentation/guidelines/guidelines-developer-terms
- The Embed Player plays inside a web page, not in the installed desktop app. It is a different thing from what Orca does with the desktop client.
- DRM and WebView2 behaviour: UNVERIFIED.

### Limits

- 10 apps per account, quota limits while an app is in development, review including source code to leave that mode.
- Rate-limit numbers: not found (UNVERIFIED).
- Dated version: Developer Terms v3.0 (6 May 2024) is the newest version per the changelog: https://developer.tidal.com/documentation/guidelines/guidelines-changelog

## Windows integration and capability matrix

This section is the desk research done before any live test. The live tests of 2026-12-11 replace
every `Unk` and UNVERIFIED entry below for GSMTC and for the link schemes: both players accept play,
pause, seek, next and previous through GSMTC, Spotify starts an exact track from its link, and TIDAL
starts a track's album from its link. The measured results and the current matrix are in
[provider-capabilities.md](provider-capabilities.md). Where the two documents differ, that one is right.

### GSMTC (Windows.Media.Control)

Source: https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssession

- Session properties and methods: `SourceAppUserModelId`, `GetPlaybackInfo()`, `GetTimelineProperties()`, `TryGetMediaPropertiesAsync()`.
- Control methods: `TryPlayAsync`, `TryPauseAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync`, `TryStopAsync`, `TryTogglePlayPauseAsync`, `TryChangePlaybackPositionAsync(Int64)` (ticks), `TryChangeAutoRepeatModeAsync`, `TryChangeShuffleActiveAsync`, `TryChangePlaybackRateAsync`.
- Events: `MediaPropertiesChanged`, `PlaybackInfoChanged`, `TimelinePropertiesChanged`. The manager's `SessionsChanged` and `CurrentSessionChanged` events are on the manager class, whose page was not fetched.
- Media properties: title, artist, album and thumbnail come from `TryGetMediaPropertiesAsync()`. That page was not fetched, so the field list is standard-API knowledge, not re-verified.
- Timeline: `Position` ("current as of LastUpdatedTime"), `LastUpdatedTime` (UTC), `StartTime`, `EndTime`, `MinSeekTime`, `MaxSeekTime`. Source: https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessiontimelineproperties
- Playback controls flags: `IsPlayEnabled`, `IsPauseEnabled`, `IsNextEnabled`, `IsPreviousEnabled`, `IsPlaybackPositionEnabled`, `IsShuffleEnabled`, `IsRepeatEnabled`, and others. Source: https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionplaybackcontrols
- Requirements: the docs list Windows 10 1809 and app capability `globalMediaControl`.
- Unpackaged Win32 or Tauri: whether the capability is needed is not stated in the docs. Packaged apps declare capabilities, and an unpackaged app has no manifest to declare one in. The source's belief is that it works without one, UNVERIFIED from primary sources.
- Polling versus events: the spec does not say how often `Position` refreshes. The plan is to extrapolate from `LastUpdatedTime`.

### What each client exposes through GSMTC

- Spotify: a Mozilla bug comment says "Spotify broadcasts its timeline to other apps." Source: https://bugzilla.mozilla.org/show_bug.cgi?id=1689538. Spotify community threads report the timeline stuck at 0:00 or seeking broken after some updates, which looks like a version regression. Source: https://community.spotify.com/t5/Desktop-Windows/Song-timeline-is-broken-since-latest-update-when-using-Spotify/m-p/5256105/highlight/true
- AUMIDs: `Spotify.exe`, `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` and `com.squirrel.TIDAL.TIDAL` could not be confirmed (UNVERIFIED). The value is to be read live from `SourceAppUserModelId`.
- Seek, artwork and position staleness are UNVERIFIED for both apps. The Attune notes say the Spotify and TIDAL internal state is "updated only on play, pause, seek and track changes", so extrapolation is needed. That note is about their internal stores, not SMTC.
- TIDAL on Windows SMTC: no report was found on whether TIDAL's Windows app publishes SMTC timeline position or accepts `ChangePlaybackPosition` (UNVERIFIED). It can be tested directly on a machine with TIDAL playing.
- Microsoft Store Spotify: the Attune notes say Store-packaged apps cannot be attached to over CDP. That does not say what the Store build publishes to SMTC.

### Loading a track via URI scheme

- Spotify: community reports only. A `spotify:track` URI jumps to the track without starting it. Some users report a `:play` suffix or a start offset such as `#0:0.01` makes it play. Sources: https://community.spotify.com/t5/Desktop-Windows/spotify-track-uri-functionality-broken/td-p/4556038 and https://community.spotify.com/t5/Spotify-for-Developers/Win-10-Cannot-play-playlist-using-spotify-uri/td-p/5492103. Autoplay is unreliable and version-dependent (UNVERIFIED).
- TIDAL: no official documentation of a `tidal://track/<id>` scheme or autoplay was found (UNVERIFIED).

### Capability matrix

Legend: Y = yes, P = partial, N = no. Terms status: Perm = permitted, Grey, Not perm, Unk = unknown.

| Operation | Spotify Web API | Spotify via GSMTC | Spotify via URI | TIDAL official API | TIDAL via GSMTC | TIDAL via URI | CDP injection (Attune) |
|---|---|---|---|---|---|---|---|
| Observe track | Y: poll `/me/player` (Perm) | Y: title and artist, per standard API (Unk terms; read-only OS API) | N (Perm) | N: playback state is INTERNAL (Perm) | Unk: not verified | N | Y: reads internal state (Not perm / Grey, see terms below) |
| Artwork | Y: URLs in track object, link-back and attribution rules apply (Perm/Grey) | P: thumbnail, unverified for Spotify | N | P: catalog art via `/artworks`, but no now-playing; terms bar alteration (Perm/Not perm for edits) | Unk | N | Y (Not perm / Grey) |
| Position | P: `progress_ms` plus `timestamp`, poll (Perm) | P: `Position` plus `LastUpdatedTime`, extrapolate (Unk) | N | N | Unk | N | Y: store position plus sync timestamp (Not perm / Grey) |
| Play | Y: Premium (Perm) | Y: `TryPlayAsync` (Unk) | P: unreliable autoplay (Unk) | N: INTERNAL only (n/a) | Unk | Unk | Y (Not perm / Grey) |
| Pause | Y: Premium (Perm) | Y (Unk) | N | N | Unk | N | Y (Not perm / Grey) |
| Seek | Y: Premium (Perm) | P: depends on `IsPlaybackPositionEnabled`, unverified (Unk) | N | N | Unk | N | Y (Not perm / Grey) |
| Next | Y: Premium (Perm) | Y (Unk) | N | N | Unk | N | Y (Not perm / Grey) |
| Previous | Y: Premium (Perm) | Y (Unk) | N | N | Unk | N | Y (Not perm / Grey) |
| Load specific track | Y: `uris` plus `position_ms`, Premium (Perm) | N | P: unreliable autoplay (Unk) | N: INTERNAL only | N | Unk | Y (Not perm / Grey) |
| Search | P: limit 10, `isrc:` filter UNVERIFIED (Perm) | N | N | Y: `/searchResults` (Perm; analyzing TIDAL content is barred) | N | N | Y: internal GraphQL or store search (Not perm / Grey) |
| Queue observe | Y: Get Queue (Perm) | N | N | N: INTERNAL | N | N | Y (Not perm / Grey) |
| Queue modify | Y: Add Item to Queue (Perm) | N | N | N: INTERNAL | N | N | Y (Not perm / Grey) |
| Event subscription | N: poll only (Perm) | Y: three events (Unk) | N | N: `changeEventStream` INTERNAL | Unk | N | Y (Not perm / Grey) |
| Get ISRC | P: `external_ids` restored March 2026 (Perm) | N | N | Y: `isrc` attribute on tracks (Perm) | N | N | P: Attune notes the Spotify player carries no ISRC (n/a) |

Terms basis for the CDP column: Spotify User Guidelines (reverse-engineering, modifying, circumventing, automated means) and TIDAL Developer Guidelines III (analyzing TIDAL content, transfer to another service) plus the TIDAL Content Guidelines snippet (UNVERIFIED text). Neither provider was found to rule on CDP specifically. Spotify Soloist's own WebSocket API is a documented, official route and is not in the matrix. It is a separate device (see the Spotify section).

### Most capable design inside permitted interfaces

- Spotify side: the Web API with PKCE and a loopback redirect on `127.0.0.1`, under a Personal-tier app owned by the Premium user. That covers observe, play, pause, seek, next and previous, load by URI with `position_ms`, queue read and add, and ISRC, from one official surface. `/me/player` is polled and position extrapolated from `timestamp`. Spotify Soloist is an option for push events, if the Spotify user is willing to listen on a device Spotify provides.
- TIDAL side: the official third-party API for catalog work only (ISRC lookup, search, artwork). For observing and controlling the TIDAL desktop app, the only OS-level route is GSMTC. It could give title, artist, position, play, pause, next and previous if TIDAL's Windows app exposes them, which is untested.
- Spotify-to-TIDAL matching: the TIDAL track can be looked up by ISRC from the Spotify `external_ids`, but TIDAL's Guidelines prohibit "Integrating TIDAL content with content or streams from another service" without written approval. The source says to weigh that against a private two-person, non-commercial app.

### What is impossible without stepping outside permitted interfaces

As the desk research left it, with the live result of 2026-12-11 added to each point:

- Loading a specific track on TIDAL. No third-party API does this. The official Connect-style endpoints are INTERNAL. Live result: `tidal://track/<id>?play=true` starts the album that holds the track, and `next` presses through GSMTC reach the exact track. Partially supported.
- Seeking on TIDAL. There is no position attribute in the playback-state schema. Live result: GSMTC seek works on the TIDAL desktop app. Passed live.
- Queue read or write on TIDAL. `playQueues` is INTERNAL. Still unsupported.
- Event subscription on TIDAL. `changeEventStream` is INTERNAL, so only GSMTC remains. Live result: GSMTC publishes TIDAL's state changes.
- Full TIDAL playback in Orca's own window. The Player SDK is previews-only for third parties. Still unsupported, and Orca does not need it: the TIDAL desktop app does the playing.

The desk research named CDP injection against TIDAL, which is what Attune does, as the fallback if no permitted route existed. The live tests found a permitted route, and Orca does not inject into either client (decision record 0002).

## Terms that bear on Orca

### Spotify

Pending change: the Developer Terms page is marked "Last Updated: December 8, 2026". The Terms and Policy changes are "effective for existing developers as of January 7, 2027". Sources: https://developer.spotify.com/terms and https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers

Source caveat: the Developer Policy clauses below (https://developer.spotify.com/policy) were read through a secondary rendering (a fetch summary) of the page, not the raw page. It is not confirmed whether they are the old or new wording. The raw text needs a re-read before any quote is relied on. UNVERIFIED.

Listen-together. No clause names it. Policy III.4: "Do not create any product or service which includes any non-interactive internet webcasting service." Two people each streaming from their own account is not obviously webcasting, but that is the source's reading, not Spotify's.

Other-service integration. Policy III.5: "Do not create any product or service which is integrated with streams or any other content from another service." This is the most relevant clause for a Spotify-plus-TIDAL sync. Whether a metadata-only sync counts is Grey.

Transfer to another service. Policy III.9: "Do not build an SDA that enables the transfer of data to another service." A carve-out covers a user's own playlist metadata. Sending track identity to the other person's player is Grey.

Metadata matching. No explicit clause.

Metadata caching. Policy II.5: "metadata and cover art may only be used in connection with the underlying content". Developer Terms IV.3.2: "Do not locally cache any Spotify Content, except as strictly necessary to enhance the performance". IV.3.1.a bars persistent copies, databases and compilations. Source: https://developer.spotify.com/terms

Artwork. The terms allow adjusting "the size of metadata or cover art as necessary" (IV.2.a.2). Blur, color extraction and cropping are not addressed, so they are Grey. II.4.2 requires a link back to the album. II.4.1 requires attribution that the content is supplied by Spotify.

Branding. VI.4: "Your SDA must be visually distinguishable from the Spotify Service."

Scope. The license is "for private personal use" (III.1.a). IV.1 and IV.2 bar commercial streaming SDAs.

Automation. II.2 bars "using any bot, script or automated process". III.14 bars scraping.

Client modification. The User Guidelines prohibit "reverse-engineering, decompiling, disassembling, modifying, or creating derivative works" and "circumventing any technology used by Spotify, its licensors, or any third party". They also prohibit "using any automated means (including bots, scrapers, and spiders)". Source: https://www.spotify.com/legal/user-guidelines. Violations may lead to removal of content and "termination or suspension of your account". Developer Terms IV.2.a.2 bar "disassembling, decompiling, reverse-engineering" the Spotify Platform and modifying it, "including any client libraries". Source: https://developer.spotify.com/terms

Enforcement history:
- In 2018 Spotify emailed users of modified apps, disabled those apps, and warned of suspension. Sources: https://torrentfreak.com/spotify-emails-warning-to-pirates-using-hacked-apps-180305/ and https://www.neowin.net/news/spotify-disables-modified-apps-may-suspend-accounts-of-repeat-offenders/
- A Spotify community reply says any modified version "puts your account at risk".
- No documented Spicetify-specific ban and no official statement on cosmetic-only mods were found.
- Nothing was found on CDP attachment specifically.

What this could mean for ORCA: III.5 and III.9 are the clauses a Spotify-plus-TIDAL bridge touches most directly, and the source rates metadata-only use as Grey. The client-modification clauses apply only if Orca attaches to or alters the desktop client (for example by CDP).

### TIDAL

Source for all clauses in this subsection unless noted: Developer Terms v3.0 (6 May 2024) and Guidelines, https://developer.tidal.com/documentation/guidelines/guidelines-developer-terms and https://developer.tidal.com/documentation/guidelines/guidelines-developer-guidelines. The changelog shows 3.0 is the newest version: https://developer.tidal.com/documentation/guidelines/guidelines-changelog

Sync and listen-together. Guidelines III prohibit, without written approval, "non-interactive webcasting service (e.g., an application that plays content from one source to multiple listeners simultaneously)". They also prohibit "Providing access and/or distributing any music content from the TIDAL Service to non-subscribers of the TIDAL Service or via channels external to the TIDAL Service."

Interop with another service. "Integrating TIDAL content with content or streams from another service" is prohibited. "Enabling the transfer of data to another service" is prohibited. Both need express written approval. The source states that a Spotify-plus-TIDAL bridge sits squarely on them.

Metadata matching. No explicit clause, but the prohibited-offerings list bans "Analyzing TIDAL content or the TIDAL Service in any manner or for any purpose". ISRC matching would be Grey at best.

Caching. "store, aggregate or create compilations or databases of TIDAL Content, other than as strictly necessary". Local hosting is allowed only for "temporary caching of metadata and cover art".

Artwork and content. "TIDAL Content may not be... edited or altered in any way other than solely as necessary for technical, performance or functionality reasons." The source rates blur, cropping and color extraction as Not permitted or at best Grey.

Attribution. "Your Offering must include TIDAL branding together with a link back to the TIDAL Service."

Commercial use. The Terms allow "non-commercial applications". Business-targeted offerings are prohibited.

AI. Use of TIDAL content with any AI or machine intelligence technology is prohibited.

Scraping. "conduct, facilitate, authorize or permit any text or data mining or scraping" and "robot, bot, spider, scraper or other automated device" are prohibited.

End-user terms on client modification. A search snippet attributes this to TIDAL's Content Guidelines (https://tidal.com/content-guidelines-2026): they bar reverse engineering or decompiling and bar bots and scrapers. The same results say those guidelines form part of the Terms. The page could not be retrieved (HTTP 403), so this is UNVERIFIED as quoted text. The main Terms (https://tidal.com/terms) say "The TIDAL Service is for personal, non-commercial use only" in the snippet, but they could not be read. UNVERIFIED.

Third-party projects that drive the TIDAL desktop app over CDP exist, for example https://github.com/havocked/tidal-cli. The Attune notes target TIDAL 2.48.0 (Electron 43) this way. Neither is a statement from TIDAL.

What this could mean for ORCA: the integration and data-transfer clauses apply to the core Spotify-plus-TIDAL function and need express written approval under the Guidelines. The analysis, artwork and caching clauses constrain ISRC matching, artwork handling and any stored metadata.

### Exposure summary

Exposure is as the source assesses it (Perm, Grey, Not perm, Unk).

| Clause | Provider | What Orca does that touches it | Exposure |
|---|---|---|---|
| III.4 non-interactive webcasting | Spotify | Two listeners each stream from their own account | Not obviously webcasting (source's reading, not Spotify's) |
| III.5 integration with streams or content from another service | Spotify | Spotify-plus-TIDAL sync | Grey for metadata-only sync; most relevant clause |
| III.9 transfer of data to another service | Spotify | Sending track identity to the other person's player | Grey; own-playlist-metadata carve-out exists |
| II.5, IV.3.2, IV.3.1.a metadata caching | Spotify | Holding track metadata and cover art locally | Allowed only as strictly necessary for performance and in connection with the content |
| IV.2.a.2, II.4.1, II.4.2 artwork and attribution | Spotify | Resizing, blurring, cropping or extracting colors from artwork | Resize permitted; blur, color extraction and cropping Grey; link-back and attribution required |
| VI.4 visual distinction | Spotify | Orca user interface | Orca must be visually distinguishable from the Spotify Service |
| III.1.a, IV.1, IV.2 scope | Spotify | Two-person private use | Perm for private personal use; commercial streaming SDAs barred |
| II.2, III.14 automation and scraping | Spotify | Polling the Web API; any scripted client control | Perm for the official API; scripted or automated client control not assessed beyond the clause text |
| User Guidelines and IV.2.a.2 client modification | Spotify | CDP attachment to the desktop client (fallback only) | Not perm / Grey; no provider ruling on CDP found |
| Guidelines III webcasting and distribution | TIDAL | Playing from one source to a second listener | Prohibited without written approval; Grey for Orca's two-account model |
| Guidelines: integrating TIDAL content with another service | TIDAL | Spotify-plus-TIDAL bridge | Not perm without express written approval; source says the bridge sits squarely on it |
| Guidelines: transfer of data to another service | TIDAL | Sending TIDAL track data to the Spotify side | Not perm without express written approval |
| Guidelines: analyzing TIDAL content | TIDAL | ISRC matching, search | Grey at best |
| Caching and compilations | TIDAL | Storing TIDAL metadata and artwork | Temporary caching of metadata and cover art only |
| Alteration of TIDAL Content | TIDAL | Blur, cropping, color extraction | Not perm, or at best Grey |
| Attribution and link-back | TIDAL | Orca user interface | TIDAL branding and a link back required |
| Commercial use | TIDAL | Private, non-commercial use | Perm for non-commercial applications |
| AI and machine intelligence | TIDAL | Any such use of TIDAL content | Prohibited |
| Scraping and bots | TIDAL | Any automated driving of the TIDAL client | Not perm / Grey; no provider ruling on CDP found |
| Content Guidelines (reverse engineering, bots) | TIDAL | CDP attachment to the desktop client (fallback only) | UNVERIFIED text (page returned HTTP 403) |

## Unverified or unreachable sources

Pages that could not be read directly:
- https://tidal.com legal pages returned HTTP 403 to every client tried, including the Terms (https://tidal.com/terms) and the Content Guidelines (https://tidal.com/content-guidelines-2026). The content-guidelines claims rest on a search snippet. UNVERIFIED.
- The TIDAL developer portal is a JavaScript app and was read as a rendered page.
- Spotify Developer Policy clauses (https://developer.spotify.com/policy) were read through a secondary rendering (a fetch summary), not the raw page. It is not confirmed whether the wording is the old or the new one. UNVERIFIED.
- The Spotify moderator statement on test users came from a forum summary, not a primary page. UNVERIFIED.
- The Spotify auth-flow page (PKCE without a client secret) was not re-fetched. UNVERIFIED.
- The TIDAL redirect URI rules page was not read. UNVERIFIED.
- The GSMTC manager class page and the `TryGetMediaPropertiesAsync()` page were not fetched. The media-property field list is standard-API knowledge, not re-verified.

Facts that no source settles:
- Premium requirement per Player endpoint other than Start/Resume.
- Accuracy and staleness of `progress_ms` and `timestamp`.
- Whether a `q=isrc:<code>` filter works on public Spotify Search.
- Date of the postponed Spotify endpoint changes for existing apps.
- Whether metadata-only sync counts under Spotify III.5 and III.9.
- Soloist usage terms beyond the link to the Developer Terms and Policy.
- Whether Widevine works inside a Tauri/WebView2 window for the Spotify Web Playback SDK.
- TIDAL rate-limit numbers.
- TIDAL DRM and WebView2 behaviour for the Player SDK and Embed player.
- Whether GSMTC works for an unpackaged Win32 or Tauri app without the `globalMediaControl` capability.
- GSMTC behaviour for Spotify Win32, Spotify Store and TIDAL: AUMIDs, seek support, artwork, position staleness, and (for TIDAL) whether position is published and `ChangePlaybackPosition` is accepted.
- Spotify and TIDAL URI-scheme autoplay (`spotify:track`, `tidal://track/<id>`).
- Whether either provider treats CDP attachment as a violation (nothing found).

Checks to run on a local machine with the real clients, since nothing public settles them:
1. Read `SourceAppUserModelId`, timeline, playback controls and thumbnail from GSMTC for the Spotify Win32, Spotify Store and TIDAL builds while each plays.
2. Try `TryChangePlaybackPositionAsync` on each.
3. Try `spotify:track:<id>` and `tidal://track/<id>` from `start` and note whether playback begins.
4. Read the raw Developer Policy at https://developer.spotify.com/policy before 2027-01-07.
5. Read tidal.com/terms and the Content Guidelines in a normal browser, since they returned HTTP 403.

## Open decisions for the project owner

1. Terms risk of bridging the two services. TIDAL's Guidelines prohibit "Integrating TIDAL content with content or streams from another service" and "Enabling the transfer of data to another service" without express written approval. Spotify III.5 and III.9 are close equivalents, Grey for metadata-only use. The source frames the choice as weighing this against a private two-person, non-commercial app. Options in the source: proceed within the official interfaces and accept the exposure, or seek written approval from TIDAL.
2. Whether to accept the CDP fallback. The only route to loading a track, seeking, queue control or events on the TIDAL desktop app is CDP injection (as Attune does), or GSMTC if TIDAL's Windows app exposes those controls (untested). CDP is "Not perm / Grey" in the matrix and neither provider has ruled on it. The source does not give a verified effort or risk figure for it.
3. Developer app registration.
   - Spotify: a Personal-tier app owned by the Premium user (5 additional users, 25 Client IDs per developer, personal and non-commercial use). The Business tier needs a registered business and KYB verification.
   - TIDAL: registration is free with a normal account, requires accepting the Guidelines, allows 10 apps per account, and leaving development mode needs a review that includes the offering's source code.
4. Whether to evaluate Spotify Soloist for push events. The cost is that the Spotify-side user listens on a device Spotify provides, not through the installed desktop app, and builds expire after 90 days.
5. How to treat artwork. Spotify allows resizing only; TIDAL bars alteration beyond technical need. Blur, cropping and color extraction are Grey or Not perm.
6. Spotify terms re-read. The raw Developer Policy needs to be read before 2027-01-07, when the Terms and Policy changes take effect.
