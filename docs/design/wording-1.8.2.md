<!-- <wtl> project: orca | file: docs/design/wording-1.8.2.md | author: watchthelight </wtl> -->

# Wording in 1.8.2: every sentence that changed since 1.8.0

This is the whole list, for reading before the tag. The desktop part is made by a script from
the two versions of the string files, so nothing is in it or missing from it because somebody
remembered or forgot:

    node scripts/design/wording-diff.mjs v1.8.0

A word in braces is a value that is put in when the sentence is shown: a name, a service, the
reason a part of the program gave. The phone page keeps its sentences in the page itself, and
its part of the list is paired by hand from the two versions of the page.

## The rules the pass went by

1. What happened, then the one next step. Nothing about how it works.
2. Contractions as Windows writes them: Couldn't, Can't, Didn't, isn't.
3. No telling what the program does behind a control. Orca is the subject of a sentence only
   where the sentence is about what it keeps or sends.
4. A line that asks for consent or warns keeps every fact: what is sent, to whom, when, and
   how to stop it.
5. The fixed vocabulary stays (docs/prompts/interface-language-correction.md), and so do
   "Made with love, by Bash", the credit, Pod, End Pod and Leave Pod.

Tests hold what a sentence claims (a false or a stale message fails a test). They do not hold
style: no test bans a word.

## Read these first

| Before | After | Why |
| --- | --- | --- |
| The code was not copied. It is selected, so Ctrl+C copies it. | Couldn't copy the code. Press Ctrl+C. | The second sentence explained the mechanism. The step is enough. |
| The list below could not be read again, so it does not show this yet. | Couldn't refresh the list. | The same, and "Refresh" is the button beside it. |
| Orca closes to update. That ends the Pod for everyone in it. | Updating ends the Pod for everyone. | The consequence, without the narration. The button still reads "End Pod and update". |
| Orca closes to update. You leave the Pod, and it goes on without you. | Updating takes you out of the Pod. It goes on without you. | Both facts kept: you leave, the others go on. |
| Something leaves your computer when you do something that needs it, like starting a Pod, searching or turning on friends. | Orca sends data only for things you start, such as a Pod, a search or Friends. | Says who sends, and that nothing goes without an action of yours. The update check is named as the one exception in the next line, as before. |
| Your color stands for you. | Using your color. | A state, said as a state. |
| Request sent. (when the service had answered that the two are friends) | You're friends. | The old line was false in that case. |
| The phone can be on any network. The controls and your searches pass through Orca's relay while this is on. No audio does. | Works on any network. While it's on, commands and searches go through Orca's relay. Audio doesn't. | Shorter, and every fact is still there: what goes through the relay, for how long, and what does not. |

## Lines kept on purpose

- "{name} wasn't started by Orca, so tracks load through a link. Restart {name} to load them
  directly. This stops what it's playing." This one does explain how something works, and it
  stays. It stands under a button that interrupts the music. Without the reason nobody would
  press it, and without the last sentence nobody would know what it costs. Only the
  contractions changed.
- "Anyone who scans this can control the Pod. It stops when you close the Pod." A warning:
  who, what, and how it ends. Not a word shorter.
- "Friends use Orca's report service: it keeps your name, color and picture, your friends and
  whether you are online. What you play is never sent." and the line under "Send usage
  counts". Consent lines. Every fact stays, so they stay long.
- "Orca saves matches between Spotify and TIDAL tracks on this computer." Orca is the subject
  because the sentence is about what it keeps, and where.
- "The Pod goes on. Orca stays in the tray, and its icon opens the window again." In the
  question before the window closes: what goes on, and the way back.

## Where the review's wording was not taken

- Review: "Search failed. Check that your music app is open." Kept "on the computer": the
  sentence is read on a phone, and the app that has to be open is not on the phone.
- Review: "Orca shares data when you start a Pod, search for music or enable Friends." The
  list is not complete (joining, short links, sign-in and reports send data too), and "shares"
  does not say with whom. The line now reads "Orca sends data only for things you start, such
  as a Pod, a search or Friends."

## The phone page (Same Wi-Fi and Any network: one text)

