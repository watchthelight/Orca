// <wtl> project: orca | file: apps/desktop/src/lib/invite.ts | author: watchthelight </wtl>
//
// The HTTPS form of an invitation link.
//
// The engine makes `orca://join/<ticket>`. A chat program does not turn that into something
// to click, so what "Copy link" hands over is `https://<host>/join#<ticket>`: the page on
// that host passes the ticket on to Orca (services/invite-page). The ticket is the same in
// both forms, and the join field reads either (crates/protocol/src/invite.rs).

/** The host of the invitation page (docs/decisions/0010-the-invitation-host.md). */
export const INVITE_HOST = "orca.watchthelight.org";

const OWN_PREFIX = "orca://join/";
/** A Pod code has six symbols. A code has no HTTPS form: the page hands on tickets only. */
const CODE_LENGTH = 6;

/**
 * The link to copy for an invitation link of the engine: the HTTPS form for a ticket, and
 * the link as it is for anything else.
 */
export function linkToCopy(link: string): string {
  if (!link.startsWith(OWN_PREFIX)) {
    return link;
  }
  const ticket = link.slice(OWN_PREFIX.length);
  if (ticket.length <= CODE_LENGTH || !/^[A-Za-z0-9_-]+$/.test(ticket)) {
    return link;
  }
  return `https://${INVITE_HOST}/join#${ticket}`;
}
