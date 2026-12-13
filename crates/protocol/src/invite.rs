// <wtl> project: orca | file: crates/protocol/src/invite.rs | author: watchthelight </wtl>
//! Invitations: codes, tickets, links, and the keys and proofs made from them.
//!
//! The rules are in `docs/architecture/invitations.md`, the reasoning in
//! `docs/decisions/0006-invitations-without-a-server.md`. Everything here is a pure function of
//! its arguments, except `Code::random` and `random_secret`, which ask the operating system for
//! random bytes.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use data_encoding::BASE64URL_NOPAD;
use thiserror::Error;

use crate::message::Proof;

// ---------------------------------------------------------------------------------------------
// Codes
// ---------------------------------------------------------------------------------------------

/// The 31 symbols of a code. No 0, 1, I, L or O, which are easy to confuse.
pub const CODE_ALPHABET: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// Symbols in a code.
pub const CODE_LEN: usize = 6;

/// A six-symbol invitation code. A convenience, not a strong secret: see the decision record.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code([u8; CODE_LEN]);

/// Text that is not a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CodeError {
    /// A symbol that no code contains.
    #[error("codes never contain 0, 1, I, L or O, or anything but letters and digits")]
    Symbol,
    /// Not six symbols.
    #[error("a code has six characters")]
    Length,
}

/// The operating system gave no random bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("the operating system's random generator failed")]
pub struct RandomError;

impl Code {
    /// A fresh code from the operating system's random generator.
    pub fn random() -> Result<Self, RandomError> {
        let mut failed = false;
        let code = Self::from_random_bytes(|buffer| {
            failed |= getrandom::fill(buffer).is_err();
        })?;
        if failed { Err(RandomError) } else { Ok(code) }
    }

    /// A code from a source of uniformly random bytes.
    ///
    /// A source that keeps yielding bytes no symbol is made from is broken, and gets an error
    /// instead of a code. A working source runs into that with a chance below one in 10^90.
    pub fn from_random_bytes(mut fill: impl FnMut(&mut [u8])) -> Result<Self, RandomError> {
        let mut symbols = [0u8; CODE_LEN];
        let mut have = 0;
        for _ in 0..4 {
            let mut bytes = [0u8; 16];
            fill(&mut bytes);
            for symbol in bytes.into_iter().filter_map(symbol_for) {
                if have < CODE_LEN {
                    symbols[have] = symbol;
                    have += 1;
                }
            }
            if have == CODE_LEN {
                return Ok(Self(symbols));
            }
        }
        Err(RandomError)
    }

    /// Reads a code as a person typed or pasted it: any letter case, spaces and hyphens allowed.
    pub fn parse(input: &str) -> Result<Self, CodeError> {
        let mut symbols = [0u8; CODE_LEN];
        let mut have = 0;
        for c in input.chars() {
            if c == ' ' || c == '-' {
                continue;
            }
            let upper = c.to_ascii_uppercase();
            let symbol = u8::try_from(upper).ok().filter(|b| CODE_ALPHABET.contains(b));
            let Some(symbol) = symbol else {
                return Err(CodeError::Symbol);
            };
            if have == CODE_LEN {
                return Err(CodeError::Length);
            }
            symbols[have] = symbol;
            have += 1;
        }
        if have == CODE_LEN { Ok(Self(symbols)) } else { Err(CodeError::Length) }
    }

    /// The six symbols.
    pub fn as_str(&self) -> &str {
        // The symbols come from the alphabet, which is ASCII.
        std::str::from_utf8(&self.0).unwrap_or("??????")
    }

    /// The code as shown in the interface: `K7V X4P`.
    pub fn grouped(&self) -> String {
        let text = self.as_str();
        format!("{} {}", &text[..3], &text[3..])
    }
}

/// The symbol made from one random byte. Bytes of 248 and above make none, so that every symbol
/// is equally likely: 248 is eight times 31.
const fn symbol_for(byte: u8) -> Option<u8> {
    if byte < 248 { Some(CODE_ALPHABET[(byte % 31) as usize]) } else { None }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Code {
    /// A code opens a Pod for ten minutes, so it stays out of logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code(..)")
    }
}

// ---------------------------------------------------------------------------------------------
// Tickets
// ---------------------------------------------------------------------------------------------

/// Version byte of a ticket.
pub const TICKET_VERSION: u8 = 1;
/// Bytes of an invitation secret or a one-time pass.
pub const SECRET_LEN: usize = 16;
/// Longest relay address in a ticket.
pub const MAX_RELAY_URL: usize = 120;
/// Longest ticket as text. Longer input is refused before decoding.
pub const MAX_TICKET_TEXT: usize = 256;
/// Longest ticket in bytes.
pub const MAX_TICKET_BYTES: usize = 1 + 32 + SECRET_LEN + 1 + MAX_RELAY_URL;

/// Everything a guest needs to reach a Pod and be let in: where the host is and a secret.
#[derive(Clone, PartialEq, Eq)]
pub struct Ticket {
    /// Public key of the Pod endpoint.
    pub host: [u8; 32],
    /// An invitation secret (from a link) or a one-time pass (from the doorbell).
    pub secret: [u8; SECRET_LEN],
    /// The relay the host can be reached through, when known.
    pub relay: Option<String>,
}

