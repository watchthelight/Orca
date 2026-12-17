<!-- <wtl> project: orca | file: docs/research/liminal-api.md | author: watchthelight </wtl> -->
# Liminal's public profile interface

Read on 2026-12-17 for Orca 3.0.0 (decision 0027). Liminal (liminaldid.com) is a tracker for
plural and dissociative systems: a system has members (alters) with names, nicknames, pictures,
and a record of who is fronting. Everything below was read from the site's public pages and
from what its own front page sends when a public profile opens. Nothing was signed in to, no
cookie or token of anyone was read, and no password was typed. The site has no published
interface; what follows is what its page does today and can change without notice.

## The tool the owner named: reverse-api-engineer

github.com/kalil0321/reverse-api-engineer, cloned on 2026-12-17 as a tarball of `main` (version
0.17.0 in `pyproject.toml`) into a folder of its own and read before anything was run. Nothing
from it was installed or run.

- License: MIT, copyright 2025 kalil0321.
- What it is: a Python command line (`reverse-api-engineer`, about 16000 lines in `src/`) that
  watches a browser visit a site, saves the traffic as a HAR file, and has a language model
  write an API client from it.
- What it needs: a language model. The default is the Claude Agent SDK, which uses
  `ANTHROPIC_API_KEY` or a Claude Code login (`cli.py` names `ANTHROPIC_API_KEY`,
  `OPENCODE_API_KEY`, `CURSOR_API_KEY` for the others). Other back ends are OpenCode, Codex,
  Cursor, GitHub Copilot, Hermes and a local Ollama. Agent mode drives a browser through
  `npx`-launched tooling (Playwright MCP, Chrome DevTools MCP, or Vercel's agent-browser), and
  its default provider (`chrome-mcp`) drives the person's own Chrome "so you keep existing
  sessions/cookies", which asks for Chrome's remote debugging to be switched on.
- What it sends where: the captured traffic and the page's content go to whichever model
  provider is configured, as the agent's input. The only other addresses in its code are a
  version check against `pypi.org`, the documentation site `reverseapi.dev` and local loopback
  servers. No analytics or telemetry call was found in `src/`.
- Why it was not used: every way to run it needs a model credential (an API key or a signed-in
  model account) or the owner's real browser session. The owner's rule is that no credential is
  fetched or used for this. So this path stopped there and the site was read by hand, which for
  a page that makes four requests is also the smaller job. It remains a fit for a later
  session in which the owner provides a key on purpose.

## Method

Two public profiles, `liminaldid.com/sameoldshell/` and `liminaldid.com/public/geministarlights/`,
no sign-in. The front page, `robots.txt`, `privacy`, `sitemap.xml` and `faq`, `about` and
`features` were fetched once each with `curl`. The site's script (`/assets/index-*.js`, 3 MB)
was fetched once and read for what a public profile calls. Then the four calls a public profile
makes were made once per profile, 8 requests, with the key the page's own script holds (below).
No headed browser was opened. Total requests to liminaldid.com: 8 page or file loads, plus 8
calls to its data service.

## What the site is

A single page application (Vite build, served by Netlify behind Cloudflare). `/`, `/public/<name>/`
and `/<name>/` all return the same 8.5 KB shell that loads `/assets/index-<hash>.js`; the
profile is drawn in the browser from calls to the data service. Its data service is
Supabase (PostgREST over HTTPS, row-level security enforced in the database, as the privacy
policy says). The script names the project address `https://kxjalsdqzvlqqakfaico.supabase.co`
and a publishable key (`sb_publishable_...`) that every visitor's browser receives. The site also
proxies the service at `https://liminaldid.com/sb` for its own pages.

Routes found in the script: `/public/<username>`, `/public/<username>/<member id>`.
`/<username>/` is a short form the site also serves.

## The calls of a public profile

Every request carries the header `apikey: <the publishable key>`. A public visitor sends no
`Authorization` header. Responses were `200` with `application/json`, no cache headers, no rate
limit headers, behind Cloudflare.

| # | Request | Answer |
|---|---|---|
| 1 | `GET /rest/v1/profiles?select=id,system_id,system_name,display_name,avatar_url,bio,accent_color,username,public_profile_enabled,banner_url&username=ilike.<name>&public_profile_enabled=eq.true` with `Accept: application/vnd.pgrst.object+json` | One object, or HTTP 406 when there is none. |
| 2 | `POST /rest/v1/rpc/public_profile_systems` `{"p_username": "<name>"}` | `[{"id", "name"}]`: the systems of the profile. |
| 3 | `POST /rest/v1/rpc/get_shared_members` `{"p_system_ids": ["<id>"], "p_member_ids": null}` | A list of members. A public visitor gets those whose `visibility` is `public`. |
| 4 | `POST /rest/v1/rpc/get_public_fronting` `{"p_username": "<name>"}` | Who is fronting. |

The page repeats call 4 every 60 seconds while it is open (`setInterval(r, 6e4)`).

### Data shapes

Profile (call 1): `id`, `system_id`, `system_name`, `display_name`, `avatar_url` (a string,
empty when none), `bio`, `accent_color` (`#rrggbb`), `username`, `public_profile_enabled`
(boolean), `banner_url`.

Member (call 3), 29 fields, of which Orca reads: `id`, `name`, `aka` (the nicknames, one string,
separated by commas, or `null` or empty), `avatar_url` (or `null`), `color`, `visibility`
(`public`, `friends`), `deleted_at`, `currently_fronting`, `presence_type` (`fronting` or
`null`). The others (`pronouns`, `description`, `mood`, `role`, `tags`, `theme`, `custom_fields`,
`subsystem`, `section`, `split_from`, `status`, `status_message`, ...) are not read.

Front (call 4): `{"enabled": bool, "others": int, "looks": {kind: label}, "profile": {...},
"fronters": [{"id", "name", "color", "since", "pronouns", "avatar_url", "presence_type"}]}`.
`enabled` is false when the system does not share who is fronting. `presence_type` is
`fronting`, `near-front`, `co-conscious`, `blending` or `passive`; `looks` are the labels a
system gives those kinds. The front answer has no nicknames: they come from call 3 by `id`.

Picture hosts seen: `media.liminaldid.com` (Liminal's own storage, WebP files, 4 to 40 KB),
`cdn.pluralkit.me` (a member imported from PluralKit keeps its picture there) and
`cdn1.pluralspace.app` (a banner).

### The two test profiles on 2026-12-17

| Profile | System | Public members | Fronting |
|---|---|---|---|
| `sameoldshell` | Silly Goose Squad | 6 | 1 (Mihou, nickname Macaque) |
| `geministarlights` | A Stellar Constellation (shown as "Gemini") | 4 | 1 (Sage, 5 nicknames) |

Recorded fixtures with made-up ids and pictures, ASCII only, are in
`crates/app/fixtures/liminal/`.

## Authentication of a signed-in user

Read on 2026-12-17 from a new tab in the owner's signed-in Chrome, read only, closed after.
The tool shows each request's address and status and hides its headers and bodies, so the
bearer token was not seen and no cookie, token or member data was copied. What it showed:

- A signed-in `liminaldid.com/app` loads and then asks the data service directly (not through
  the `/sb` proxy) for: `profiles?select=*&id=eq.<user id>`, `systems?created_by=eq.<user id>`,
  `rpc/members_slim` (POST, `offset=0&limit=1000`; the body names the system), `front_log?select=
  member_id,started_at&system_id=eq.<system>&ended_at=is.null`, `memories`, `notifications`,
  `glossary_terms`, `systems?select=health_vault|custom_tags`, and one `PATCH` of the person's
  own profile row that the page makes by itself at every load. The public calls of the section
  above are not among them.
- So a signed-in page reads the person's own members with `members_slim` and who is fronting
  with `front_log` rows that have no `ended_at`, plus `currently_fronting` on the member rows
  (the script of the site does this: `RM` in the front code).
- Orca reads these two through the page itself (decision 0027): nothing of the session is
  asked for.

What the script and the stock Supabase client show about the session:

- Sign-in is by email and password, or Google. The session is a Supabase session: a short JWT
  access token and a refresh token, kept by the page in the browser's local storage, and sent as
  `Authorization: Bearer <access token>` next to the `apikey` header on every call.
- With a session the same calls return more: `visibility = friends` members for friends, and
  the person's own system in full (members of any visibility, front history, groups).
- The page also calls `create_widget_token` (an RPC for a signed-in user) and hands the result
  to an Android widget with `setAuth`. A narrower token made for a widget is a better thing for
  Orca to hold than the session, if it can be made without Orca ever seeing the password.
- Private mode (the privacy policy) encrypts health data, diary, therapy notes and private
  memories on the person's device with a passphrase. Nothing Orca reads is in that set.

## Rate limits

None is published, and none was seen in the headers. Cloudflare sits in front of both the site
and the data service, and Supabase has its own limits by project. Orca's reading is a few
requests an hour (decision 0027): four on connecting and every six hours, one every five
minutes in between, with a wait of ten minutes after a failure, doubled to an hour at most.

## Terms and robots

- There is no terms of service page: `/terms` and `/tos` return the application shell, and the
  script has no terms text. The privacy policy (`/privacy`) is the only legal text.
- The privacy policy says: "anyone with a link can see what you have made public", visibility
  is private, friends or public per item, and "the public receives only what you have made
  public", enforced by row-level security. It says there are no analytics, no advertising, and
  that content is not used to train models. It names Supabase and Netlify as its providers and
  Google Fonts for fonts. It says nothing for or against automated access.
- `robots.txt` is Cloudflare-managed. It carries content signals `search=yes, ai-train=no,
  use=reference` and, for all other agents, `Disallow: /` with `Allow` lines for `/`, `/privacy`,
  `/about`, `/features`, `/faq`, `/import`, `/delete-account`, `/sitemap.xml` and icons. So the
  profile pages (`/public/...`) are not allowed to crawlers. It names `ClaudeBot`, `GPTBot`,
  `anthropic-ai` and others as disallowed training crawlers. The comments say it keeps
  public profiles from being "aggregated by a crawler". A crawler is a program that collects
  pages by itself; Orca reads one profile that its own listener gave the address of, on
  the listener's computer, a few times an hour, and aggregates nothing. That is a reading of
  the rule and not a permission: the owner should decide, and the safest course is to ask
  Liminal's operator (an independent developer, per the privacy policy) before 3.0.0 ships.
- Nothing forbids reading a public profile with a program. The profile owner chose "public".
  A system that is not public, or a member that is not public, is never returned to Orca.

## What could change, and what Orca does

The site is a single developer's application on a hosted database, and its data calls are its
own. Calls, field names, the key and the project address can change in any release. Orca reads
each answer for what it holds, takes the key from the site's front page and script when it is
needed (so it is not in Orca's source), looks for it again once when the service refuses it,
and when an answer is not the shape known keeps the last good picture and writes one line to
the log (liminal.rs). Nothing is shown to the listener except that a profile address names no
public profile.
