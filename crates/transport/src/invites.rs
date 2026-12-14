// <wtl> project: orca | file: crates/transport/src/invites.rs | author: watchthelight </wtl>
//! The invitations a host has open, and the limits on them.
//!
//! This is a plain state machine. It reads no clock (callers pass the time), draws no random
//! numbers and touches no socket, so every rule of `docs/architecture/invitations.md` that
//! concerns secrets can be tested in a few lines.

use orca_protocol::{
    Admit,
    invite::{SECRET_LEN, admission_proof},
};
use tokio::time::Instant;

use crate::{ADMISSION_FAILURES, DOORBELL_FAILURES, LINK_LIFETIME, PASS_LIFETIME};

/// Guests a Pod takes besides its host.
const GUEST_SEATS: usize = orca_protocol::SEATS - 1;

/// A 16-byte invitation secret or one-time pass.
pub(crate) type Secret = [u8; SECRET_LEN];

/// The result of checking the proof in a `hello`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    /// The proof matches the invitation link's secret.
    Link,
    /// The proof matches a one-time pass: the guest came through the doorbell, by a code.
    Code,
    /// The proof matches nothing that is open. The failure was counted.
    Invalid,
}

/// Something that happened to the invitations without anyone asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The code ran out of time.
    CodeExpired,
    /// Three wrong proofs at the doorbell: the code is no longer valid.
    CodeBurned,
    /// Five wrong proofs at the Pod endpoint: every invitation was revoked.
    InvitationsRevoked,
    /// The invitation link ran out of time.
    LinkExpired,
    /// Too many connections arrived in a short time, and some were turned away.
    TooManyConnections,
}

/// What the doorbell does with one attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attempt {
    /// The proof was right: a one-time pass was made and is open.
    Granted,
    /// The proof was wrong. The attempt was counted.
    Wrong,
    /// The proof was wrong and was the last one allowed: the code is gone.
    Burned,
    /// The code this doorbell stands for is not the open one any more.
    Stale,
}

#[derive(Debug)]
struct Open<T> {
    value: T,
    expires: Instant,
}

#[derive(Debug)]
struct CodeSlot {
    id: u64,
    expires: Instant,
    failures: u32,
}

/// Why an invitation could not be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SeatTaken;

#[derive(Debug, Default)]
pub(crate) struct Invites {
    link: Option<Open<Secret>>,
    pass: Option<Open<Secret>>,
    code: Option<CodeSlot>,
    failed_admissions: u32,
    /// The keys of the guests who were let in: two at most (docs/decisions/0013-three-person-pods.md).
    admitted: Vec<[u8; 32]>,
}

impl Invites {
    pub(crate) fn admitted(&self) -> &[[u8; 32]] {
        &self.admitted
    }

    /// Whether every guest seat has a key.
    pub(crate) fn full(&self) -> bool {
        self.admitted.len() >= GUEST_SEATS
    }

    /// The id of the open code, if there is one.
    pub(crate) fn code_id(&self) -> Option<u64> {
        self.code.as_ref().map(|c| c.id)
    }

    pub(crate) const fn any_open(&self) -> bool {
        self.link.is_some() || self.pass.is_some() || self.code.is_some()
    }

    /// One link secret is open at a time: a second call replaces the first. None is opened
    /// while every seat is taken.
    pub(crate) fn open_link(&mut self, secret: Secret, now: Instant) -> Result<(), SeatTaken> {
        if self.full() {
            return Err(SeatTaken);
        }
        self.link = Some(Open { value: secret, expires: now + LINK_LIFETIME });
        Ok(())
    }

    /// A new code replaces the old one, and anything the old one handed out stays valid only
    /// until its own deadline.
    pub(crate) fn open_code(&mut self, id: u64, expires: Instant) -> Result<(), SeatTaken> {
        if self.full() {
            return Err(SeatTaken);
        }
        self.code = Some(CodeSlot { id, expires, failures: 0 });
        Ok(())
    }

    /// The doorbell of code `id` was rung. `correct` says whether the proof matched, `pass` is
    /// the secret to open if it did.
    pub(crate) fn doorbell_attempt(
        &mut self,
        id: u64,
        correct: bool,
        pass: Secret,
        now: Instant,
    ) -> (Attempt, Option<Notice>) {
        let Some(code) = self.code.as_mut().filter(|c| c.id == id && now < c.expires) else {
            return (Attempt::Stale, None);
        };
        if correct {
            // At most one pass is open: a newer one replaces an older one that was not used.
            self.pass = Some(Open { value: pass, expires: now + PASS_LIFETIME });
            return (Attempt::Granted, None);
        }
        code.failures += 1;
        if code.failures >= DOORBELL_FAILURES {
            self.code = None;
            (Attempt::Burned, Some(Notice::CodeBurned))
        } else {
            (Attempt::Wrong, None)
        }
    }

