<!-- <wtl> project: orca | file: docs/evidence/e2e/youtube-music.md | author: watchthelight </wtl> -->
# YouTube Music in a Pod, in the test machine

Run on 2026-12-15 with `scripts/e2e/youtube-music-in-vm.mjs` against two copies started by
`scripts/vm/vm-pod.ps1 -Count 2 -RealHost`: the host on the machine's real players, the guest on
the simulated player. The program was a debug build with the pages inside and the real attach
scripts. YouTube Music ran signed out, so it played advertisements. Its sound went to the
machine's virtual cable; nothing played on the owner's computer. The answers are in
`youtube-music-vm.json` next to this file.

| Step | Took | What it showed |
|---|---|---|
| The host's copy opens YouTube Music | 1677 ms | the Edge app window came up with its port, opened by `open_player` |
| The host creates a Pod on it, the guest joins | 582 ms, 465 ms | |
| Search for "C418 Sweden" in YouTube Music's own catalog | 397 ms | three songs or more, with covers |
| Add three tracks until the first plays on both | 48008 ms | two advertisements first; both sides were told of the host's from 4.4 s to 50.3 s |
| The host's follower, read twice a second for 30 s | | 58 readings, reported error 80 to 81 ms, locked, no correction |
| A skip | 1305 ms | the second track played on both, no advertisement in front of it |
| Pause, then play | 2065 ms, 3066 ms | both held, both went on |

The steady 80 ms is what the page's position reports against the Pod's timeline. The follower
corrects only past its threshold, so it was left alone. The sound was not measured.

## Windows 10, 2026-12-15

The same script (`scripts/e2e/youtube-music-in-vm.mjs`, `vm-pod.ps1 -RealHost -Root C:\OrcaVM\win10
-Name orca-test-10`) in a second test machine: Windows 10 Enterprise evaluation 22H2, build
19045, Edge 159, WebView2 158. Host on YouTube Music signed out, guest simulated.

| Step | Result |
| --- | --- |
| Orca opens the YouTube Music window itself | 2293 ms |
| Search, "C418 Sweden" | 680 ms |
| First track playing on both | 48005 ms, behind ads; both sides told of the host's ad from 5.2 s to 50.9 s |
| Host follower over 30 s | 58 samples, locked, 72 to 73 ms, 0 corrections |
| Skip, pause, play | 1304 ms, 2069 ms, 3068 ms |

Status: Passed live (YouTube Music); the guest's player was simulated.
