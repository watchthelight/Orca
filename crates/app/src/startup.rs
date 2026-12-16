// <wtl> project: orca | file: crates/app/src/startup.rs | author: watchthelight </wtl>
//! What has to happen before the main window is shown, and how far along it is.
//!
//! The loading window draws its bar from a [`Snapshot`], and a snapshot only counts stages that
//! have really completed. Nothing in this module reads a clock, touches a window or sleeps. The
//! shell passes in the time since launch, so every rule here is tested with chosen times.

use std::time::Duration;

use serde::Serialize;

/// The loading window stays up at least this long after it drew its first picture, so it cannot
/// flash past unread.
pub const MIN_VISIBLE: Duration = Duration::from_millis(600);

/// The main window is not created until the loading window has drawn itself, so that the stages
/// that follow are seen as they complete. If the loading window has drawn nothing this long
/// after the shell came up, startup goes on without it.
pub const SPLASH_GRACE: Duration = Duration::from_millis(1000);

/// When startup has run this long, the loading window names the stage it is waiting for and
/// offers to close Orca.
pub const STALL_NOTICE: Duration = Duration::from_secs(10);

/// One thing that must complete before the main window is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The shell is set up: the loading window exists and the commands are registered.
    Shell,
    /// The main window began loading the interface.
    Request,
    /// The interface's page and scripts are loaded.
    Page,
    /// The interface built its screen and reported in.
    Interface,
    /// The night sky's finer map is on disk (skymap.rs). Only a first start waits for it: a map
    /// kept from before is found in a moment, and a fetch that fails or runs past
    /// `skymap::FIRST_START_WAIT` completes the stage anyway.
    Sky,
}

impl Stage {
    /// Every stage, in the order they normally complete.
    pub const ALL: [Stage; 5] =
        [Stage::Shell, Stage::Request, Stage::Page, Stage::Interface, Stage::Sky];

    const fn index(self) -> usize {
        self as usize
    }

    /// The name used in messages between the shell and its pages. The wording for each stage
    /// is the pages' business: `src/strings/startup.ts`.
    pub const fn id(self) -> &'static str {
        match self {
            Stage::Shell => "shell",
            Stage::Request => "request",
            Stage::Page => "page",
            Stage::Interface => "interface",
            Stage::Sky => "sky",
        }
    }
}

/// What the shell should do after a [`Tracker::tick`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Not yet. Look again when something changes, and at `until` at the latest.
    Wait { until: Option<Duration> },
    /// Create the main window, hidden, and let it load the interface. Said once.
    OpenMain,
    /// Show the main window and close the loading window now.
    Reveal,
    /// Nothing more will be shown, so the process ends. `failed` says whether startup broke or
    /// the loading window was closed by hand.
    Quit { failed: bool },
    /// The main window is up. Nothing is left to do.
    Done,
}

/// One row of a [`Snapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StageReport {
    pub id: &'static str,
    /// Milliseconds after launch at which the stage completed.
    pub done_ms: Option<u64>,
}

/// Startup has been running for [`STALL_NOTICE`] and this stage is still open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stall {
    pub stage: &'static str,
    pub after_ms: u64,
}

/// The step at which startup gave up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailedStep {
    /// The main window could not be created.
    OpenMain,
    /// The main window was ready and could not be put on screen.
    ShowMain,
}

impl FailedStep {
    pub const ALL: [FailedStep; 2] = [FailedStep::OpenMain, FailedStep::ShowMain];

    /// The name used in messages between the shell and its pages.
    pub const fn id(self) -> &'static str {
        match self {
            FailedStep::OpenMain => "open_main",
            FailedStep::ShowMain => "show_main",
        }
    }
}

/// Why startup gave up: the step, and what the system said about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub step: &'static str,
    pub detail: String,
}

/// Where startup stands. This is the whole of what the pages are told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// Goes up with every change, so a late message never replaces a newer one.
    pub revision: u32,
    pub completed: usize,
    pub total: usize,
    pub stages: Vec<StageReport>,
    pub stalled: Option<Stall>,
    pub failed: Option<Failure>,
    /// When the loading window had its first picture on screen.
    pub splash_painted_ms: Option<u64>,
    pub revealed_ms: Option<u64>,
}