| Before | After |
| --- | --- |
| No answer from Orca. Look at the queue before you add it again. | No response. Check the queue before retrying. |
| The search did not work. Check that your music app is open on the computer. | Search failed. Check that your music app is open on the computer. |
| The search did not reach Orca. (and the reason) | Couldn't reach Orca. (and the reason) |
| The library did not load. (and the reason) | Couldn't load the library. (and the reason) |
| These tracks did not load. Go back and open the list again. | Couldn't load these tracks. Go back and open the list again. |
| Orca is not answering. (and the reason) | Orca isn't answering. (and the reason) |
| The Pod did not accept that. | The Pod didn't accept that. |
| That did not work. Try again. | That didn't work. Try again. |
| No Pod is running in Orca. | No Pod is open in Orca. |
| Clear the upcoming queue? | Clear queue? |
| Up next | Up next ({count}) |
| My library | Your library |
| Orca cannot reach your library. On the computer, open Spotify from Orca, or sign in to TIDAL in Settings. | Orca can't reach your library. On the computer, open Spotify from Orca, or sign in to TIDAL in Settings. |

New on the phone page, each for a case that had no words before:

- No response from Orca. (one command got no answer; the page stays usable)
- Showing the first {shown} of {count} tracks. (the queue is longer than one answer carries)
- The queue is full.
- Try again (after a failed search)
- Show more, `Loading\u2026` and "Couldn't load more tracks." (a long playlist or album, by pages)
- Some of your library didn't load.
- Your library has more playlists and albums than are shown here.
- This page stopped updating. Reload it.

"Added" is still "Added". What changed is when it is said: only on the Pod's own yes to this
request, never because the track turned up in the queue.

## The desktop, by string file

### friends.ts

| Before | After |
| --- | --- |
| Show friends when I am online | Show friends when I'm online |
| Anyone using Orca sees a listed Pod with your name, color, picture and service, and can ask to join. Orca asks you about everyone before they come in. | Anyone using Orca sees a listed Pod with your name, color, picture and service, and can ask to join. You decide about each person before they come in. |
| The code was not copied. It is selected, so Ctrl+C copies it. | Couldn't copy the code. Press Ctrl+C. |
| The list below could not be read again, so it does not show this yet. | Couldn't refresh the list. |
| Turn on friends in Settings to see the Pods their hosts listed. | Turn on friends in Settings to see listed Pods. |
| Nobody has listed a Pod right now. | No Pods are listed right now. |
| That did not work ({reason}). | That didn't work ({reason}). |
| The report service could not be reached. Check the connection and try again. | Couldn't reach the report service. Check your connection and try again. |
| Nobody has that code, or it is more than a day old. | Nobody has that code, or it's more than a day old. |
| That is your own code. | That's your own code. |
| Your Orca id could not be kept on this computer. | Couldn't save your Orca id on this computer. |

New:

- You're friends.
- You and {name} are friends
- {name} accepted your request. You're friends now.
- That request is no longer open.

### help.ts

| Before | After |
| --- | --- |
| The address was not copied. It is selected, so Ctrl+C copies it. | Couldn't copy the address. Press Ctrl+C. |
| It was not sent: {reason}. You can try again, or write to orca@watchthelight.org. | Not sent: {reason}. Try again, or write to orca@watchthelight.org. |

### intro.ts

| Before | After |
| --- | --- |
| You can change this in Settings at any time. | You can change this in Settings. |
| Something leaves your computer when you do something that needs it, like starting a Pod, searching or turning on friends. | Orca sends data only for things you start, such as a Pod, a search or Friends. |
| Orca could not read this choice: {detail} | Couldn't read this choice: {detail} |
| Orca could not save this choice: {detail} | Couldn't save this choice: {detail} |

### library.ts

| Before | After |
| --- | --- |
| {added} of {all} tracks added. The queue is full. | {added} of {all} tracks added. {why} |
| {added} of {all} tracks added. The queue is full. | {added} of {all} tracks added. |
| Open Spotify from Orca to see your library. Orca reads it through the app. | Open Spotify from Orca to see your library. |
| Sign in to Spotify again in Settings so Orca may read your library. | Sign in to Spotify again in Settings to see your library. |
| Spotify turned the request down. | Spotify refused the request. |
| Spotify does not have that any more. | Spotify no longer has that. |
| Spotify did not answer ({detail}). | Spotify didn't answer ({detail}). |