/// Bytes or text that are not a ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TicketError {
    /// Longer than any ticket.
    #[error("too long for an invitation")]
    TooLong,
    /// Not base64url without padding.
    #[error("not an invitation")]
    Encoding,
    /// A version this build does not know. Only the next few version numbers count as that.
    /// Any other first byte is taken for text that never was a ticket.
    #[error("this invitation was made by a newer Orca")]
    Version,
    /// Too short, or bytes left over.
    #[error("the invitation is damaged")]
    Length,
    /// The relay address is not a plain https address.
    #[error("the invitation names a relay that is not a plain https address")]
    Relay,
}

impl Ticket {
    /// The ticket as bytes: version, host key, secret, relay length, relay.
    pub fn to_bytes(&self) -> Result<Vec<u8>, TicketError> {
        let relay = self.relay.as_deref().unwrap_or("");
        if self.relay.is_some() {
            check_relay(relay)?;
        }
        let relay_len = u8::try_from(relay.len()).map_err(|_| TicketError::Relay)?;
        let mut out = Vec::with_capacity(MAX_TICKET_BYTES);
        out.push(TICKET_VERSION);
        out.extend_from_slice(&self.host);
        out.extend_from_slice(&self.secret);
        out.push(relay_len);
        out.extend_from_slice(relay.as_bytes());
        Ok(out)
    }

    /// Reads a ticket from bytes, refusing anything that is not exactly one ticket.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TicketError> {
        let (&version, rest) = bytes.split_first().ok_or(TicketError::Length)?;
        match version {
            TICKET_VERSION => {}
            2..=15 => return Err(TicketError::Version),
            _ => return Err(TicketError::Encoding),
        }
        let (host, rest) = rest.split_first_chunk::<32>().ok_or(TicketError::Length)?;
        let (secret, rest) = rest.split_first_chunk::<SECRET_LEN>().ok_or(TicketError::Length)?;
        let (&relay_len, relay) = rest.split_first().ok_or(TicketError::Length)?;
        if relay.len() != usize::from(relay_len) {
            return Err(TicketError::Length);
        }
        let relay = if relay.is_empty() {
            None
        } else {
            let text = std::str::from_utf8(relay).map_err(|_| TicketError::Relay)?;
            check_relay(text)?;
            Some(text.to_owned())
        };
        Ok(Self { host: *host, secret: *secret, relay })
    }

    /// The ticket as text: base64url without padding.
    pub fn encode(&self) -> Result<String, TicketError> {
        Ok(BASE64URL_NOPAD.encode(&self.to_bytes()?))
    }

    /// Reads a ticket from text.
    pub fn decode(text: &str) -> Result<Self, TicketError> {
        if text.len() > MAX_TICKET_TEXT {
            return Err(TicketError::TooLong);
        }
        let bytes = BASE64URL_NOPAD.decode(text.as_bytes()).map_err(|_| TicketError::Encoding)?;
        Self::from_bytes(&bytes)
    }
}

impl fmt::Debug for Ticket {
    /// The secret stays out of logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ticket").field("relay", &self.relay).finish_non_exhaustive()
    }
}

/// A relay address is `https://`, a host name, an optional port and an optional final slash.
/// Nothing else: no user, no path, no query, no fragment.
fn check_relay(url: &str) -> Result<(), TicketError> {
    let ok = (|| {
        if url.len() > MAX_RELAY_URL {
            return None;
        }
        let rest = url.strip_prefix("https://")?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let (host, port) = match rest.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (rest, None),
        };
        let host_ok = !host.is_empty()
            && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            && host.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric());
        let port_ok = port.is_none_or(|port| {
            !port.is_empty()
                && port.len() <= 5
                && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|n| n != 0)
        });
        (host_ok && port_ok).then_some(())
    })();
    ok.ok_or(TicketError::Relay)
}

/// Sixteen random bytes for an invitation secret or a one-time pass.
pub fn random_secret() -> Result<[u8; SECRET_LEN], RandomError> {
    let mut secret = [0u8; SECRET_LEN];
    getrandom::fill(&mut secret).map_err(|_| RandomError)?;
    Ok(secret)
}

// ---------------------------------------------------------------------------------------------
// Short links
// ---------------------------------------------------------------------------------------------

/// The 62 symbols of a short link's token.
pub const SHORT_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
/// Symbols in a short link's token: 12 of 62, about 71 bits.
pub const SHORT_LEN: usize = 12;
/// What a sealed ticket starts with.
pub const SEALED_VERSION: u8 = 1;
const SEALED_NONCE: usize = 16;
const SEALED_TAG: usize = 32;
/// Longest sealed ticket.
pub const MAX_SEALED_BYTES: usize = 1 + SEALED_NONCE + MAX_TICKET_BYTES + SEALED_TAG;
/// BLAKE3 contexts for what a token derives.
pub const SHORT_ID_CONTEXT: &str = "orca/1 short link id";
pub const SHORT_CIPHER_CONTEXT: &str = "orca/1 short link cipher";
pub const SHORT_MAC_CONTEXT: &str = "orca/1 short link mac";

/// The token of a short link, `https://orca.watchthelight.org/j#<token>`
/// (docs/decisions/0006-invitations-without-a-server.md, "Short links").
///
/// The token never leaves the two people. The report service keeps the ticket sealed under a
/// key made from the token, at an address also made from it: it can neither read the ticket
/// nor find it from anything but the token.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShortToken([u8; SHORT_LEN]);

/// A sealed ticket that does not open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SealError {
    #[error("the invitation is damaged")]
    Damaged,
    #[error(transparent)]
    Ticket(#[from] TicketError),
}

