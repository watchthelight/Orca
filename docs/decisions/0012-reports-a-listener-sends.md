<!-- <wtl> project: orca | file: docs/decisions/0012-reports-a-listener-sends.md | author: watchthelight </wtl> -->
# 0012: Reports a listener chooses to send

- Status: accepted
- Date: 2026-12-13
- Changes: SECURITY.md ("no analytics"), the directive's section 21 ("No analytics by default")

## Context

Up to 1.1.0 Orca kept no log file, caught no crash and sent nothing about itself. When something
went wrong on a listener's computer there was nothing to look at. The owner asked for 1.2.0
(2026-12-13): a "Send Logs" button with a box for what happened, a crash handler with a crash
report window, an opt-in choice to send usage data "off unless the user turns it on. Gather only
what it needs", and a support address in the app. Asked where reports should go, he chose a
Cloudflare Worker at `api.orca.watchthelight.org` ("pick the best spot for us").

The directive (section 21) says "No analytics by default." It does not forbid a choice the
listener makes.

## Decision

1. Orca keeps a log, `logs\orca.log` and `logs\orca.1.log` in its data folder, 1 MiB each. Only
   Orca's own crates write to it; the network library's own logging is not heard, because its
   lines name addresses. Every line is scrubbed before it is written (`crates/diag/src/scrub.rs`):
   invitation links, the part of an address after `#`, email addresses, IP addresses, the account
   name in a profile path, and any run of 24 or more token characters.
2. A panic writes a crash note before the process ends. An exception nothing handles reaches a
   Windows unhandled-exception filter that writes the exception code and the module and offset,
   without allocating (`crates/diag/src/native.rs`). The next start asks about the oldest note.
3. Something leaves the computer only when the listener sends it: "Send logs", the crash window's
   Send, or the usage counts after they switched them on. The window shows what will be sent
   first. The only address is `https://api.orca.watchthelight.org/v1/{logs,crash,usage}`
   (`crates/diag/src/report.rs`): https, default port, no redirects, no proxy, 512 KiB at most.
4. The usage counts carry no id of any kind. A report holds the version, the Windows build, and
   counts: Pods with role, the two services, length rounded up to 5 minutes, corrections and the
   median drift rounded to 5 ms; searches, pasted links, compact player uses and crashes. At most
   one report a day. Switching them off throws away what was not sent.
5. The service (`services/reports`) stores logs and crash reports in R2 for 90 days and emails
   the owner; usage rows go to D1 and are deleted after 400 days. It stores no IP address,
   header or cookie. The request address is only the key of a rate limit of ten a minute.

## Consequences

- Orca now has an outside service of its own. Putting it on the internet stays the owner's
  decision each time (CLAUDE.md), and its token is scoped to this Worker's needs.
- SECURITY.md and the threat model list the new files, the new destination and what it learns.
- A crash in WebView2's own processes is not caught: WebView2 restarts them and reports to
  Microsoft under Microsoft's terms.
- The privacy policy in docs/legal/privacy.md is the listener-facing account of all of this and
  ships in the app.
