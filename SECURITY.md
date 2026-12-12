<!-- <wtl> project: orca | file: SECURITY.md | author: watchthelight </wtl> -->
# Security

## Reporting a problem

Write to admin@watchthelight.org. Say what was observed, on which build, and how to reproduce it.
Do not open a public issue for anything that could be used against a user.

## What Orca handles

| Data | Where it lives | Leaves the machine? |
| --- | --- | --- |
| Display name, avatar choice | settings file under the user's profile | sent to the other participant of a Pod |
| Pod state: track identity (ISRC, text), playhead, queue | memory of both instances | sent between the two participants, encrypted |
| Invitation code and link token | memory of the host, the clipboard when the user copies it | shared by the host on a channel the host picks |
| Provider sign-in tokens (when a web API is connected) | Windows Credential Manager | sent only to that provider's own API |
| Audio | never touched | never |
| Artwork | fetched by each instance from its own provider, held in memory | never sent to the other participant |
| Diagnostics | bounded in memory; exported only when the user asks, with identifiers redacted | only if the user shares the export |

Orca has no accounts, no analytics and no advertising. It collects no provider passwords and reads
no cookies, caches or tokens that belong to the Spotify or TIDAL clients.

## Rules the code follows

- No secret in git, in logs or in the shipped app. Client secrets are used only by development
  probes and stay in the developer's vault. The shipped app signs in with PKCE, which needs none.
- Peers authenticate each other and all traffic between them is encrypted end to end, including when
  a relay carries it.
- Invitation tokens come from the operating system's random generator. Codes expire, can be revoked,
  and joining is rate limited. A short code finds the host; it is never the only proof of who joins.
- Every message has a size limit and a schema. Anything else closes the connection.
- Peer-supplied and provider-supplied text is rendered as text. It never reaches `innerHTML`, a URL
  or a shell command.
- `orca://` links are parsed with a strict grammar. A link can only open the join screen with the
  code filled in. It cannot start an action.
- The interface runs under a restrictive content security policy, and each window gets only the
  Tauri capabilities that its own features need.
- No listening socket is opened to the public network for control. The embedded host accepts
  connections from authenticated Orca peers and from nobody else.
- Router and firewall settings are never changed unless the user has said yes to a prompt that
  explains the change in plain language.

## Builds

Release builds come from GitHub Actions, from a tag, with SHA-256 sums published next to the
installer. Builds are unsigned until a code-signing certificate exists, and the release notes say so:
Windows SmartScreen will warn on first run. No token or repository credential is compiled into the
app.

## Threat model

The full model (assets, attackers, mitigations, what remains) is written in G1 and will live at
docs/architecture/threat-model.md.