impl ShortToken {
    /// A fresh token from the operating system's random generator.
    pub fn random() -> Result<Self, RandomError> {
        let mut symbols = [0u8; SHORT_LEN];
        let mut have = 0;
        for _ in 0..8 {
            let mut bytes = [0u8; 32];
            getrandom::fill(&mut bytes).map_err(|_| RandomError)?;
            // 248 is four times 62, so every symbol is equally likely.
            for byte in bytes.into_iter().filter(|b| *b < 248) {
                if have < SHORT_LEN {
                    symbols[have] = SHORT_ALPHABET[usize::from(byte % 62)];
                    have += 1;
                }
            }
            if have == SHORT_LEN {
                return Ok(Self(symbols));
            }
        }
        Err(RandomError)
    }

    /// Reads a token: exactly twelve letters and digits, case kept.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes: [u8; SHORT_LEN] = text.as_bytes().try_into().ok()?;
        bytes.iter().all(u8::is_ascii_alphanumeric).then_some(Self(bytes))
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("????????????")
    }

    /// Where the service keeps the sealed ticket: 64 hexadecimal digits.
    pub fn lookup_id(&self) -> String {
        blake3::derive_key(SHORT_ID_CONTEXT, &self.0).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The ticket sealed under this token: version, nonce, ciphertext, tag. The cipher is
    /// BLAKE3's keyed output stream, the tag BLAKE3 keyed over nonce and ciphertext
    /// (encrypt then authenticate), each with its own key derived from the token.
    pub fn seal(&self, ticket: &Ticket) -> Result<Vec<u8>, SealError> {
        let mut nonce = [0u8; SEALED_NONCE];
        getrandom::fill(&mut nonce).map_err(|_| SealError::Damaged)?;
        self.seal_with(ticket, nonce)
    }

    fn seal_with(&self, ticket: &Ticket, nonce: [u8; SEALED_NONCE]) -> Result<Vec<u8>, SealError> {
        let mut body = ticket.to_bytes()?;
        self.stream(&nonce, &mut body);
        let mut out = Vec::with_capacity(1 + SEALED_NONCE + body.len() + SEALED_TAG);
        out.push(SEALED_VERSION);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&body);
        let tag = self.tag(&out[1..]);
        out.extend_from_slice(tag.as_bytes());
        Ok(out)
    }

    /// Opens what `seal` made, refusing anything altered.
    pub fn open(&self, sealed: &[u8]) -> Result<Ticket, SealError> {
        if sealed.len() > MAX_SEALED_BYTES || sealed.len() < 1 + SEALED_NONCE + SEALED_TAG {
            return Err(SealError::Damaged);
        }
        let (&version, rest) = sealed.split_first().ok_or(SealError::Damaged)?;
        if version != SEALED_VERSION {
            return Err(SealError::Damaged);
        }
        let (signed, tag) = rest.split_at(rest.len() - SEALED_TAG);
        let tag: [u8; SEALED_TAG] = tag.try_into().map_err(|_| SealError::Damaged)?;
        // blake3::Hash compares in constant time.
        if self.tag(signed) != blake3::Hash::from(tag) {
            return Err(SealError::Damaged);
        }
        let (nonce, body) = signed.split_at(SEALED_NONCE);
        let nonce: [u8; SEALED_NONCE] = nonce.try_into().map_err(|_| SealError::Damaged)?;
        let mut body = body.to_vec();
        self.stream(&nonce, &mut body);
        Ok(Ticket::from_bytes(&body)?)
    }

    fn stream(&self, nonce: &[u8; SEALED_NONCE], data: &mut [u8]) {
        let key = blake3::derive_key(SHORT_CIPHER_CONTEXT, &self.0);
        let mut pad = vec![0u8; data.len()];
        blake3::Hasher::new_keyed(&key).update(nonce).finalize_xof().fill(&mut pad);
        for (byte, mask) in data.iter_mut().zip(pad) {
            *byte ^= mask;
        }
    }

    fn tag(&self, signed: &[u8]) -> blake3::Hash {
        let key = blake3::derive_key(SHORT_MAC_CONTEXT, &self.0);
        blake3::keyed_hash(&key, signed)
    }
}

impl fmt::Debug for ShortToken {
    /// A token opens a Pod, so it stays out of logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ShortToken(..)")
    }
}

// ---------------------------------------------------------------------------------------------
// Links
// ---------------------------------------------------------------------------------------------

/// What every Orca link starts with.
pub const LINK_PREFIX: &str = "orca://join/";
/// Longest input the join field or the link handler looks at.
pub const MAX_LINK_CHARS: usize = 300;

/// An invitation in either strength.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invitation {
    /// A code. The host confirms the guest by hand.
    Code(Code),
    /// A ticket with a strong secret.
    Ticket(Ticket),
    /// The token of a short link. The ticket it stands for is kept, sealed, by Orca's report
    /// service, and has to be fetched before the Pod can be reached.
    Short(ShortToken),
}