    /// Checks the proof of a `hello` against what is open. `exported` is this connection's
    /// exporter value. A pass that matches is used up. A proof that matches nothing is counted,
    /// and the fifth revokes everything.
    pub(crate) fn check_admission(
        &mut self,
        exported: &[u8; 32],
        admit: &Admit,
        now: Instant,
    ) -> (Admission, Option<Notice>) {
        let proof = match admit {
            Admit::Invitation { proof } => proof,
            // A seat claim is not a proof, so it is not a failed one.
            Admit::Seat => return (Admission::Invalid, None),
            Admit::Unknown => return (Admission::Invalid, self.count_failure()),
        };
        // Both secrets are always tried, so the time taken does not say which one matched.
        let link_match = self
            .link
            .as_ref()
            .filter(|open| now < open.expires)
            .map(|open| admission_proof(&open.value, exported) == *proof);
        let pass_match = self
            .pass
            .as_ref()
            .filter(|open| now < open.expires)
            .map(|open| admission_proof(&open.value, exported) == *proof);
        if link_match == Some(true) {
            return (Admission::Link, None);
        }
        if pass_match == Some(true) {
            self.pass = None;
            return (Admission::Code, None);
        }
        (Admission::Invalid, self.count_failure())
    }

    fn count_failure(&mut self) -> Option<Notice> {
        if !self.any_open() {
            // Nothing is open, so nothing can be revoked and there is nothing to warn about.
            return None;
        }
        self.failed_admissions += 1;
        if self.failed_admissions >= ADMISSION_FAILURES {
            self.cancel();
            Some(Notice::InvitationsRevoked)
        } else {
            None
        }
    }

    /// Forgets every secret and the code. The Pod stays as it is.
    pub(crate) fn cancel(&mut self) {
        self.link = None;
        self.pass = None;
        self.code = None;
        self.failed_admissions = 0;
    }

    /// A guest was let in: the invitation that brought it is used up, so every one is forgotten,
    /// and the key may connect from now on. The host opens a new one for a seat still free.
    pub(crate) fn admit(&mut self, key: [u8; 32]) {
        self.cancel();
        if !self.admitted.contains(&key) {
            self.admitted.push(key);
        }
    }

    /// The seat of the guest with this key is free again.
    pub(crate) fn release(&mut self, key: [u8; 32]) {
        self.admitted.retain(|admitted| *admitted != key);
    }

    /// Drops what ran out of time and says what the host should hear about.
    pub(crate) fn expire(&mut self, now: Instant) -> Vec<Notice> {
        let mut notices = Vec::new();
        if self.code.as_ref().is_some_and(|c| now >= c.expires) {
            self.code = None;
            notices.push(Notice::CodeExpired);
        }
        if self.link.as_ref().is_some_and(|l| now >= l.expires) {
            self.link = None;
            notices.push(Notice::LinkExpired);
        }
        if self.pass.as_ref().is_some_and(|p| now >= p.expires) {
            self.pass = None;
        }
        notices
    }

    /// The next time `expire` has something to do.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        [
            self.code.as_ref().map(|c| c.expires),
            self.link.as_ref().map(|l| l.expires),
            self.pass.as_ref().map(|p| p.expires),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use orca_protocol::Proof;

    use super::*;

    const EXPORTED: [u8; 32] = [7; 32];
    const OTHER_EXPORTED: [u8; 32] = [8; 32];

    fn proof_for(secret: &Secret, exported: &[u8; 32]) -> Admit {
        Admit::Invitation { proof: admission_proof(secret, exported) }
    }

    fn wrong() -> Admit {
        Admit::Invitation { proof: Proof([9; 32]) }
    }

    fn now() -> Instant {
        Instant::now()
    }

