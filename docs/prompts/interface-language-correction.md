<!-- <wtl> project: orca | file: docs/prompts/interface-language-correction.md | author: watchthelight </wtl> -->

# Orca — Interface Language Correction

Apply a strict functional writing standard across the entire application.

Remove all catchphrases, slogans, promotional language, emotional framing, filler text, and AI-generated prose.

Orca does not need a tagline. The name stands on its own.

Every word displayed in the application must serve one of four purposes:

- Identify something.
- Perform an action.
- Communicate a state.
- Explain something necessary that is not otherwise obvious.

If text does not serve one of these purposes, delete it.

## Prohibited language

Remove phrases such as:

- Different platforms. Same moment.
- Music, together.
- Listen without boundaries.
- Your music. Your people.
- Seamlessly connect.
- Elevate your listening experience.
- Stay perfectly in sync.
- A shared musical journey.
- Your personal listening space.
- Experience music like never before.
- Welcome to Orca.
- Ready to dive in?
- Let's get connected.
- Effortless synchronization.
- Where music meets connection.

Do not introduce nautical puns simply because the application is named Orca.

Do not replace these phrases with alternative marketing copy. Remove them entirely.

## Approved interface vocabulary

Use concise, ordinary, human-readable language.

Home:
- Orca
- Create a Pod
- Join a Pod
- Settings

Provider selection:
- Music player
- Spotify
- TIDAL
- Open Spotify
- Open TIDAL
- Not running
- Connected

Invitations:
- Invite
- Pod code
- Copy link
- Copy code
- Join
- Waiting for your friend
- Pod is full
- Invalid code

Playback:
- Play
- Pause
- Next
- Previous
- Repeat
- Shuffle
- Volume

Queue:
- Queue
- Up next
- Add tracks
- Play next
- Move to top
- Remove
- Clear queue
- Queue is empty

Connection:
- In sync
- Connecting…
- Reconnecting…
- Disconnected
- Waiting for host
- Track unavailable
- Resync
- Leave Pod
- End Pod

Technical settings:
- Sync
- Offset
- Drift
- Latency
- Jitter
- Correction threshold
- Correction interval
- Transport
- Restore defaults
- Export diagnostics

## Writing rules

Use sentence case. Avoid title case except for proper nouns.

Never use uppercase text for decorative headings. Technical abbreviations such as RTT and P2P are acceptable.

Do not place subtitles beneath self-explanatory headings.

Do not place descriptions beneath self-explanatory buttons.

Do not congratulate the user for completing ordinary actions.

Do not describe the application to someone who is already using it.

Do not use exclamation marks to manufacture enthusiasm.

Do not use emojis.

Do not use unnecessary adjectives or adverbs.

Do not personify the application.

Avoid redundant labels. If an icon, position, or existing label communicates something unambiguously, do not repeat it.

Use tooltips for unfamiliar technical controls rather than permanently displaying explanatory paragraphs.

Error messages should identify the actual problem and, when necessary, provide the next useful action.

## Visual relationship

Text is part of the composition, not a mechanism for filling empty space.

Allow the Sunrise and Luminous environments to establish the atmosphere without describing that atmosphere through words.

The home screen does not require a hero heading. Create a Pod and Join a Pod are sufficient.

The playback screen does not require a prominent Now playing heading if the artwork, track title, and controls already establish that context.

The queue does not require an explanation of collaborative listening.

The diagnostics strip should display measured information directly:

P2P · RTT 38ms · Offset +12ms · Drift −24ms

No accompanying promotional sentence is necessary.

## Enforcement

Audit every user-facing string in the repository.

Remove conflicting catchphrases from the README, application metadata, installer, release descriptions, and interface.

Maintain a centralized interface string catalog where appropriate.

Review the rendered application after removing unnecessary text. Rebalance spacing and composition rather than filling the newly available space with decorations.

Do not merely shorten AI-generated sentences. Replace them with ordinary functional language, or remove them entirely.

Orca should communicate like a well-designed native operating-system utility or music player: precise, familiar, concise, and unobtrusive.

No slogans. No filler. Just functionality.