/// Input that is not an invitation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum InviteError {
    /// Longer than any invitation.
    #[error("too long for an invitation")]
    TooLong,
    /// Nothing was entered.
    #[error("nothing to join")]
    Empty,
    /// A link that does not follow `orca://join/<invitation>`.
    #[error("not an Orca invitation link")]
    Link,
    /// Six characters that are not a code.
    #[error(transparent)]
    Code(#[from] CodeError),
    /// Longer text that is not a ticket.
    #[error(transparent)]
    Ticket(#[from] TicketError),
}

impl Invitation {
    /// Reads what a person pasted or typed, or what the operating system handed over when a
    /// link was opened: a code, `orca://join/<code, token or ticket>`, a bare token or ticket,
    /// `https://<any host>/join#<ticket or token>`, or `https://<any host>/j#<token>`.
    ///
    /// The input is untrusted. Nothing is looked up and nothing is contacted here.
    pub fn parse(input: &str) -> Result<Self, InviteError> {
        let input = input.trim_matches(|c: char| c.is_ascii_whitespace());
        if input.is_empty() {
            return Err(InviteError::Empty);
        }
        if input.len() > MAX_LINK_CHARS {
            return Err(InviteError::TooLong);
        }
        if let Some(rest) = strip_prefix_ignoring_case(input, "orca:") {
            let rest = strip_prefix_ignoring_case(rest, "//join/").ok_or(InviteError::Link)?;
            let segment = rest.strip_suffix('/').unwrap_or(rest);
            return Self::from_segment(segment);
        }
        if let Some(rest) = strip_prefix_ignoring_case(input, "https://") {
            let (location, fragment) = rest.split_once('#').ok_or(InviteError::Link)?;
            let location = location.strip_suffix('/').unwrap_or(location);
            let (host, path) = location.split_once('/').ok_or(InviteError::Link)?;
            let host_ok = !host.is_empty()
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'));
            if !host_ok || !(path == "join" || path == "j") {
                return Err(InviteError::Link);
            }
            if let Some(token) = ShortToken::parse(fragment) {
                return Ok(Self::Short(token));
            }
            if path != "join" {
                return Err(InviteError::Link);
            }
            return Ok(Self::Ticket(Ticket::decode(fragment)?));
        }
        // Bare input. Short input is a code as typed, with spaces or hyphens. Anything longer
        // has to be a ticket.
        let symbols = input.chars().filter(|c| !matches!(c, ' ' | '-')).count();
        if symbols <= CODE_LEN + 2 {
            Ok(Self::Code(Code::parse(input)?))
        } else if let Some(token) = ShortToken::parse(input) {
            Ok(Self::Short(token))
        } else {
            Ok(Self::Ticket(Ticket::decode(input)?))
        }
    }

    /// The one path segment of a link: six characters are a code, anything else a ticket.
    fn from_segment(segment: &str) -> Result<Self, InviteError> {
        let plain = segment.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
        if segment.is_empty() || !plain {
            return Err(InviteError::Link);
        }
        if segment.len() == CODE_LEN {
            Ok(Self::Code(Code::parse(segment)?))
        } else if let Some(token) = ShortToken::parse(segment) {
            Ok(Self::Short(token))
        } else {
            Ok(Self::Ticket(Ticket::decode(segment)?))
        }
    }

    /// The `orca://join/...` link for this invitation.
    pub fn link(&self) -> Result<String, TicketError> {
        Ok(match self {
            Self::Code(code) => format!("{LINK_PREFIX}{code}"),
            Self::Ticket(ticket) => format!("{LINK_PREFIX}{}", ticket.encode()?),
            Self::Short(token) => format!("{LINK_PREFIX}{}", token.as_str()),
        })
    }
}

fn strip_prefix_ignoring_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

// ---------------------------------------------------------------------------------------------
// Keys and proofs
// ---------------------------------------------------------------------------------------------

/// ALPN-independent label under which both sides export bytes from the TLS session for the
/// doorbell proof.
pub const EXPORT_DOORBELL_PROOF: &[u8] = b"orca/1 doorbell proof";
/// Label for the admission proof at the Pod endpoint.
pub const EXPORT_ADMISSION_PROOF: &[u8] = b"orca/1 admission proof";
/// Label for the match number.
pub const EXPORT_MATCH: &[u8] = b"orca/1 match";
/// BLAKE3 key derivation context for the admission key.
pub const ADMISSION_KEY_CONTEXT: &str = "orca/1 admission key";
/// What the Argon2id salt starts with. The day number follows in decimal.
pub const SALT_PREFIX: &str = "orca/1/doorbell/";
/// Argon2id memory in KiB: 64 MiB.
pub const KDF_MEMORY_KIB: u32 = 64 * 1024;
/// Argon2id passes.
pub const KDF_PASSES: u32 = 3;
/// Argon2id lanes.
pub const KDF_LANES: u32 = 1;
/// Bytes a peer sends to the doorbell: the proof and nothing else.
pub const DOORBELL_PROOF_LEN: usize = 32;

/// What a code stretches into.
#[derive(Clone, PartialEq, Eq)]
pub struct Stretched {
    /// Secret key of the doorbell endpoint. Whoever knows the code can stand at this address.
    pub doorbell_secret: [u8; 32],
    /// Key for the proof a guest gives the doorbell.
    pub code_key: [u8; 32],
}

impl fmt::Debug for Stretched {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stretched(..)")
    }
}

/// Stretching failed: the parameters are wrong or the memory could not be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("could not stretch the code: {0}")]
pub struct StretchError(argon2::Error);

/// Days since 1970-01-01 UTC.
pub const fn utc_day(unix_seconds: u64) -> u64 {
    unix_seconds / 86_400
}

/// The days a guest tries, most likely first: today, then the nearer neighbor, then the other.
/// Three days cover a clock that is wrong by up to a day in either direction.
pub const fn candidate_days(unix_seconds: u64) -> [u64; 3] {
    let today = utc_day(unix_seconds);
    let yesterday = today.saturating_sub(1);
    let tomorrow = today + 1;
    if unix_seconds % 86_400 < 43_200 {
        [today, yesterday, tomorrow]
    } else {
        [today, tomorrow, yesterday]
    }
}

