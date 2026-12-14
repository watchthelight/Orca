<!-- <wtl> project: orca | file: README.md | author: watchthelight </wtl> -->
<img align="right" width="112" src="docs/media/icon.png" alt="The Orca icon">

# Orca<br/><br/><br/>

Orca is a Windows app for two people who want to hear the same song at the same moment when one is
on Spotify and the other on TIDAL. One of you creates a Pod, the other joins with a code or a link,
and Orca keeps both players on the same track and position with one shared queue. Each of you
stays in your own player. There are no accounts and no Orca server, and the music never passes
through Orca.

A WIP.

![The Orca home window](docs/media/home.png)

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

PolyForm Noncommercial 1.0.0, from version 1.3.1 on. You may use, copy, change and share Orca
for any noncommercial purpose: personal use, study, hobby projects, and use by charities,
schools and public bodies. Selling it, or using it in a commercial product or service, needs
watchthelight's permission. See [LICENSE](LICENSE).

Versions 1.0.0 to 1.2.1 were published under the MIT license, and those copies stay under it.
