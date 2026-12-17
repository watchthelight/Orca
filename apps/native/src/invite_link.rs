// <wtl> project: orca | file: apps/native/src/invite_link.rs | author: watchthelight </wtl>
//! The HTTPS form of an invitation link (apps/desktop/src/lib/invite.ts).
//!
//! The engine makes `orca://join/<ticket>`. A chat program does not turn that into something to
//! click, so what "Copy link" hands over is `https://<host>/join#<ticket>`: the page on that
//! host passes the ticket on to Orca (docs/decisions/0010-the-invitation-host.md). The ticket is
//! the same in both forms, and the join field reads either.

/// The host of the invitation page.
pub const INVITE_HOST: &str = "orca.watchthelight.org";

const OWN_PREFIX: &str = "orca://join/";
/// A Pod code has six symbols. A code has no HTTPS form: the page hands on tickets only.
const CODE_LENGTH: usize = 6;

/// The link to copy for an invitation link of the engine: the HTTPS form for a ticket, and the
/// link as it is for anything else.
pub fn https_form(link: &str) -> String {
    let Some(ticket) = link.strip_prefix(OWN_PREFIX) else { return link.to_owned() };
    let plain = ticket.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if ticket.len() <= CODE_LENGTH || !plain {
        return link.to_owned();
    }
    format!("https://{INVITE_HOST}/join#{ticket}")
}

#[cfg(test)]
mod tests {
    use super::https_form;

    #[test]
    fn a_ticket_gets_its_https_form_and_nothing_else_does() {
        assert_eq!(
            https_form("orca://join/AbC-123_xyzQ"),
            "https://orca.watchthelight.org/join#AbC-123_xyzQ"
        );
        assert_eq!(https_form("orca://join/K7VX4P"), "orca://join/K7VX4P");
        assert_eq!(https_form("orca://join/has space ticket"), "orca://join/has space ticket");
        assert_eq!(https_form("https://example.org/x"), "https://example.org/x");
    }
}
