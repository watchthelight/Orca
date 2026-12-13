// <wtl> project: orca | file: crates/diag/src/scrub.rs | author: watchthelight </wtl>
//! Takes out of a line what could say who somebody is or let somebody into a Pod, before the
//! line is written to the log or put into a report.
//!
//! Orca's own messages are written not to carry such things in the first place (the transport
//! never prints a code or a ticket, a secret's `Debug` hides it). This is the second net, for a
//! message that quotes something it was handed: an error from a service, a path, an address.
//!
//! What it replaces:
//! - invitation links and the part of any address after `#`, which is where a ticket travels;
//! - email addresses;
//! - IP addresses, version 4 and 6;
//! - the account name in a Windows profile path (`C:\Users\<name>`);
//! - any run of 24 or more letters, digits and token signs, which covers tokens, tickets, keys
//!   and endpoint ids.

use std::sync::LazyLock;

use regex::Regex;

struct Rule {
    pattern: Regex,
    with: &'static str,
}

fn rule(pattern: &str, with: &'static str) -> Rule {
    // The patterns are fixed text, checked by the tests below.
    #[allow(clippy::expect_used)]
    Rule { pattern: Regex::new(pattern).expect("a scrub pattern"), with }
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        rule(r"(?i)\borca://\S+", "[link]"),
        rule(r"(?i)(https?://[^\s#]+)#\S*", "$1#[removed]"),
        rule(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}\b", "[email]"),
        // Version 6: five groups or more, or a run of zeros left out (`::`). A clock time has
        // three groups and no `::`, and stays.
        rule(r"(?i)\b(?:[0-9a-f]{1,4}:){4,7}[0-9a-f]{1,4}\b", "[ip]"),
        rule(r"(?i)\b(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*)?", "[ip]"),
        rule(r"\b(?:\d{1,3}\.){3}\d{1,3}\b", "[ip]"),
        rule(r"(?i)([a-z]:\\users\\)[^\\/\s]+", "${1}[user]"),
        // Without `/`, so that a path or an address keeps its parts.
        rule(r"[A-Za-z0-9_\-+=]{24,}", "[removed]"),
    ]
});

/// The line with what [this module](self) lists replaced.
pub fn scrub(line: &str) -> String {
    let mut text = line.to_owned();
    for rule in RULES.iter() {
        if rule.pattern.is_match(&text) {
            text = rule.pattern.replace_all(&text, rule.with).into_owned();
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::scrub;

    #[test]
    fn links_and_tickets_are_taken_out() {
        assert_eq!(scrub("opened orca://join/K7VX4P now"), "opened [link] now");
        assert_eq!(
            scrub("copied https://orca.watchthelight.org/join#endpointabc123"),
            "copied https://orca.watchthelight.org/join#[removed]"
        );
        assert_eq!(
            scrub("copied https://orca.watchthelight.org/j#Ab3dE9xYz012"),
            "copied https://orca.watchthelight.org/j#[removed]"
        );
    }

    #[test]
    fn addresses_and_names_are_taken_out() {
        assert_eq!(scrub("from owner@example.org said"), "from [email] said");
        assert_eq!(scrub("peer 203.0.113.7:4433 up"), "peer [ip]:4433 up");
        assert_eq!(scrub("peer 2001:db8::1 up"), "peer [ip] up");
        assert_eq!(
            scrub(r"read C:\Users\you\AppData\Local\x"),
            r"read C:\Users\[user]\AppData\Local\x"
        );
    }

    #[test]
    fn long_tokens_are_taken_out_and_ordinary_words_stay() {
        assert_eq!(scrub("token eyJhbGciOiJIUzI1NiJ9abcdefgh end"), "token [removed] end");
        assert_eq!(
            scrub("tidal load settled at mixer 0.020, own Some(0.04)"),
            "tidal load settled at mixer 0.020, own Some(0.04)"
        );
        assert_eq!(scrub("version 1.2.0 at 12:30:01"), "version 1.2.0 at 12:30:01");
    }
}