/// Records which stages have completed and decides when the main window may be shown.
#[derive(Debug, Default)]
pub struct Tracker {
    done: [Option<Duration>; Stage::ALL.len()],
    revision: u32,
    splash_painted: Option<Duration>,
    splash_closed: bool,
    main_asked: bool,
    stall_noticed: bool,
    failure: Option<Failure>,
    revealed: Option<Duration>,
}

impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Changes whenever [`Tracker::snapshot`] would return something different.
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// Record that `stage` completed `at` after launch. A stage completes once: a second report,
    /// from a page reload for example, changes nothing. Returns whether this was news.
    pub fn complete(&mut self, stage: Stage, at: Duration) -> bool {
        let slot = &mut self.done[stage.index()];
        if slot.is_some() {
            return false;
        }
        *slot = Some(at);
        self.revision += 1;
        // Only the main window completes the interface's stages, so it exists.
        self.main_asked |= matches!(stage, Stage::Request | Stage::Page | Stage::Interface);
        true
    }

    /// The loading window has its first picture on screen.
    pub fn splash_painted(&mut self, at: Duration) -> bool {
        if self.splash_painted.is_some() || self.splash_closed {
            return false;
        }
        self.splash_painted = Some(at);
        self.revision += 1;
        true
    }

    /// The loading window is gone. Before the main window is up that can only be the person at
    /// the keyboard closing it, and it ends the start: see [`Tracker::tick`].
    pub fn splash_closed(&mut self) {
        self.splash_closed = true;
    }

    /// Startup cannot go on. `detail` is what the system said. The first failure is kept, and
    /// a failure after the main window is up is not a startup failure.
    pub fn fail(&mut self, step: FailedStep, detail: impl Into<String>) -> bool {
        if self.failure.is_some() || self.revealed.is_some() {
            return false;
        }
        self.failure = Some(Failure { step: step.id(), detail: detail.into() });
        self.revision += 1;
        true
    }

    pub fn has_failed(&self) -> bool {
        self.failure.is_some()
    }

    /// The main window was shown `at` after launch.
    pub fn revealed(&mut self, at: Duration) -> bool {
        if self.revealed.is_some() {
            return false;
        }
        self.revealed = Some(at);
        self.revision += 1;
        true
    }

    /// The main window has been shown.
    pub fn is_revealed(&self) -> bool {
        self.revealed.is_some()
    }

    pub fn is_complete(&self) -> bool {
        self.done.iter().all(Option::is_some)
    }

    fn first_open(&self) -> Option<Stage> {
        Stage::ALL.into_iter().find(|stage| self.done[stage.index()].is_none())
    }

    /// Bring the tracker up to `now` and say what the shell should do.
    ///
    /// A normal start: the shell comes up, the loading window draws itself, the main window is
    /// created hidden and loads the interface, and once every stage is done and the loading
    /// window has been readable for [`MIN_VISIBLE`], the main window takes its place.
    ///
    /// What can go wrong, and what happens then:
    ///
    /// - The loading window draws nothing. Startup goes on without it after [`SPLASH_GRACE`],
    ///   and the main window is shown as soon as it is ready.
    /// - The loading window is closed by hand. The process ends: whoever closed it does not
    ///   want a main window a moment later.
    /// - The stages are not done by [`STALL_NOTICE`]. The snapshot says so from then on. If no
    ///   loading window drew, the main window is shown as it is, because it has a title bar.
    /// - Startup fails. A loading window that drew shows the reason and a way out. Without one
    ///   the process ends.
    pub fn tick(&mut self, now: Duration) -> Next {
        if self.revealed.is_some() {
            return Next::Done;
        }
        if self.splash_closed {
            return Next::Quit { failed: self.failure.is_some() };
        }
        if self.failure.is_some() {
            return if self.splash_painted.is_some() {
                Next::Wait { until: None }
            } else {
                Next::Quit { failed: true }
            };
        }
        if !self.stall_noticed && !self.is_complete() && now >= STALL_NOTICE {
            self.stall_noticed = true;
            self.revision += 1;
        }
        if !self.main_asked {
            let Some(shell) = self.done[Stage::Shell.index()] else {
                return self.wait_for_news(None);
            };
            let limit = shell + SPLASH_GRACE;
            if self.splash_painted.is_some() || now >= limit {
                self.main_asked = true;
                return Next::OpenMain;
            }
            return self.wait_for_news(Some(limit));
        }
        if self.is_complete() {
            return match self.splash_painted {
                Some(painted) if now < painted + MIN_VISIBLE => {
                    Next::Wait { until: Some(painted + MIN_VISIBLE) }
                }
                _ => Next::Reveal,
            };
        }
        if self.stall_noticed && self.splash_painted.is_none() {
            return Next::Reveal;
        }
        self.wait_for_news(None)
    }

    /// Wait for a change, but not past `limit` and not past the moment the stall is due.
    fn wait_for_news(&self, limit: Option<Duration>) -> Next {
        let stall = (!self.stall_noticed).then_some(STALL_NOTICE);
        let until = match (limit, stall) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Next::Wait { until }
    }

    pub fn snapshot(&self) -> Snapshot {
        let stages = Stage::ALL
            .into_iter()
            .map(|stage| StageReport {
                id: stage.id(),
                done_ms: self.done[stage.index()].map(millis),
            })
            .collect();
        let stalled = match self.first_open() {
            Some(stage) if self.stall_noticed && self.failure.is_none() => {
                Some(Stall { stage: stage.id(), after_ms: millis(STALL_NOTICE) })
            }
            _ => None,
        };
        Snapshot {
            revision: self.revision,
            completed: self.done.iter().flatten().count(),
            total: Stage::ALL.len(),
            stages,
            stalled,
            failed: self.failure.clone(),
            splash_painted_ms: self.splash_painted.map(millis),
            revealed_ms: self.revealed.map(millis),
        }
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// A tracker whose main window is open and loading: the shell came up at 300 ms and the
    /// loading window drew at 450 ms.
    fn loading() -> Tracker {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        tracker.splash_painted(ms(450));
        assert_eq!(tracker.tick(ms(450)), Next::OpenMain);
        tracker
    }

    fn finish(tracker: &mut Tracker, at: Duration) {
        for stage in Stage::ALL {
            tracker.complete(stage, at);
        }
    }

    fn fixture(text: &str) -> serde_json::Value {
        serde_json::from_str(text).expect("the fixture is JSON")
    }

    fn as_json(tracker: &Tracker) -> serde_json::Value {
        serde_json::to_value(tracker.snapshot()).expect("a snapshot serializes")
    }

    #[test]
    fn a_new_tracker_has_done_nothing() {
        let mut tracker = Tracker::new();
        let snapshot = tracker.snapshot();
        assert_eq!((snapshot.completed, snapshot.total, snapshot.revision), (0, 5, 0));
        assert!(snapshot.stages.iter().all(|stage| stage.done_ms.is_none()));
        assert_eq!(snapshot.stalled, None);
        assert_eq!(tracker.tick(ms(1)), Next::Wait { until: Some(STALL_NOTICE) });
        assert_eq!(tracker.revision(), 0, "waiting changes nothing");
    }

    #[test]
    fn a_normal_start_runs_in_this_order() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        assert_eq!(tracker.tick(ms(300)), Next::Wait { until: Some(ms(300) + SPLASH_GRACE) });
        tracker.splash_painted(ms(450));
        assert_eq!(tracker.tick(ms(450)), Next::OpenMain);
        assert_eq!(tracker.tick(ms(451)), Next::Wait { until: Some(STALL_NOTICE) });
        tracker.complete(Stage::Request, ms(520));
        tracker.complete(Stage::Page, ms(560));
        assert_eq!(tracker.snapshot().completed, 3);
        assert_eq!(tracker.tick(ms(560)), Next::Wait { until: Some(STALL_NOTICE) });
        tracker.complete(Stage::Sky, ms(570));
        tracker.complete(Stage::Interface, ms(580));
        let until = ms(450) + MIN_VISIBLE;
        assert_eq!(tracker.tick(ms(580)), Next::Wait { until: Some(until) });
        assert_eq!(tracker.tick(until - ms(1)), Next::Wait { until: Some(until) });
        assert_eq!(tracker.tick(until), Next::Reveal);
        assert!(tracker.revealed(until + ms(2)));
        assert_eq!(tracker.tick(until + ms(3)), Next::Done);
    }

    #[test]
    fn a_stage_counts_once_and_keeps_its_first_time() {
        let mut tracker = Tracker::new();
        assert!(tracker.complete(Stage::Page, ms(300)));
        assert!(!tracker.complete(Stage::Page, ms(900)), "a reload is not news");
        let snapshot = tracker.snapshot();
        assert_eq!((snapshot.completed, snapshot.revision), (1, 1));
        assert_eq!(snapshot.stages[2].done_ms, Some(300));
    }

    #[test]
    fn stages_may_complete_in_any_order() {
        let mut tracker = Tracker::new();
        for (n, stage) in [Stage::Interface, Stage::Sky, Stage::Shell, Stage::Page, Stage::Request]
            .into_iter()
            .enumerate()
        {
            assert!(!tracker.is_complete());
            assert_eq!(tracker.snapshot().completed, n);
            tracker.complete(stage, ms(10));
        }
        assert!(tracker.is_complete());
        assert_eq!(tracker.snapshot().completed, 5);
    }

    #[test]
    fn a_sky_map_found_first_does_not_skip_the_main_window() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Sky, ms(120));
        tracker.complete(Stage::Shell, ms(300));
        tracker.splash_painted(ms(450));
        assert_eq!(tracker.tick(ms(450)), Next::OpenMain);
    }

    #[test]
    fn the_window_waits_for_the_sky_map() {
        let mut tracker = loading();
        for stage in [Stage::Request, Stage::Page, Stage::Interface] {
            tracker.complete(stage, ms(600));
        }
        assert_eq!(tracker.tick(ms(2000)), Next::Wait { until: Some(STALL_NOTICE) });
        tracker.complete(Stage::Sky, ms(3900));
        assert_eq!(tracker.tick(ms(3900)), Next::Reveal);
    }

    #[test]
    fn the_main_window_is_asked_for_once() {
        let mut tracker = loading();
        for at in [451, 900, 5000] {
            assert_ne!(tracker.tick(ms(at)), Next::OpenMain);
        }
    }

    #[test]
    fn the_main_window_does_not_wait_for_a_loading_window_that_draws_nothing() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        let limit = ms(300) + SPLASH_GRACE;
        assert_eq!(tracker.tick(limit - ms(1)), Next::Wait { until: Some(limit) });
        assert_eq!(tracker.tick(limit), Next::OpenMain);
    }

    #[test]
    fn closing_the_loading_window_ends_the_start_wherever_it_stands() {
        let quit = Next::Quit { failed: false };

        let mut before_the_shell = Tracker::new();
        before_the_shell.splash_closed();
        assert_eq!(before_the_shell.tick(ms(100)), quit);

        let mut before_it_drew = Tracker::new();
        before_it_drew.complete(Stage::Shell, ms(300));
        before_it_drew.splash_closed();
        assert_eq!(before_it_drew.tick(ms(310)), quit, "no main window is opened for it");

        let mut while_loading = loading();
        while_loading.complete(Stage::Request, ms(520));
        while_loading.splash_closed();
        assert_eq!(while_loading.tick(ms(530)), quit);

        let mut when_ready = loading();
        finish(&mut when_ready, ms(520));
        when_ready.splash_closed();
        assert_eq!(when_ready.tick(ms(600)), quit);

        let mut when_stalled = loading();
        assert_eq!(when_stalled.tick(STALL_NOTICE), Next::Wait { until: None });
        when_stalled.splash_closed();
        assert_eq!(when_stalled.tick(STALL_NOTICE + ms(900)), quit);
    }

    #[test]
    fn closing_the_loading_window_after_the_main_window_is_up_ends_nothing() {
        let mut tracker = loading();
        finish(&mut tracker, ms(520));
        assert_eq!(tracker.tick(ms(1050)), Next::Reveal);
        tracker.revealed(ms(1052));
        // This is the shell closing it, right after it showed the main window.
        tracker.splash_closed();
        assert_eq!(tracker.tick(ms(1060)), Next::Done);
    }

    #[test]
    fn nothing_is_opened_before_the_shell_is_up() {
        let mut tracker = Tracker::new();
        tracker.splash_painted(ms(200));
        assert_eq!(tracker.tick(ms(250)), Next::Wait { until: Some(STALL_NOTICE) });
    }

    #[test]
    fn a_main_window_that_is_already_loading_is_not_asked_for() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        tracker.complete(Stage::Request, ms(320));
        tracker.splash_painted(ms(450));
        assert_eq!(tracker.tick(ms(450)), Next::Wait { until: Some(STALL_NOTICE) });
    }

    #[test]
    fn a_slow_startup_does_not_wait_any_longer() {
        let mut tracker = loading();
        finish(&mut tracker, ms(4000));
        assert_eq!(tracker.tick(ms(4000)), Next::Reveal);
    }

    #[test]
    fn a_loading_window_that_never_drew_does_not_hold_the_main_window_back() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        assert_eq!(tracker.tick(ms(300) + SPLASH_GRACE), Next::OpenMain);
        finish(&mut tracker, ms(1500));
        assert_eq!(tracker.tick(ms(1500)), Next::Reveal);
    }

    #[test]
    fn a_loading_window_that_drew_late_still_gets_its_minimum() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        assert_eq!(tracker.tick(ms(300) + SPLASH_GRACE), Next::OpenMain);
        tracker.splash_painted(ms(1400));
        finish(&mut tracker, ms(1500));
        assert_eq!(tracker.tick(ms(1500)), Next::Wait { until: Some(ms(1400) + MIN_VISIBLE) });
    }

    #[test]
    fn a_stall_names_the_first_open_stage_and_follows_it() {
        let mut tracker = loading();
        tracker.complete(Stage::Request, ms(520));
        assert_eq!(tracker.tick(STALL_NOTICE - ms(1)), Next::Wait { until: Some(STALL_NOTICE) });
        assert_eq!(tracker.snapshot().stalled, None);

        let before = tracker.revision();
        assert_eq!(tracker.tick(STALL_NOTICE), Next::Wait { until: None });
        assert_eq!(tracker.revision(), before + 1, "the notice is a change the pages must hear of");
        let stalled = tracker.snapshot().stalled.expect("the stall is reported");
        assert_eq!((stalled.stage, stalled.after_ms), ("page", 10_000));

        // Noticing it a second time is not news.
        assert_eq!(tracker.tick(STALL_NOTICE + ms(500)), Next::Wait { until: None });
        assert_eq!(tracker.revision(), before + 1);

        tracker.complete(Stage::Page, ms(11_000));
        let stalled = tracker.snapshot().stalled.expect("one stage is still open");
        assert_eq!(stalled.stage, "interface");

        tracker.complete(Stage::Interface, ms(11_500));
        let stalled = tracker.snapshot().stalled.expect("one stage is still open");
        assert_eq!(stalled.stage, "sky");

        // It finishes late after all: the notice goes away and the main window comes up.
        tracker.complete(Stage::Sky, ms(12_000));
        assert_eq!(tracker.snapshot().stalled, None);
        assert_eq!(tracker.tick(ms(12_000)), Next::Reveal);
    }

    #[test]
    fn a_shell_that_never_comes_up_is_a_stall_too() {
        let mut tracker = Tracker::new();
        assert_eq!(tracker.tick(STALL_NOTICE), Next::Wait { until: None });
        let stalled = tracker.snapshot().stalled.expect("the stall is reported");
        assert_eq!(stalled.stage, "shell");
    }

    #[test]
    fn a_stall_with_nothing_readable_on_screen_shows_the_main_window_as_it_is() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        assert_eq!(tracker.tick(ms(300) + SPLASH_GRACE), Next::OpenMain);
        tracker.complete(Stage::Request, ms(1400));
        assert_eq!(tracker.tick(ms(5000)), Next::Wait { until: Some(STALL_NOTICE) });
        assert_eq!(tracker.tick(STALL_NOTICE), Next::Reveal);
    }

    #[test]
    fn a_stall_with_a_loading_window_on_screen_leaves_the_choice_to_its_reader() {
        let mut tracker = loading();
        tracker.complete(Stage::Request, ms(520));
        assert_eq!(tracker.tick(STALL_NOTICE), Next::Wait { until: None });
        assert_eq!(tracker.tick(STALL_NOTICE * 6), Next::Wait { until: None });
    }

    #[test]
    fn a_failure_is_shown_on_a_loading_window_that_drew() {
        let mut tracker = loading();
        let before = tracker.revision();
        assert!(tracker.fail(FailedStep::OpenMain, "no such window"));
        assert_eq!(tracker.revision(), before + 1, "the loading window must hear of it");
        assert!(tracker.has_failed());
        assert_eq!(tracker.tick(ms(500)), Next::Wait { until: None });

        // Ten seconds on it is still a failure, not a stall, and nothing new is said.
        assert_eq!(tracker.tick(STALL_NOTICE + ms(1)), Next::Wait { until: None });
        assert_eq!(tracker.revision(), before + 1);
        let snapshot = tracker.snapshot();
        let failure = snapshot.failed.expect("the failure is reported");
        assert_eq!((failure.step, failure.detail.as_str()), ("open_main", "no such window"));
        assert_eq!(snapshot.stalled, None);

        // Its reader closes it: the process ends and reports the failure.
        tracker.splash_closed();
        assert_eq!(tracker.tick(STALL_NOTICE + ms(2)), Next::Quit { failed: true });
    }

    #[test]
    fn a_failure_with_no_loading_window_to_show_it_ends_the_start() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(300));
        assert_eq!(tracker.tick(ms(300) + SPLASH_GRACE), Next::OpenMain);
        tracker.fail(FailedStep::OpenMain, "no such window");
        assert_eq!(tracker.tick(ms(1310)), Next::Quit { failed: true });
    }

    #[test]
    fn a_main_window_that_cannot_be_shown_is_a_failure_too() {
        let mut tracker = loading();
        finish(&mut tracker, ms(520));
        assert_eq!(tracker.tick(ms(1050)), Next::Reveal);
        tracker.fail(FailedStep::ShowMain, "no such window");
        assert_eq!(tracker.tick(ms(1051)), Next::Wait { until: None }, "no second try");
    }

    #[test]
    fn the_first_failure_is_the_one_that_is_kept() {
        let mut tracker = loading();
        assert!(tracker.fail(FailedStep::OpenMain, "first"));
        let revision = tracker.revision();
        assert!(!tracker.fail(FailedStep::ShowMain, "second"));
        assert_eq!(tracker.revision(), revision);
        let kept = tracker.snapshot().failed.expect("the failure is reported");
        assert_eq!((kept.step, kept.detail.as_str()), ("open_main", "first"));
    }

    #[test]
    fn nothing_fails_startup_once_the_main_window_is_up() {
        let mut tracker = loading();
        finish(&mut tracker, ms(520));
        tracker.revealed(ms(1052));
        assert!(!tracker.fail(FailedStep::ShowMain, "too late to matter"));
        assert!(!tracker.has_failed());
        assert_eq!(tracker.snapshot().failed, None);
    }

    #[test]
    fn a_finished_startup_is_never_called_stalled() {
        let mut tracker = loading();
        finish(&mut tracker, ms(520));
        tracker.revealed(ms(1052));
        let before = tracker.revision();
        assert_eq!(tracker.tick(STALL_NOTICE + ms(1)), Next::Done);
        assert_eq!(tracker.revision(), before);
        assert_eq!(tracker.snapshot().stalled, None);
    }

    #[test]
    fn showing_the_main_window_ends_it() {
        let mut tracker = loading();
        finish(&mut tracker, ms(520));
        assert_eq!(tracker.tick(ms(1050)), Next::Reveal);
        assert!(tracker.revealed(ms(1052)));
        assert!(!tracker.revealed(ms(1100)));
        assert_eq!(tracker.tick(ms(1100)), Next::Done);
        assert_eq!(tracker.snapshot().revealed_ms, Some(1052));
    }

    #[test]
    fn a_loading_window_that_was_closed_cannot_draw() {
        let mut tracker = Tracker::new();
        tracker.splash_closed();
        assert!(!tracker.splash_painted(ms(200)));
        assert_eq!(tracker.snapshot().splash_painted_ms, None);
    }

    #[test]
    fn a_loading_window_draws_once() {
        let mut tracker = Tracker::new();
        assert!(tracker.splash_painted(ms(200)));
        assert!(!tracker.splash_painted(ms(900)), "a reload is not a second first picture");
        assert_eq!(tracker.snapshot().splash_painted_ms, Some(200));
    }

    #[test]
    fn stages_are_listed_in_the_order_they_are_declared() {
        for (n, stage) in Stage::ALL.into_iter().enumerate() {
            assert_eq!(stage.index(), n);
        }
    }

    /// The pages hold the wording for every id in this file, and their tests read it too.
    #[test]
    fn the_ids_the_pages_have_words_for_are_the_ids_the_shell_sends() {
        let expected = fixture(include_str!("../../../apps/desktop/fixtures/startup-ids.json"));
        let stages: Vec<&str> = Stage::ALL.into_iter().map(Stage::id).collect();
        let steps: Vec<&str> = FailedStep::ALL.into_iter().map(FailedStep::id).collect();
        assert_eq!(serde_json::json!({ "stages": stages, "failed_steps": steps }), expected);
    }

    // The files below are what the pages' own tests read, so a field renamed on one side fails
    // on the other. The times in them are test inputs, not measurements.

    fn two_stages_in() -> Tracker {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(40));
        tracker.splash_painted(ms(180));
        tracker.complete(Stage::Request, ms(220));
        tracker
    }

    #[test]
    fn a_loading_snapshot_has_the_agreed_shape() {
        let tracker = two_stages_in();
        let expected = fixture(include_str!("../../../apps/desktop/fixtures/startup-loading.json"));
        assert_eq!(as_json(&tracker), expected);
    }

    #[test]
    fn a_stalled_snapshot_has_the_agreed_shape() {
        let mut tracker = two_stages_in();
        tracker.complete(Stage::Page, ms(400));
        tracker.tick(STALL_NOTICE);
        let expected = fixture(include_str!("../../../apps/desktop/fixtures/startup-stalled.json"));
        assert_eq!(as_json(&tracker), expected);
    }

    #[test]
    fn a_failed_snapshot_has_the_agreed_shape() {
        let mut tracker = Tracker::new();
        tracker.complete(Stage::Shell, ms(40));
        tracker.splash_painted(ms(180));
        tracker.fail(FailedStep::OpenMain, "test input");
        let expected = fixture(include_str!("../../../apps/desktop/fixtures/startup-failed.json"));
        assert_eq!(as_json(&tracker), expected);
    }

    #[test]
    fn a_finished_snapshot_has_the_agreed_shape() {
        let mut tracker = two_stages_in();
        tracker.complete(Stage::Page, ms(400));
        tracker.complete(Stage::Interface, ms(430));
        tracker.complete(Stage::Sky, ms(330));
        tracker.revealed(ms(781));
        let expected =
            fixture(include_str!("../../../apps/desktop/fixtures/startup-finished.json"));
        assert_eq!(as_json(&tracker), expected);
    }
}