### like.ts

| Before | After |
| --- | --- |
| Open Spotify from Orca to like tracks. Orca likes them through the app. | Open Spotify from Orca to like tracks. |
| Sign in to Spotify again in Settings to let Orca change your liked songs. | Sign in to Spotify again in Settings to like tracks. |
| Spotify turned the change down. | Spotify refused the change. |
| Spotify does not know this track. | Spotify doesn't know this track. |
| The like did not go through ({detail}). | The change didn't go through ({detail}). |

### picture.ts

| Before | After |
| --- | --- |
| Your color stands for you. | Using your color. |
| Your picture stands for you. | Using your picture. |
| Your {service} picture stands for you. | Using your {service} picture. |
| The {service} picture could not be fetched: {why}. | Couldn't get your {service} picture: {why}. |
| Sign in to {service} again in Settings, so Orca may read your profile picture. | Sign in to {service} again in Settings to use your profile picture. |
| Open {service} from Orca first: Orca reads the picture from the app. | Open {service} from Orca first. |

### players.ts

| Before | After |
| --- | --- |
| {name} was not started by Orca, so tracks load through a link. Restart {name} to load them directly. This stops what it is playing. | {name} wasn't started by Orca, so tracks load through a link. Restart {name} to load them directly. This stops what it's playing. |
| {name} could not be restarted ({reason}). | Couldn't restart {name} ({reason}). |
| {name} is running, but Windows does not show it as a music player yet. Play something in {name} once, then try again. | {name} is running, but Windows doesn't show it as a music player yet. Play something in {name} once, then try again. |
| The players could not be checked ({reason}). | Couldn't check the players ({reason}). |
| {name} could not be opened ({reason}). | Couldn't open {name} ({reason}). |

### pod.ts

| Before | After |
| --- | --- |
| The code was entered wrongly too often and no longer works. | The code was entered wrong too many times and no longer works. |
| Somebody is joining already. | Someone is already joining. |
| No new invitation could be made. | Couldn't make a new invitation. |
| The player's volume cannot be read. | Can't read the player's volume. |
| {service} is not running. | {service} isn't running. |
| Orca cannot search yet. Restart your music player on the home screen, or sign in to your music service in Settings, before the next Pod. | Can't search in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings. |
| The search failed ({reason}). | Search failed ({reason}). |
| Orca cannot read that link now. Before the next Pod, restart your music player from the home screen, or sign in to your music service in Settings. | Can't read that link in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings. |
| The player did not load the track. | The player didn't load the track. |
| The player did not answer in time. If Resync does not help, restart the player. | The player didn't answer in time. If Resync doesn't help, restart the player. |
| The player does not have this track. | The player doesn't have this track. |
| The invitation named a relay server that Orca does not use. The connection was made without it. | The invitation named a relay server that Orca doesn't use. The connection was made without it. |
| Positions are the ones the players report. The sound at the speakers is not measured. | Positions are the ones the players report. The sound at the speakers isn't measured. |
| The compact player could not be opened ({reason}). | Couldn't open the compact player ({reason}). |
| The window could not be put back to its full size ({reason}). | Couldn't restore the full window ({reason}). |
| Always on top could not be changed ({reason}). | Couldn't change Always on top ({reason}). |
| The connection to the host was lost and did not come back. | The connection to the host was lost and didn't come back. |
| The host did not answer. | The host didn't answer. |
| These versions of Orca cannot connect. Update Orca on both computers. | These versions of Orca can't connect. Update Orca on both computers. |
| The Pod takes no guests right now. | The Pod isn't taking guests right now. |
| The host could not be reached. Check the code and both internet connections. | Couldn't reach the host. Check the code and both internet connections. |
| The host did not answer in time. | The host didn't answer in time. |
| This computer could not open a connection. | This computer couldn't open a connection. |
| This window is in a Pod already. | This window is already in a Pod. |
| Orca cannot see {player}. Open {player} and try again ({detail}). | Orca can't see {player}. Open {player} and try again ({detail}). |
| No connection could be opened ({detail}). | Couldn't open a connection ({detail}). |
| No invitation could be made ({what}). | Couldn't make an invitation ({what}). |
| The player did not respond ({what}). | The player didn't respond ({what}). |
| The host did not allow that. | The host didn't allow that. |
| The host did not accept the change. | The host didn't accept the change. |
| The request was not valid ({what}). | The request wasn't valid ({what}). |
| Orca cannot search now. Before the next Pod, restart your music player from the home screen, or sign in to your music service in Settings. | Can't search in this Pod. Before the next one, restart your music player from the home screen, or sign in to your music service in Settings. |
| That is not a Spotify or TIDAL track link. | That isn't a Spotify or TIDAL track link. |
| The catalog did not answer ({detail}). | The catalog didn't answer ({detail}). |
| Orca got an answer it does not understand ({detail}). Try again, or restart Orca. | Orca got an answer it doesn't understand ({detail}). Try again, or restart Orca. |
| The phone can be on any network. The controls and your searches pass through Orca's relay while this is on. No audio does. | Works on any network. While it's on, commands and searches go through Orca's relay. Audio doesn't. |
| Anyone who scans this can control the Pod. The controls and your searches pass through Orca's relay until you stop it or close the Pod. | Anyone who scans this can control the Pod. Commands and searches go through Orca's relay until you stop it or close the Pod. |
| Web Control did not start ({why}). Try again, or use the other way to connect. | Web Control didn't start ({why}). Try again, or use the other option. |

