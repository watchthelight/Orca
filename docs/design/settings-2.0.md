<!-- <wtl> project: orca | file: docs/design/settings-2.0.md | author: watchthelight </wtl> -->
# Settings in 2.0

From the brief of 2026-12-14 (watchthelight note c9659a3c, "Orca 2.0 audit + Settings redesign
brief") and Bash's later words of the same day: the Friends question in the intro, "please make
it easy to change your name anytime", the Discord status, and the "Saved" moment in the intro.
The audit that came first is docs/design/audit-2.0.md.

## Layout

A fixed list of seven categories on the left, 200 px wide, and one pane beside it
(screens/Settings.svelte, lib/settings.ts). Only the pane scrolls, so Back and every category
stay in view. The list is a vertical tab list: arrows move between categories, Home and End go
to the first and last, and only the chosen one is in the Tab order.

| Category | What it holds |
| --- | --- |
| Profile | Your name (first, with Save), your picture |
| Music player | The player choice, TIDAL sign-in, track matches |
| Sky | Follow the sun, cover light, place |
| Friends | Use friends, online status, Pod listing, forget my id |
| Privacy | Privacy policy, terms, usage counts, Discord status |
| Updates | Check, install with the host and guest warnings, automatic checks |
| Help & about | Support address, send logs, intro, build facts with the license, licenses |

Every control, default and saved value of 1.9's Settings is kept; nothing moved into or out of
the Pod. A group whose name is the category's own (Sky in Sky) is named for a screen reader
only, so a category name is not printed twice.

## Ways in and out

`paneFor` in lib/settings.ts, test `lib/settings.test.ts`.

- Home's Settings button and the Pod's settings button: Profile.
- Friends' "Open Settings": Friends.
- The update button in the title bar: Updates, and only that button, whether an update waits
  or not.
- Back returns to the screen Settings was opened from (Friends goes back to Friends), puts back
  how far that screen was scrolled, and gives focus back to the control that opened Settings.
- Privacy policy, terms and licenses open in the pane; their Back returns to the category at
  the same place, with focus on the button that opened them.

## When a change applies, and failed saves

- Name: saved with Save or Enter, one step. Outside a Pod the line says "Saved names show in
  your next Pod." In a Pod, as host or as guest, the new name is sent at once with the `profile`
  intent the protocol has had since its first version (engine `Command::Rename`), so the others
  see it at once and nothing changes for 1.9 copies or for playback (test
  `a_new_name_shows_in_the_pod_at_once_and_the_music_stays_in_time`). The 40 character rule
  stands. A name the Pod refuses is kept on this computer and the reason is said under the field.
- Picture: in a Pod, the line says it shows in this Pod at once.
- Place: both numbers in range, or both empty. "91", "34oops", "1e2", "40,7" or one field alone
  are refused beside the fields and the last good place stays (`readPlace`, test
  `lib/settings.test.ts`). Checked against the audit's finding 6.
- A switch whose save fails is put back and the reason is said under it (automatic update
  checks, Discord status, friends, usage counts).
- Friends or usage counts that could not be read say "Couldn't read this setting." with Retry,
  in place of a switch that looks off (audit finding 7).
- Clear matches is disabled during a Pod, with "Matches can't be cleared during a Pod. Leave the
  Pod, then clear them." under it before any press (audit finding 9). "Show the intro again" is
  disabled during a Pod in the same way.

## Measured

To be filled from the test machine runs: pane heights and scroll at 880 by 600 and 1100 by 740,
at 100 and 150 percent; keyboard; reduced motion; restart; captures.