/// Stretches a code with the parameters of protocol version 1. Takes about 75 ms and 64 MiB.
pub fn stretch(code: &Code, utc_day: u64) -> Result<Stretched, StretchError> {
    stretch_with(code, utc_day, KDF_MEMORY_KIB, KDF_PASSES)
}

/// Stretches a code with other cost parameters. For tests and measurements only: the two sides
/// of a real invitation must use `stretch`.
pub fn stretch_with(
    code: &Code,
    utc_day: u64,
    memory_kib: u32,
    passes: u32,
) -> Result<Stretched, StretchError> {
    let params = Params::new(memory_kib, passes, KDF_LANES, Some(64)).map_err(StretchError)?;
    let kdf = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let salt = format!("{SALT_PREFIX}{utc_day}");
    let mut out = [0u8; 64];
    kdf.hash_password_into(code.as_str().as_bytes(), salt.as_bytes(), &mut out)
        .map_err(StretchError)?;
    let (doorbell_secret, code_key) = out.split_at(32);
    let mut stretched = Stretched { doorbell_secret: [0; 32], code_key: [0; 32] };
    stretched.doorbell_secret.copy_from_slice(doorbell_secret);
    stretched.code_key.copy_from_slice(code_key);
    Ok(stretched)
}

/// The proof a guest gives the doorbell. `exported` is 32 bytes from the TLS exporter of the
/// doorbell connection under `EXPORT_DOORBELL_PROOF` with an empty context.
pub fn code_proof(code_key: &[u8; 32], exported: &[u8; 32]) -> Proof {
    Proof(*blake3::keyed_hash(code_key, exported).as_bytes())
}

/// The proof a guest gives the Pod endpoint. `exported` is 32 bytes from the TLS exporter of
/// the Pod connection under `EXPORT_ADMISSION_PROOF` with an empty context.
pub fn admission_proof(secret: &[u8; SECRET_LEN], exported: &[u8; 32]) -> Proof {
    Proof(*blake3::keyed_hash(&admission_key(secret), exported).as_bytes())
}

/// The key an admission proof is made with. A host can keep this in place of the secret.
pub fn admission_key(secret: &[u8; SECRET_LEN]) -> [u8; 32] {
    blake3::derive_key(ADMISSION_KEY_CONTEXT, secret)
}

