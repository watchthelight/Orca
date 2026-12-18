// <wtl> project: orca | file: apps/native/src/more_pages_tests.rs | author: watchthelight </wtl>
//! The rules of more_pages.rs, driven without a window.

use orca_app::diag::UsageState;
use orca_diag::usage::Counts;
use orca_interface::screens::settings::Pane;
use orca_interface::screens::settings_panes::{Inner, Preview, page_keys};

use super::Reply;
use crate::more::tests::shell;

#[tokio::test]
async fn what_the_next_report_holds_is_off_nothing_or_counted() {
    let mut shell = shell();
    shell.more_usage(&UsageState { enabled: false, preview: Counts::default() });
    assert_eq!(shell.more.preview, Preview::Off);
    shell.more_usage(&UsageState { enabled: true, preview: Counts::default() });
    assert_eq!(shell.more.preview, Preview::Nothing);
    let counted = Counts { searches: 3, ..Counts::default() };
    shell.more_usage(&UsageState { enabled: true, preview: counted });
    assert_eq!(shell.more.preview, Preview::Counted);
    assert!(shell.more.preview_text.contains("\"searches\": 3"));
}

#[tokio::test]
async fn the_licenses_open_when_they_are_read_and_say_why_when_they_are_not() {
    let mut shell = shell();
    shell.more_reply(Reply::Licenses(Ok("text".into())));
    assert_eq!(shell.more.beyond.inner, Some(Inner::Licenses));
    assert_eq!(shell.more.beyond.licenses.text(), "text");
    shell.more.beyond.inner = None;
    shell.more_reply(Reply::Licenses(Err("missing".into())));
    assert_eq!(shell.more.beyond.inner, None);
    assert!(
        shell
            .more
            .license_notice
            .as_deref()
            .is_some_and(|text| text.contains("without its license file"))
    );
    shell.more_reply(Reply::Licenses(Err("denied".into())));
    assert_eq!(
        shell.more.license_notice.as_deref(),
        Some("Couldn't read the license file (denied).")
    );
}

#[tokio::test]
async fn the_policies_open_in_place_and_a_tab_closes_them() {
    let mut shell = shell();
    shell.settings_pane = Pane::Privacy;
    shell.more.beyond.inner = Some(Inner::Privacy);
    assert!(shell.more_keys(page_keys::BACK));
    assert_eq!(shell.more.beyond.inner, None);
    shell.more.beyond.inner = Some(Inner::Terms);
    shell.more_tab(Pane::Privacy);
    assert_eq!(shell.more.beyond.inner, None, "the tab of the same category closes the text");
}

#[tokio::test]
async fn the_friend_settings_stay_for_their_own_tab_and_go_with_another() {
    let mut shell = shell();
    shell.more.beyond.inner = Some(Inner::FriendSettings);
    shell.more_tab(Pane::Friends);
    assert_eq!(shell.more.beyond.inner, Some(Inner::FriendSettings));
    shell.more_tab(Pane::Sky);
    assert_eq!(shell.more.beyond.inner, None);
}

#[tokio::test]
async fn a_failed_change_says_why_and_lets_the_switches_go() {
    let mut shell = shell();
    shell.more.friends_busy = true;
    shell.more.beyond.friend_settings.busy = true;
    shell.more_reply(Reply::FriendsSet(Err("network".into())));
    assert!(!shell.more.friends_busy);
    assert!(!shell.more.beyond.friend_settings.busy);
    assert!(
        shell
            .more
            .beyond
            .friend_settings
            .notice
            .as_deref()
            .is_some_and(|text| text.starts_with("Couldn't reach the report service"))
    );
}

#[tokio::test]
async fn the_forget_question_is_asked_and_answered_once() {
    let mut shell = shell();
    shell.more.forget_asked = true;
    assert!(shell.overlay().is_some());
    shell.forget_answered(false);
    assert!(!shell.more.forget_asked);
    assert!(!shell.more.friends_busy, "a no does nothing");
    // A yes goes to the friends service and the credential store: it is not run in a test.
}

#[tokio::test]
async fn the_logs_dialog_cancels_and_sends_nothing_without_a_note() {
    let mut shell = shell();
    shell.more.logs.open = true;
    // Send with an empty note goes nowhere.
    shell.logs_answered(true);
    assert!(!shell.more.logs.sending);
    assert!(shell.more.logs.open);
    // Cancel closes.
    shell.logs_answered(false);
    assert!(!shell.more.logs.open);
}

#[tokio::test]
async fn escape_closes_the_logs_dialog_unless_a_send_is_under_way() {
    let mut shell = shell();
    shell.more.logs.open = true;
    shell.more.logs.sending = true;
    shell.logs_escape();
    assert!(shell.more.logs.open);
    shell.more.logs.sending = false;
    shell.logs_escape();
    assert!(!shell.more.logs.open);
}

#[tokio::test]
async fn what_the_log_and_the_send_come_back_with_is_kept_and_said() {
    let mut shell = shell();
    shell.more.logs.open = true;
    shell.more.logs.sending = true;
    shell.more_reply(Reply::LogsPreview(("2.6.0".into(), "26200".into(), String::new())));
    assert_eq!(shell.more.logs.log.text(), "The log is empty.");
    shell.more_reply(Reply::LogsSent(Err("network".into())));
    assert!(!shell.more.logs.sending);
    assert_eq!(
        shell.more.logs.shown.failure.as_deref(),
        Some("Not sent: network. Try again, or write to orca@watchthelight.org.")
    );
    shell.more_reply(Reply::LogsSent(Ok("ABC".into())));
    assert_eq!(shell.more.logs.shown.sent.as_deref(), Some("ABC"));
    // Close after it went.
    shell.logs_answered(true);
    assert!(!shell.more.logs.open);
}

#[tokio::test]
async fn a_picture_that_was_read_is_shown_and_a_failed_one_is_said() {
    use crate::more_picture::{Kept, Pic};
    let mut shell = shell();
    let rgba = vec![200u8; 4 * 4 * 4];
    let kept = Kept { from: Some("Discord".into()), bytes: vec![], width: 4, height: 4, rgba };
    shell.picture_reply(Pic::Loaded(shell.more.followed.job.clone(), Some(kept)));
    let view = &shell.more.beyond.picture;
    assert!(view.ready && view.image.is_some());
    assert_eq!(view.from.as_deref(), Some("Discord"));
    shell.picture_reply(Pic::Chosen {
        discord: false,
        service: "Spotify".into(),
        result: Err("no_picture".into()),
    });
    let view = &shell.more.beyond.picture;
    assert_eq!(view.notice.as_deref(), Some("Your Spotify account has no profile picture."));
    // The picture in use stays.
    assert!(view.image.is_some());
    // A cancelled Discord sign-in says nothing.
    shell.picture_reply(Pic::Chosen {
        discord: true,
        service: "Discord".into(),
        result: Err("cancelled".into()),
    });
    assert!(shell.more.beyond.picture.discord_notice.is_none());
}

#[tokio::test]
async fn numbers_for_a_page_that_is_gone_are_dropped() {
    let mut shell = shell();
    shell.more_reply(Reply::Stats { id: "x".into(), result: Box::new(Err("network".into())) });
    assert!(shell.more.beyond.friend.is_none());
}
