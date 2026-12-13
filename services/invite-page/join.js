// <wtl> project: orca | file: services/invite-page/join.js | author: watchthelight </wtl>
//
// Hands the invitation in this page's address to Orca.
//
// The address is https://<host>/join#<ticket>. A browser keeps the part after the # to itself,
// so the ticket reaches neither this site nor its logs. This script reads it, checks that it
// is written like a ticket, and puts it in the orca://join/ link of the button. Whether the
// ticket is a real one is for Orca to say: nothing is looked up here and nothing is sent.

"use strict";

// What Orca's own reader allows (crates/protocol/src/invite.rs): the letters of base64url
// and at most 256 of them. The shortest ticket has 67.
const SHORTEST = 67;
const LONGEST = 256;

/** The ticket in an address fragment, or null when the fragment is not written like one. */
function ticketIn(fragment) {
  const text = fragment.startsWith("#") ? fragment.slice(1) : fragment;
  if (text.length < SHORTEST || text.length > LONGEST) {
    return null;
  }
  return /^[A-Za-z0-9_-]+$/.test(text) ? text : null;
}

function show() {
  const ticket = ticketIn(window.location.hash);
  const invited = document.getElementById("invited");
  const broken = document.getElementById("broken");
  const open = document.getElementById("open");
  if (ticket === null) {
    broken.hidden = false;
    invited.hidden = true;
    return;
  }
  open.href = "orca://join/" + ticket;
  invited.hidden = false;
  broken.hidden = true;
}

show();
window.addEventListener("hashchange", show);