/// The four-digit number both screens show while a guest waits for the host's yes. `exported`
/// is 32 bytes from the TLS exporter of the Pod connection under `EXPORT_MATCH`. The number is
/// the same on both sides only when both are looking at the same connection.
pub fn match_number(exported: &[u8; 32]) -> u16 {
    let hash = blake3::hash(exported);
    let bytes = hash.as_bytes();
    let value = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    u16::try_from(value % 10_000).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting_source(start: u8) -> impl FnMut(&mut [u8]) {
        let mut next = start;
        move |buffer: &mut [u8]| {
            for byte in buffer {
                *byte = next;
                next = next.wrapping_add(1);
            }
        }
    }

    #[test]
    fn the_alphabet_has_31_distinct_unambiguous_symbols() {
        let mut seen = std::collections::HashSet::new();
        for symbol in CODE_ALPHABET {
            assert!(symbol.is_ascii_digit() || symbol.is_ascii_uppercase());
            assert!(!b"01ILO".contains(symbol));
            assert!(seen.insert(*symbol));
        }
        assert_eq!(seen.len(), 31);
    }

    #[test]
    fn codes_take_symbols_from_bytes_below_248() {
        // Bytes 0, 1, 2, ... map to symbols 0, 1, 2, ...
        let code = Code::from_random_bytes(counting_source(0)).expect("code");
        assert_eq!(code.as_str(), "234567");
        // Bytes 31.. wrap around the alphabet.
        let code = Code::from_random_bytes(counting_source(31)).expect("code");
        assert_eq!(code.as_str(), "234567");
        // 246 and 247 are used (symbols 29 and 30), 248 to 255 are skipped, then 0, 1, 2, 3.
        let code = Code::from_random_bytes(counting_source(246)).expect("code");
        assert_eq!(code.as_str(), "YZ2345");
    }

    #[test]
    fn a_broken_source_gives_no_code() {
        assert_eq!(Code::from_random_bytes(|buffer| buffer.fill(255)), Err(RandomError));
        assert_eq!(Code::from_random_bytes(|buffer| buffer.fill(248)), Err(RandomError));
        assert!(Code::from_random_bytes(|buffer| buffer.fill(247)).is_ok());
    }

    #[test]
    fn every_symbol_comes_from_exactly_eight_byte_values() {
        let mut counts = [0u32; 31];
        let mut unused = 0;
        for byte in 0..=255u8 {
            match symbol_for(byte) {
                Some(symbol) => {
                    let index =
                        CODE_ALPHABET.iter().position(|s| *s == symbol).expect("in alphabet");
                    counts[index] += 1;
                }
                None => unused += 1,
            }
        }
        assert_eq!(counts, [8; 31]);
        assert_eq!(unused, 8);
    }

    #[test]
    fn random_codes_are_codes() {
        for _ in 0..200 {
            let code = Code::random().expect("random");
            assert_eq!(Code::parse(code.as_str()), Ok(code));
        }
    }

    #[test]
    fn typed_codes() {
        let code = Code::parse("K7VX4P").expect("code");
        assert_eq!(code.to_string(), "K7VX4P");
        assert_eq!(code.grouped(), "K7V X4P");
        assert_eq!(format!("{code:?}"), "Code(..)");
        for same in ["k7vx4p", "K7V X4P", " k7v-x4p ", "K-7-V-X-4-P"] {
            assert_eq!(Code::parse(same), Ok(code), "{same}");
        }
        for bad in ["K7VX4", "K7VX4PP", "", "   "] {
            assert_eq!(Code::parse(bad), Err(CodeError::Length), "{bad}");
        }
        let symbol =
            ["K7VX40", "K7VX41", "K7VX4I", "K7VX4L", "K7VX4O", "K7VX4!", "K7VX4\u{e9}", "K7V\tX4P"];
        for bad in symbol {
            assert_eq!(Code::parse(bad), Err(CodeError::Symbol), "{bad}");
        }
    }

    fn ticket(relay: Option<&str>) -> Ticket {
        let mut host = [0u8; 32];
        for (i, byte) in host.iter_mut().enumerate() {
            *byte = u8::try_from(i).expect("small");
        }
        Ticket { host, secret: [0xA5; SECRET_LEN], relay: relay.map(str::to_owned) }
    }

    #[test]
    fn ticket_layout() {
        let bytes = ticket(Some("https://relay.example./")).to_bytes().expect("bytes");
        assert_eq!(bytes.len(), 1 + 32 + 16 + 1 + 23);
        assert_eq!(bytes[0], 1);
        assert_eq!(bytes[1], 0);
        assert_eq!(bytes[32], 31);
        assert_eq!(&bytes[33..49], &[0xA5; 16]);
        assert_eq!(bytes[49], 23);
        assert_eq!(&bytes[50..], b"https://relay.example./");
    }

    #[test]
    fn tickets_round_trip() {
        for relay in [
            None,
            Some("https://relay.example./"),
            Some("https://relay.example"),
            Some("https://use1-1.relay.n0.iroh.link./"),
            Some("https://relay.example:8443/"),
        ] {
            let original = ticket(relay);
            let text = original.encode().expect("encode");
            assert!(text.len() <= MAX_TICKET_TEXT);
            assert!(text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
            assert_eq!(Ticket::decode(&text), Ok(original), "{relay:?}");
        }
    }

    #[test]
    fn the_longest_ticket_fits_the_text_limit() {
        let relay = format!("https://{}", "a".repeat(MAX_RELAY_URL - 8));
        let text = ticket(Some(&relay)).encode().expect("encode");
        assert_eq!(text.len(), 227);
        assert!(text.len() <= MAX_TICKET_TEXT);
        let too_long = format!("https://{}", "a".repeat(MAX_RELAY_URL - 7));
        assert_eq!(ticket(Some(&too_long)).encode(), Err(TicketError::Relay));
    }

    #[test]
    fn a_typical_link_is_short() {
        let invitation = Invitation::Ticket(ticket(Some("https://use1-1.relay.n0.iroh.link./")));
        let link = invitation.link().expect("link");
        assert_eq!(link.len(), 12 + 114);
        assert_eq!(Invitation::parse(&link), Ok(invitation));
    }

    #[test]
    fn tickets_refuse_bad_relays() {
        for relay in [
            "http://relay.example/",
            "https://",
            "https:///",
            "https://relay.example/path",
            "https://relay.example/?q=1",
            "https://relay.example/#x",
            "https://user@example.com/",
            "https://relay.example:0/",
            "https://relay.example:99999/",
            "https://relay.example:/",
            "https://relay example/",
            "https://-relay.example/",
            "https://[::1]/",
            "wss://relay.example/",
            "HTTPS://relay.example/",
        ] {
            assert_eq!(ticket(Some(relay)).to_bytes(), Err(TicketError::Relay), "{relay}");
        }
    }

    #[test]
    fn tickets_refuse_damaged_bytes() {
        let good = ticket(Some("https://relay.example./")).to_bytes().expect("bytes");
        assert!(Ticket::from_bytes(&good).is_ok());
        assert_eq!(Ticket::from_bytes(&[]), Err(TicketError::Length));
        for cut in 1..good.len() {
            assert_eq!(Ticket::from_bytes(&good[..cut]), Err(TicketError::Length), "cut at {cut}");
        }
        let mut longer = good.clone();
        longer.push(b'x');
        assert_eq!(Ticket::from_bytes(&longer), Err(TicketError::Length));
        for (first, error) in [
            (0, TicketError::Encoding),
            (2, TicketError::Version),
            (15, TicketError::Version),
            (16, TicketError::Encoding),
            (b'K', TicketError::Encoding),
        ] {
            let mut other = good.clone();
            other[0] = first;
            assert_eq!(Ticket::from_bytes(&other), Err(error), "first byte {first}");
        }
        let mut plain = good.clone();
        plain[50 + 4] = b':';
        assert_eq!(Ticket::from_bytes(&plain), Err(TicketError::Relay));
        let mut not_text = good;
        not_text[50 + 10] = 0xff;
        assert_eq!(Ticket::from_bytes(&not_text), Err(TicketError::Relay));
    }

    #[test]
    fn tickets_refuse_bad_text() {
        let text = ticket(None).encode().expect("encode");
        assert_eq!(Ticket::decode(&format!("{text}=")), Err(TicketError::Encoding));
        assert_eq!(Ticket::decode(&format!("{text}!")), Err(TicketError::Encoding));
        for foreign in ['+', '/', ' ', '.'] {
            let swapped = format!("{}{foreign}", &text[..text.len() - 1]);
            assert_eq!(Ticket::decode(&swapped), Err(TicketError::Encoding), "{swapped}");
        }
        assert_eq!(Ticket::decode(&"A".repeat(MAX_TICKET_TEXT + 1)), Err(TicketError::TooLong));
        assert_eq!(Ticket::decode(""), Err(TicketError::Length));
        assert_eq!(format!("{:?}", ticket(None)), "Ticket { relay: None, .. }");
    }

    #[test]
    fn the_join_field_takes_every_form() {
        let code = Invitation::Code(Code::parse("K7VX4P").expect("code"));
        for input in [
            "K7VX4P",
            "k7v x4p",
            "  K7V-X4P\n",
            "orca://join/K7VX4P",
            "orca://join/k7vx4p",
            "ORCA://JOIN/K7VX4P",
            "orca://join/K7VX4P/",
        ] {
            assert_eq!(Invitation::parse(input).as_ref(), Ok(&code), "{input}");
        }
        assert_eq!(code.link().as_deref(), Ok("orca://join/K7VX4P"));

        let strong = Invitation::Ticket(ticket(Some("https://relay.example./")));
        let text = ticket(Some("https://relay.example./")).encode().expect("encode");
        for input in [
            text.clone(),
            format!("orca://join/{text}"),
            format!("orca://join/{text}/"),
            format!("https://invite.example/join#{text}"),
            format!("https://invite.example/join/#{text}"),
            format!("HTTPS://Invite.Example:8443/join#{text}"),
        ] {
            assert_eq!(Invitation::parse(&input).as_ref(), Ok(&strong), "{input}");
        }
    }

    #[test]
    fn the_join_field_refuses_everything_else() {
        let text = ticket(None).encode().expect("encode");
        let link_errors = [
            "orca:K7VX4P".to_owned(),
            "orca://K7VX4P".to_owned(),
            "orca://join".to_owned(),
            "orca://join/".to_owned(),
            "orca://join//".to_owned(),
            "orca://open/K7VX4P".to_owned(),
            "orca://join/K7VX4P/extra".to_owned(),
            "orca://join/K7VX4P?x=1".to_owned(),
            "orca://join/K7VX4P#frag".to_owned(),
            "orca://user@join/K7VX4P".to_owned(),
            "orca://join/K7V%58X4P".to_owned(),
            format!("https://invite.example/join?t={text}"),
            format!("https://invite.example/other#{text}"),
            format!("https://invite.example/join/deeper#{text}"),
            format!("https://#{text}"),
            "https://invite.example/join".to_owned(),
            "orca://join/K7VX4\u{e9}".to_owned(),
        ];
        for input in link_errors {
            assert_eq!(Invitation::parse(&input), Err(InviteError::Link), "{input}");
        }
        assert_eq!(Invitation::parse(""), Err(InviteError::Empty));
        assert_eq!(Invitation::parse(" \n\t "), Err(InviteError::Empty));
        assert_eq!(Invitation::parse(&"K".repeat(301)), Err(InviteError::TooLong));
        assert_eq!(Invitation::parse("K7VX4"), Err(InviteError::Code(CodeError::Length)));
        assert_eq!(Invitation::parse("K7VX40"), Err(InviteError::Code(CodeError::Symbol)));
        assert_eq!(Invitation::parse("K7VX4\u{e9}"), Err(InviteError::Code(CodeError::Symbol)));
        assert_eq!(
            Invitation::parse(&"\u{e9}".repeat(70)),
            Err(InviteError::Ticket(TicketError::Encoding))
        );
        assert_eq!(
            Invitation::parse("orca://join/K7VX40"),
            Err(InviteError::Code(CodeError::Symbol))
        );
        assert_eq!(
            Invitation::parse("orca://join/K7VX4PX"),
            Err(InviteError::Ticket(TicketError::Encoding))
        );
        assert_eq!(
            Invitation::parse("http://invite.example/join#x"),
            Err(InviteError::Ticket(TicketError::Encoding))
        );
        assert!(matches!(
            Invitation::parse(&format!("https://invite.example/join#{text}x")),
            Err(InviteError::Ticket(_))
        ));
    }

    #[test]
    fn days() {
        assert_eq!(utc_day(0), 0);
        assert_eq!(utc_day(86_399), 0);
        assert_eq!(utc_day(86_400), 1);
        // 2026-12-11 00:00:00 UTC is 1,796,947,200 seconds after 1970, day 20,798.
        assert_eq!(utc_day(1_796_947_200), 20_798);
        assert_eq!(candidate_days(1_796_947_200 + 3_600), [20_798, 20_797, 20_799]);
        assert_eq!(candidate_days(1_796_947_200 + 80_000), [20_798, 20_799, 20_797]);
        assert_eq!(candidate_days(10), [0, 0, 1]);
    }

    #[test]
    fn stretching_separates_codes_and_days() {
        let a = Code::parse("K7VX4P").expect("code");
        let b = Code::parse("K7VX4Q").expect("code");
        // Small cost: this test is about the inputs, not the parameters.
        let base = stretch_with(&a, 20_798, 64, 1).expect("stretch");
        assert_eq!(stretch_with(&a, 20_798, 64, 1).expect("stretch"), base);
        assert_ne!(stretch_with(&b, 20_798, 64, 1).expect("stretch"), base);
        assert_ne!(stretch_with(&a, 20_799, 64, 1).expect("stretch"), base);
        assert_ne!(stretch_with(&a, 20_798, 128, 1).expect("stretch"), base);
        assert_ne!(stretch_with(&a, 20_798, 64, 2).expect("stretch"), base);
        assert_ne!(base.doorbell_secret, base.code_key);
        assert_eq!(format!("{base:?}"), "Stretched(..)");
        assert!(stretch_with(&a, 20_798, 1, 1).is_err());
    }

    #[test]
    fn proofs_depend_on_key_and_session() {
        let exported = [1u8; 32];
        let other_session = [2u8; 32];
        let key = [3u8; 32];
        assert_eq!(code_proof(&key, &exported), code_proof(&key, &exported));
        assert_ne!(code_proof(&key, &exported), code_proof(&key, &other_session));
        assert_ne!(code_proof(&key, &exported), code_proof(&[4u8; 32], &exported));

        let secret = [5u8; SECRET_LEN];
        assert_eq!(admission_proof(&secret, &exported), admission_proof(&secret, &exported));
        assert_ne!(admission_proof(&secret, &exported), admission_proof(&secret, &other_session));
        assert_ne!(
            admission_proof(&secret, &exported),
            admission_proof(&[6u8; SECRET_LEN], &exported)
        );

        assert!(match_number(&exported) < 10_000);
        assert_eq!(match_number(&exported), match_number(&exported));
    }

    #[test]
    fn secrets_are_random() {
        let a = random_secret().expect("random");
        let b = random_secret().expect("random");
        assert_ne!(a, b);
    }

    fn sample_ticket() -> Ticket {
        Ticket {
            host: [7u8; 32],
            secret: [9u8; SECRET_LEN],
            relay: Some("https://use1-1.relay.n0.iroh.link./".into()),
        }
    }

    #[test]
    fn a_sealed_ticket_opens_with_its_token_and_nothing_else() {
        let token = ShortToken::random().expect("random");
        let sealed = token.seal(&sample_ticket()).expect("seal");
        assert_eq!(token.open(&sealed).expect("open"), sample_ticket());
        assert!(sealed.len() <= MAX_SEALED_BYTES);

        let other = ShortToken::random().expect("random");
        assert_eq!(other.open(&sealed), Err(SealError::Damaged));

        for at in [0, 1, 20, sealed.len() - 1] {
            let mut altered = sealed.clone();
            altered[at] ^= 1;
            assert_eq!(token.open(&altered), Err(SealError::Damaged), "byte {at}");
        }
        assert_eq!(token.open(&sealed[..sealed.len() - 1]), Err(SealError::Damaged));
    }

    #[test]
    fn the_same_ticket_seals_differently_each_time() {
        let token = ShortToken::parse("Ab3dE9xYz012").expect("token");
        let one = token.seal(&sample_ticket()).expect("seal");
        let two = token.seal(&sample_ticket()).expect("seal");
        assert_ne!(one, two);
    }

    #[test]
    fn a_token_gives_one_lookup_id_that_does_not_show_it() {
        let token = ShortToken::parse("Ab3dE9xYz012").expect("token");
        let id = token.lookup_id();
        assert_eq!(id.len(), 64);
        assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(id, token.lookup_id());
        assert!(!id.contains("Ab3dE9"));
        assert_ne!(id, ShortToken::parse("Ab3dE9xYz013").expect("token").lookup_id());
    }

    #[test]
    fn tokens_are_twelve_letters_and_digits() {
        assert!(ShortToken::parse("Ab3dE9xYz012").is_some());
        assert!(ShortToken::parse("Ab3dE9xYz01").is_none());
        assert!(ShortToken::parse("Ab3dE9xYz0123").is_none());
        assert!(ShortToken::parse("Ab3dE9xYz01-").is_none());
        let token = ShortToken::random().expect("random");
        assert!(token.as_str().bytes().all(|b| SHORT_ALPHABET.contains(&b)));
        assert_eq!(format!("{token:?}"), "ShortToken(..)");
    }

    #[test]
    fn short_links_read_in_every_form() {
        let token = ShortToken::parse("Ab3dE9xYz012").expect("token");
        for text in [
            "https://orca.watchthelight.org/j#Ab3dE9xYz012",
            "https://orca.watchthelight.org/join#Ab3dE9xYz012",
            "orca://join/Ab3dE9xYz012",
            "orca://join/Ab3dE9xYz012/",
            "  Ab3dE9xYz012 ",
        ] {
            assert_eq!(Invitation::parse(text), Ok(Invitation::Short(token)), "{text}");
        }
        assert_eq!(Invitation::Short(token).link().expect("link"), "orca://join/Ab3dE9xYz012");
        // A long ticket after /j is not a short link, and /j takes nothing else.
        let long = sample_ticket().encode().expect("encode");
        assert_eq!(
            Invitation::parse(&format!("https://orca.watchthelight.org/j#{long}")),
            Err(InviteError::Link)
        );
        // The long forms still read as they did.
        assert!(matches!(
            Invitation::parse(&format!("https://orca.watchthelight.org/join#{long}")),
            Ok(Invitation::Ticket(_))
        ));
        assert!(matches!(Invitation::parse("K7V X4P"), Ok(Invitation::Code(_))));
    }

    #[test]
    fn a_short_link_is_about_45_characters() {
        let token = ShortToken::random().expect("random");
        let link = format!("https://orca.watchthelight.org/j#{}", token.as_str());
        assert_eq!(link.len(), 45);
    }
}
