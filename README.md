<!-- <wtl> project: orca | file: README.md | author: watchthelight </wtl> -->
<img align="right" width="112" src="docs/media/icon.png" alt="The Orca icon">

# Orca<br/><br/><br/>

Orca is a Windows app for friends who want to hear the same song at the same moment when one is
on Spotify and another on TIDAL (or, from 2.2.0, YouTube Music, from 2.5.0 Qobuz or
Apple Music, and from 3.0.0 SoundCloud). One of you creates a Pod, the
others join with a code or a link, and Orca keeps every player on the same track and position
with one shared queue. The host can hand the Pod to someone else in it, who is asked first
(from 2.5.5). Each of you stays in your own player. There are no accounts, and the music
never passes through Orca.

A WIP.

![A Pod of three on Spotify, TIDAL and YouTube Music](docs/media/screens/pod-day.webp)

## A look around

The window follows the sun where you are: a warm sky by day, dusk, then night with stars. In a
Pod it takes its colours from the cover of what plays, light or dark.

<table>
  <tr>
    <td width="50%"><img src="docs/media/screens/home-day.webp" alt="The home screen under the day sky"></td>
    <td width="50%"><img src="docs/media/screens/home-dusk.webp" alt="The home screen at dusk"></td>
  </tr>
  <tr>
    <td>Day</td>
    <td>Dusk</td>
  </tr>
  <tr>
    <td><img src="docs/media/screens/home-night.webp" alt="The home screen at night, with stars"></td>
    <td><img src="docs/media/screens/pod-night.webp" alt="A Pod at night, with a dark cover"></td>
  </tr>
  <tr>
    <td>Night</td>
    <td>A Pod with a dark cover</td>
  </tr>
  <tr>
    <td><img src="docs/media/screens/pod-chat-light.webp" alt="Pod chat beside a light cover"></td>
    <td><img src="docs/media/screens/add-tracks.webp" alt="Adding tracks by search or link"></td>
  </tr>
  <tr>
    <td>Pod chat, with a light cover</td>
    <td>Add tracks by search or a link from any of the services</td>
  </tr>
  <tr>
    <td><img src="docs/media/screens/settings-players.webp" alt="Settings, choosing the music player"></td>
    <td><img src="docs/media/screens/pod-ad.webp" alt="The Pod waiting while one person's YouTube Music plays an ad"></td>
  </tr>
  <tr>
    <td>Choose your player in Settings</td>
    <td>Everyone sees when the Pod waits for someone's ad</td>
  </tr>
</table>

The people, tracks and covers in these pictures are made up. They come from Orca's design
laboratory (`apps/desktop/src/lab`), at 1100 by 740.

## Install it

Orca runs on Windows 11, and from 1.5.1 on Windows 10 version 1809 or later: a Pod of three with
the host on Windows 10 worked on 14 December 2026. The installer on the releases page installs for your account only, without administrator rights. Orca draws its windows with
Microsoft's WebView2 runtime, which comes with Windows 11 and with most Windows 10 PCs; where it
is missing, the installer starts Microsoft's own WebView2 setup, which downloads it.

## Run it from the source

Needs Windows 11, Rust, Node 22.12 or later and pnpm 10.

```
pnpm install
pnpm desktop tauri dev
```

## License

The Orca Source License 1.0, from version 1.5.5 on. It is source-available, not open source, and
is not OSI-approved: do not call Orca free or open-source software. You may read the source, build
it and run your build for your own personal use, change it for your own use, and send changes back
as contributions. You may not redistribute Orca, use it commercially, operate its integrated
services, or reuse its protected parts. See [LICENSE](LICENSE).

The Orca name, logo and artwork are reserved and are not covered by that license: see
[BRANDING.md](BRANDING.md). Contributions are covered by the [Contributor License
Agreement](CLA.md).

Orca is open-core. One layer is closed source and is not in this repository: the player attach
scripts that drive the Spotify and TIDAL desktop apps. The public source carries a placeholder in
their place, so it builds and runs, but a build from the public source alone cannot drive the two
apps; the simulated player works fully. See [Closed parts](CONTRIBUTING.md#closed-parts).

A license change binds only later versions. Earlier copies keep the license they were published
under, and those rights cannot be taken back: 1.0.0 to 1.2.1 under MIT, and 1.3.1 to 1.5.2 under
PolyForm Noncommercial 1.0.0. The full history and the limits of this license are in
[docs/LICENSING.md](docs/LICENSING.md).
