<!-- <wtl> project: orca | file: docs/evidence/e2e/who-has-timing.md | author: watchthelight </wtl> -->
# How long "who has this track" takes, before and after 2.5.5

Status: Passed live for the catalogs of Apple Music, Spotify and TIDAL. Nothing was queued,
loaded or played: the host searched and asked, the others answered from their catalogs.
Development computer, 2026-12-16. Decision: docs/decisions/0022-who-has-a-track-before-it-is-queued.md.

## A Pod of three

Three test copies with the real attach scripts and `ORCA_DEV_ACCOUNTS=off`: the host on Apple
Music's web player (signed in), a guest on Spotify (its page's catalog), a guest on TIDAL (the
TIDAL app was closed, so its catalog was TIDAL's web API with the development credentials).
The host searched its catalog and asked about the first ten rows, all with a recording code.

    node scripts/e2e/who-has-timing.mjs 127.0.0.1:9380,127.0.0.1:9381,127.0.0.1:9382 \
        --players apple_music,spotify,tidal --query "C418" --query "Snail's House" --wait 45

Milliseconds from the question to a seat's answers at the asker, read every 20 ms.

Before: the who-has code of 2.5.0 (a build of that branch from before its version was set;
`who-has-timing-before.json`).

| Search | Apple Music (own) | Spotify | TIDAL | Every mark |
| --- | --- | --- | --- | --- |
| C418 | 1075 | 3295 | 5007 | 5007 |
| Snail's House | 1148 | 2855 | 8963 | 8963 |

Each seat gave one answer, with all ten tracks at once.

After: branch `who-has-fast` at `bf1cd75` (`who-has-timing-after.json`). First answer to last
answer, and how many answers the seat gave.

| Search | Apple Music (own) | Spotify | TIDAL | Every mark |
| --- | --- | --- | --- | --- |
| C418 | 5 | 321 to 986, 5 answers | 321 | 986 |
| Snail's House | 4 | 295 to 775, 4 answers | 136 | 775 |
| Aphex Twin | 5 | 391 to 707, 3 answers | 131 | 707 |

Every track was answered "matched" by every seat in all five searches, so a track that a
service lacks was not seen here.

## The parts

TIDAL's web API, ten recording codes, two of which no track carries
(`cargo test -p orca-catalog live_ten_codes -- --ignored --nocapture`, the test
`live_ten_codes_in_one_call_against_one_lookup_each`): one call for all ten took 462 ms and
found eight. The lookup the queue uses, one code after another with each candidate's album
read, took 27644 ms for the same ten, the slowest 17603 ms, and found the same eight.

Apple Music's catalog through its signed-in page
(`node scripts/probes/catalog-codes.mjs 43125 <the catalog script> <codes>`): ten codes in one
request took 290 ms (twelve rows for nine codes) and 359 ms (nine rows for six codes) for two
sets of ten. One code alone took 269, 184 and 166 ms for three codes.

Not measured: Qobuz and YouTube Music (one question per track, as before, six at a time now),
a Pod over the internet, the time from typing to the marks in the page.
