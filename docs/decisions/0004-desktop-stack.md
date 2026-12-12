<!-- <wtl> project: orca | file: docs/decisions/0004-desktop-stack.md | author: watchthelight </wtl> -->
# 0004: Tauri 2, Rust, Svelte 5 and TypeScript, with a text-rendering check before the design is fixed

- Status: accepted, with one condition to verify in G2
- Date: 2026-12-11
- Gate: G0 (versions get pinned when the app is scaffolded in G2)

## Context

The directive prefers "Tauri 2 desktop shell", a "Rust native backend", "Svelte 5 or React with
TypeScript", Vite and Tokio, and says: "Avoid Electron unless a specific, demonstrated technical
requirement necessitates it." It sets a memory target that counts WebView2 processes and asks for
corners to be validated "against the actual WebView2 runtime".

Two facts from the development machine bear on this:

- WebView2 runtime 159 is installed. The CSS `corner-shape` property that the continuous-corner
  primitive wants shipped in Chromium 139
  ([continuous-corners.md](../research/continuous-corners.md)).
- The owner rejected WebView2 once before. In another project in October 2026 he compared the same
  page in a Tauri window and in Chromium at 150 percent display scaling, found the text under
  WebView2 heavier and smeared, and moved that project to Electron. The display still runs at 150
  percent.

## Decision

ORCA is built on Tauri 2 with a Rust workspace behind it, Svelte 5 with TypeScript for the interface
and Vite as the build tool. Svelte is chosen over React because the interface is mostly fine-grained
animated state (positions, telemetry, queue motion), which Svelte updates without a virtual DOM pass,
and because its runtime is small.

Everything that matters lives in Rust crates that do not depend on Tauri: protocol, session host,
transport, synchronization, track resolver, provider adapters. The shell is a thin layer. That keeps
the engine testable without a window and keeps the shell replaceable.

## Condition

Before the visual design is fixed in G2, text rendering is tested in the real Tauri window at 150
percent scaling against Chrome, with the candidate fonts, on opaque and on translucent surfaces, with
and without the WebView2 options that affect text contrast. The captures go to the owner. If the
result is not acceptable and no WebView2 setting fixes it, that is the "demonstrated technical
requirement" the directive asks for, and the shell moves to Electron while the Rust crates stay as
they are.

## Consequences

- The WebView2 runtime is a prerequisite on the user's machine. The installer has to handle a
  missing runtime.
- Capabilities and the content security policy are written per window, strict by default.
- The engine crates must not import `tauri`. A change of shell touches `apps/desktop` only.
