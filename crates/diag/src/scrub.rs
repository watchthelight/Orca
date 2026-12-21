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
//! - member records from older Liminal debug messages;
//! - labelled Pod codes and common credential headers, fields and callback parameters;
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
        // Old Debug output can include nested rows, names and pictures. Pretty
        // output in a crash note spans indented lines. The file logger flattened
        // those lines to spaces. Keep the next log entry or stack heading.
        rule(
            concat!(
                r"\b(?:Signed \{\s+members:|Member \{\s+id:|Fronter \{\s+member:",
                r"|Snapshot \{\s+username:|State \{\s+status: \w+,\s+username:)",
                r"[^\r\n]*(?:\r?\n[ \t]+[^\r\n]*)*(?:\r?\n\})?",
            ),
            "[private]",
        ),
        rule(r"(?i)\borca://\S+", "[link]"),
        rule(r"(?i)(https?://[^\s#]+)#\S*", "$1#[removed]"),
        rule(
            r#"(?i)(\b(?:cookie|set-cookie|authorization|x-api-key)["']?[ \t]*[:=])[^\r\n]*"#,
            "$1 [removed]",
        ),
        rule(r"(?i)(\b(?:bearer|basic)[ \t]+)\S+", "$1[removed]"),
        rule(r"(?i)([?&](?:code|state)=)[^&\s]+", "$1[removed]"),
        // Structured errors can quote the value, including spaces or escaped quotes.
        rule(
            concat!(
                r"(?i)(\b(?:(?:access|refresh|id)[_-]?token|token|client[_-]?secret",
                r#"|password|code[_-]?verifier|api[_-]?key)\b["']?[ \t]*[:=][ \t]*)"#,
                r#"(?:"(?:\\.|[^"\\\r\n])*"|'[^'\r\n]*'|[^\s,;&]+)"#,
            ),
            "$1[removed]",
        ),
        rule(
            r"(?i)(\b(?:pod|invite|join) code[ :=]+)[23456789ABCDEFGHJKMNPQRSTUVWXYZ](?:[ -]?[23456789ABCDEFGHJKMNPQRSTUVWXYZ]){5}\b",
            "$1[removed]",
        ),
        rule(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}\b", "[email]"),
        // Version 6: five groups or more, or a run of zeros left out (`::`). A clock time has
        // three groups and no `::`, and stays.
        rule(r"(?i)\b(?:[0-9a-f]{1,4}:){4,7}[0-9a-f]{1,4}\b", "[ip]"),
        rule(r"(?i)\b(?:[0-9a-f]{1,4}:){1,6}:(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4})*)?", "[ip]"),
        rule(r"\b(?:\d{1,3}\.){3}\d{1,3}\b", "[ip]"),
        rule(r"(?i)([a-z]:[\\/]+users[\\/]+)[^\\/\r\n]+", "$1[user]"),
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
    fn old_member_debug_output_does_not_reach_a_report() {
        let old = "late Signed { members: Array [Object { \"name\": \"OldFront\" }], front: [] }\nnext line";
        assert_eq!(scrub(old), "late [private]\nnext line");
        let old = "failed Member { id: \"private-id\", name: \"OldFront\" }";
        assert_eq!(scrub(old), "failed [private]");
        // Older loggers replaced newlines in pretty Debug output with spaces.
        let flat = "late Signed {     members: Array [Object { name: OldFront }],     front: [] }";
        assert_eq!(scrub(flat), "late [private]");
        let note = "late Signed {\n    members: Array [\n        OldFront\n    ],\n    front: []\n}\nstack:";
        assert_eq!(scrub(note), "late [private]\nstack:");
        assert_eq!(scrub(&note.replace('\n', "\r\n")), "late [private]\r\nstack:");
    }

    #[test]
    fn credentials_and_pod_codes_are_removed_even_when_short() {
        for input in [
            "Authorization: Bearer short.test/value",
            "authorization: Basic short/value=",
            "Cookie: sid=short; next=short",
            r#"{"Cookie":"sid=short"}"#,
            "X-Api-Key: short",
            "X-Api-Key=short",
            "authorization=short",
            "cookie=sid=short; other=short",
            r#"{"accessToken":"short","refreshToken":"short","clientSecret":"short"}"#,
            "https://localhost/callback?code=short&state=ok",
            r#"{"access_token":"short","refresh_token":"short"}"#,
            "client_secret=short",
            "password: \"short word\"",
            "invite code: K7VX4P",
            "Pod code K7V-X4P",
        ] {
            let clean = scrub(input);
            assert!(!clean.contains("short") && !clean.contains("K7V"), "{clean}");
        }
        assert_eq!(scrub("code: 0xc0000005"), "code: 0xc0000005");
    }

    #[test]
    fn addresses_and_names_are_taken_out() {
        assert_eq!(scrub(r"C:\\Users\\Example User\\file"), r"C:\\Users\\[user]\\file");
        assert_eq!(scrub("from owner@example.org said"), "from [email] said");
        assert_eq!(scrub("peer 203.0.113.7:4433 up"), "peer [ip]:4433 up");
        assert_eq!(scrub("peer 2001:db8::1 up"), "peer [ip] up");
        assert_eq!(
            scrub(r"read C:\Users\you\AppData\Local\x"),
            r"read C:\Users\[user]\AppData\Local\x"
        );
        assert_eq!(
            scrub("at C:/Users/example user/src/file.rs:12"),
            "at C:/Users/[user]/src/file.rs:12"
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