    #[test]
    fn the_link_secret_admits_and_stays_open_until_admitted() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        for _ in 0..2 {
            let (result, notice) =
                invites.check_admission(&EXPORTED, &proof_for(&[1; 16], &EXPORTED), t);
            assert_eq!((result, notice), (Admission::Link, None));
        }
    }

    #[test]
    fn a_proof_from_another_connection_is_useless() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        let recorded = proof_for(&[1; 16], &EXPORTED);
        let (result, _) = invites.check_admission(&OTHER_EXPORTED, &recorded, t);
        assert_eq!(result, Admission::Invalid);
    }

    #[test]
    fn a_second_link_replaces_the_first() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        invites.open_link([2; 16], t).expect("open");
        let (old, _) = invites.check_admission(&EXPORTED, &proof_for(&[1; 16], &EXPORTED), t);
        let (new, _) = invites.check_admission(&EXPORTED, &proof_for(&[2; 16], &EXPORTED), t);
        assert_eq!((old, new), (Admission::Invalid, Admission::Link));
    }

    #[test]
    fn a_pass_is_single_use_and_lasts_sixty_seconds() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        assert_eq!(invites.doorbell_attempt(1, true, [5; 16], t).0, Attempt::Granted);
        let good = proof_for(&[5; 16], &EXPORTED);
        assert_eq!(invites.check_admission(&EXPORTED, &good, t).0, Admission::Code);
        assert_eq!(invites.check_admission(&EXPORTED, &good, t).0, Admission::Invalid);

        assert_eq!(invites.doorbell_attempt(1, true, [6; 16], t).0, Attempt::Granted);
        let late = t + Duration::from_secs(60);
        assert_eq!(
            invites.check_admission(&EXPORTED, &proof_for(&[6; 16], &EXPORTED), late).0,
            Admission::Invalid,
            "sixty seconds is over"
        );
        assert_eq!(invites.doorbell_attempt(1, true, [7; 16], t).0, Attempt::Granted);
        let almost = t + Duration::from_secs(59);
        assert_eq!(
            invites.check_admission(&EXPORTED, &proof_for(&[7; 16], &EXPORTED), almost).0,
            Admission::Code
        );
    }

    #[test]
    fn a_newer_pass_replaces_an_unused_one() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        invites.doorbell_attempt(1, true, [5; 16], t);
        invites.doorbell_attempt(1, true, [6; 16], t);
        assert_eq!(
            invites.check_admission(&EXPORTED, &proof_for(&[5; 16], &EXPORTED), t).0,
            Admission::Invalid
        );
        assert_eq!(
            invites.check_admission(&EXPORTED, &proof_for(&[6; 16], &EXPORTED), t).0,
            Admission::Code
        );
    }

    #[test]
    fn three_wrong_proofs_burn_the_code() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        assert_eq!(invites.doorbell_attempt(1, false, [0; 16], t), (Attempt::Wrong, None));
        assert_eq!(invites.doorbell_attempt(1, false, [0; 16], t), (Attempt::Wrong, None));
        assert_eq!(
            invites.doorbell_attempt(1, false, [0; 16], t),
            (Attempt::Burned, Some(Notice::CodeBurned))
        );
        assert_eq!(invites.code_id(), None);
        assert_eq!(
            invites.doorbell_attempt(1, true, [5; 16], t).0,
            Attempt::Stale,
            "a burned code gives nothing, even for the right proof"
        );
    }

    #[test]
    fn a_right_proof_does_not_reset_the_count() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        invites.doorbell_attempt(1, false, [0; 16], t);
        invites.doorbell_attempt(1, false, [0; 16], t);
        assert_eq!(invites.doorbell_attempt(1, true, [5; 16], t).0, Attempt::Granted);
        assert_eq!(invites.doorbell_attempt(1, false, [0; 16], t).0, Attempt::Burned);
    }

    #[test]
    fn a_new_code_makes_the_old_one_stale() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        invites.open_code(2, t + Duration::from_secs(600)).expect("code");
        assert_eq!(invites.doorbell_attempt(1, true, [5; 16], t).0, Attempt::Stale);
        assert_eq!(invites.doorbell_attempt(2, true, [5; 16], t).0, Attempt::Granted);
    }

    #[test]
    fn a_code_expires_and_says_so() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(120)).expect("code");
        assert_eq!(invites.next_deadline(), Some(t + Duration::from_secs(120)));
        assert!(invites.expire(t + Duration::from_secs(119)).is_empty());
        assert_eq!(invites.expire(t + Duration::from_secs(120)), vec![Notice::CodeExpired]);
        assert_eq!(invites.code_id(), None);
        assert_eq!(invites.doorbell_attempt(1, true, [5; 16], t).0, Attempt::Stale);
    }

    #[test]
    fn a_code_that_ran_out_gives_no_pass_even_before_expire_ran() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_code(1, t + Duration::from_secs(120)).expect("code");
        let late = t + Duration::from_secs(121);
        assert_eq!(invites.doorbell_attempt(1, true, [5; 16], late).0, Attempt::Stale);
    }

    #[test]
    fn a_link_lasts_a_day_at_most() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        let good = proof_for(&[1; 16], &EXPORTED);
        let almost = t + LINK_LIFETIME - Duration::from_secs(1);
        assert_eq!(invites.check_admission(&EXPORTED, &good, almost).0, Admission::Link);
        let over = t + LINK_LIFETIME;
        assert_eq!(invites.check_admission(&EXPORTED, &good, over).0, Admission::Invalid);
        assert_eq!(invites.expire(over), vec![Notice::LinkExpired]);
    }

    #[test]
    fn five_failed_admissions_revoke_everything() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        invites.doorbell_attempt(1, true, [5; 16], t);
        for attempt in 1..=4 {
            let (result, notice) = invites.check_admission(&EXPORTED, &wrong(), t);
            assert_eq!((result, notice), (Admission::Invalid, None), "attempt {attempt}");
        }
        let (result, notice) = invites.check_admission(&EXPORTED, &wrong(), t);
        assert_eq!((result, notice), (Admission::Invalid, Some(Notice::InvitationsRevoked)));
        assert!(!invites.any_open());
        assert_eq!(
            invites.check_admission(&EXPORTED, &proof_for(&[1; 16], &EXPORTED), t).0,
            Admission::Invalid,
            "the link is gone"
        );
        assert_eq!(invites.doorbell_attempt(1, true, [6; 16], t).0, Attempt::Stale);
    }

    #[test]
    fn a_good_admission_between_failures_does_not_reset_them() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        for _ in 0..4 {
            invites.check_admission(&EXPORTED, &wrong(), t);
        }
        assert_eq!(
            invites.check_admission(&EXPORTED, &proof_for(&[1; 16], &EXPORTED), t).0,
            Admission::Link
        );
        let (_, notice) = invites.check_admission(&EXPORTED, &wrong(), t);
        assert_eq!(notice, Some(Notice::InvitationsRevoked));
    }

    #[test]
    fn an_unknown_way_of_asking_is_a_failure_and_a_seat_claim_is_not() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        for _ in 0..10 {
            assert_eq!(invites.check_admission(&EXPORTED, &Admit::Seat, t).0, Admission::Invalid);
        }
        assert!(invites.any_open(), "seat claims are not counted");
        for _ in 0..4 {
            invites.check_admission(&EXPORTED, &Admit::Unknown, t);
        }
        let (_, notice) = invites.check_admission(&EXPORTED, &Admit::Unknown, t);
        assert_eq!(notice, Some(Notice::InvitationsRevoked));
    }

    #[test]
    fn with_nothing_open_a_wrong_proof_is_invalid_and_silent() {
        let t = now();
        let mut invites = Invites::default();
        for _ in 0..20 {
            assert_eq!(invites.check_admission(&EXPORTED, &wrong(), t), (Admission::Invalid, None));
        }
    }

    #[test]
    fn admitting_uses_up_the_invitation_and_seven_guests_block_new_ones_until_release() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        invites.open_code(1, t + Duration::from_secs(600)).expect("code");
        invites.admit([3; 32]);
        // The invitation that let the first guest in is gone; one for the next seat opens.
        assert!(!invites.any_open());
        assert_eq!(invites.admitted(), &[[3; 32]]);
        // Six more guests, each with a link of its own (docs/decisions/0019-eight-person-pods.md).
        for guest in 4..10u8 {
            invites.open_link([guest; 16], t).expect("a link for the next seat");
            invites.admit([guest; 32]);
            assert!(!invites.any_open());
        }
        assert_eq!(invites.admitted().len(), GUEST_SEATS);
        // Every seat taken: nothing new opens.
        assert_eq!(invites.open_link([20; 16], t), Err(SeatTaken));
        assert_eq!(invites.open_code(2, t + Duration::from_secs(60)), Err(SeatTaken));
        // A guest coming back again changes nothing.
        invites.admit([3; 32]);
        assert_eq!(invites.admitted().len(), GUEST_SEATS);
        invites.release([3; 32]);
        assert_eq!(invites.admitted().len(), GUEST_SEATS - 1);
        assert!(!invites.admitted().contains(&[3; 32]));
        assert!(invites.open_link([21; 16], t).is_ok());
    }

    #[test]
    fn cancel_forgets_every_secret_and_the_failure_count() {
        let t = now();
        let mut invites = Invites::default();
        invites.open_link([1; 16], t).expect("open");
        for _ in 0..4 {
            invites.check_admission(&EXPORTED, &wrong(), t);
        }
        invites.cancel();
        assert!(!invites.any_open());
        invites.open_link([2; 16], t).expect("open");
        for _ in 0..4 {
            assert_eq!(invites.check_admission(&EXPORTED, &wrong(), t).1, None);
        }
    }
}