Gone:

- The queue was shuffled

New:

- Move {title} to top
- Remove {title}
- {first} and {second} changed places
- The queue order changed
- Queue cleared

### settings.ts

| Before | After |
| --- | --- |
| When Orca starts and once a day, it asks its release page on GitHub whether there is a newer version, and shows a button in the title bar when there is. Nothing is installed until you press it. | At startup and once a day, Orca asks its release page on GitHub for a newer version and shows a button in the title bar when there is one. Nothing installs until you press it. |
| Orca downloads the new version from its release page on GitHub, checks its signature, replaces this program and starts again. | Downloads the new version from Orca's release page on GitHub, checks its signature, then restarts Orca. |
| The check failed: {reason}. Try again. | Couldn't check for updates: {reason}. Try again. |
| The new version was not installed: {reason}. This version keeps running. | The new version wasn't installed: {reason}. This version keeps running. |
| Orca closes to update. That ends the Pod for everyone in it. | Updating ends the Pod for everyone. |
| Orca closes to update. You leave the Pod, and it goes on without you. | Updating takes you out of the Pod. It goes on without you. |
| A development build does not replace itself. | A development build doesn't update itself. |
| Version not readable | Version unknown |
| The license file could not be read ({reason}). | Couldn't read the license file ({reason}). |
| Sign in to TIDAL so Orca can reach your TIDAL library. The sign-in opens in your browser, and Orca does not see your password. | Sign in to use your TIDAL library. Sign-in opens in your browser, and Orca never sees your password. |
| The sign-in state could not be read ({reason}). | Couldn't read the sign-in state ({reason}). |
| No matches were kept. | No matches were saved. |
| Matches cannot be cleared during a Pod. Leave the Pod, then clear them. | Matches can't be cleared during a Pod. Leave the Pod, then clear them. |
| The matches could not be cleared ({reason}). Close Orca, open it again and clear them. | Couldn't clear the matches ({reason}). Restart Orca and try again. |
| The build details could not be read ({reason}). | Couldn't read the build details ({reason}). |
| the application sent details this screen does not understand | the application sent details this screen doesn't understand |

Gone:

- Through the Spotify app, no sign-in needed
- Open Spotify from Orca to use your library
- Open {service}

### startup.ts

| Before | After |
| --- | --- |
| Orca could not start: {what} ({detail}). | Orca couldn't start: {what} ({detail}). |
| the application sent a progress report it does not understand | the application sent a progress report it doesn't understand |
| it could not reach the application ({reason}) | it couldn't reach the application ({reason}) |
| Orca could not be closed from here ({reason}). Press Alt+F4. | Couldn't close Orca from here ({reason}). Press Alt+F4. |

## Not in the list

"Through the Spotify app, no sign-in needed" and its "Open Spotify" button are gone with the
Spotify row of Sign-in (Settings lists a service there only if it has a sign-in). Opening
Spotify stays where it was, under Music player.

The words in the tray menu and on the loading window did not change. They are the fixed
vocabulary.
