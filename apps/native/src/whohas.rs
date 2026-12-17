// <wtl> project: orca | file: apps/native/src/whohas.rs | author: watchthelight </wtl>
//! Who in the Pod can play a track that is not in the queue yet (lib/whohas.ts, and the effects
//! of pod/AddTracks.svelte that ask): what the Pod answered is kept, the rows on show that lack
//! an answer are asked about, and what is known becomes the marks of a row. Nothing is guessed:
//! a seat with no answer is "not known". The timing is the page's: results that came are asked
//! about at once, a list that moved or an answer that came rests 150 ms first, a row asked
//! about is not asked again for 15 seconds, and a question carries ten tracks at most.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use orca_interface::pod::{Participant, PodView, WhoHas};
use orca_interface::screens::pod::found::{Has, Mark, says};

/// Most tracks one question carries, as the protocol allows (`ASK_MOST`).
pub const ASK_MOST: usize = 10;
/// How long a list that was moved has to stand before the Pod is asked about its rows
/// (`ASK_REST_MS`).
pub const REST: Duration = Duration::from_millis(150);
/// A row that got no answer is asked about again this much later at the earliest
/// (`ASK_AGAIN_MS`).
pub const AGAIN: Duration = Duration::from_secs(15);

/// The answers so far: by track, then by seat.
pub type Known = HashMap<String, HashMap<u8, Has>>;

/// The name a track goes by here: where it is on its first service. None for one without an id
/// (`refKey`).
pub fn ref_key(hit: &orca_app::pod::Hit) -> Option<String> {
    let first = hit.track.refs.first()?;
    let provider = serde_json::to_value(first.provider).ok()?;
    Some(format!("{}:{}", provider.as_str()?, first.id))
}

/// Whether rows show marks at all: this side can ask, and somebody else is there to answer
/// (`asks`).
pub fn asks(view: &PodView) -> bool {
    view.can_ask && view.stage != "over" && !view.guests.is_empty() && view.host.is_some()
}

/// Everyone in the Pod, this side first and then by seat (`marksOf`'s order).
pub fn people(view: &PodView) -> Vec<&Participant> {
    let mut all: Vec<&Participant> = view.host.iter().chain(view.guests.iter()).collect();
    all.sort_by_key(|person| (person.id != view.you, person.id));
    all
}

fn has_of(state: &str) -> Has {
    match state {
        "matched" => Has::Yes,
        "alternative" => Has::Other,
        "unavailable" => Has::No,
        _ => Has::Unknown,
    }
}

/// Takes in what the Pod's state says about this side's question. An answer of "not known"
/// changes nothing that was known. Whether anything new came.
pub fn merge(known: &mut Known, state: &WhoHas) -> bool {
    let mut changed = false;
    for (at, reference) in state.tracks.iter().enumerate() {
        let Some(reference) = reference else { continue };
        let key = format!("{}:{}", reference.provider, reference.id);
        for answer in &state.answers {
            let has = has_of(answer.found.get(at).map_or("pending", String::as_str));
            if has == Has::Unknown
                || known.get(&key).and_then(|seats| seats.get(&answer.who)) == Some(&has)
            {
                continue;
            }
            known.entry(key.clone()).or_default().insert(answer.who, has);
            changed = true;
        }
    }
    changed
}

/// Drops what a seat answered: somebody else sits there now, or their service changed.
pub fn forget(known: &mut Known, who: u8) {
    for seats in known.values_mut() {
        seats.remove(&who);
    }
}

/// The tracks to ask about next, as indices into `shown` (each a track's name, or none for one
/// without an id): those on show that lack an answer from somebody in the Pod and were not
/// asked about a moment ago (`recent`). At most [`ASK_MOST`], in the order they are shown.
pub fn wanted(
    shown: &[Option<String>],
    known: &Known,
    seats: &[u8],
    recent: &HashSet<String>,
) -> Vec<usize> {
    let mut out = Vec::new();
    let mut taken = HashSet::new();
    for (index, key) in shown.iter().enumerate() {
        let Some(key) = key else { continue };
        if taken.contains(key) || recent.contains(key) {
            continue;
        }
        if seats.iter().all(|seat| known.get(key).is_some_and(|has| has.contains_key(seat))) {
            continue;
        }
        taken.insert(key.clone());
        out.push(index);
        if out.len() == ASK_MOST {
            break;
        }
    }
    out
}

/// Tells one seat from whoever sat there before: the answers of one are not the other's.
pub fn seat_sign(person: &Participant) -> String {
    format!("{}\n{}\n{}", person.provider, person.orca_id.as_deref().unwrap_or(""), person.name)
}

/// The marks of one row, and the same in words.
pub fn marks_of(
    key: Option<&str>,
    known: &Known,
    view: &PodView,
    pictures: &HashMap<u8, orca_interface::screens::pod::Cover>,
) -> (Vec<Mark>, String) {
    let seats = key.and_then(|key| known.get(key));
    let list: Vec<Mark> = people(view)
        .into_iter()
        .map(|person| Mark {
            name: person.name.clone(),
            hue: person.avatar.hue,
            has: seats.and_then(|seats| seats.get(&person.id)).copied().unwrap_or(Has::Unknown),
            you: person.id == view.you,
            picture: pictures.get(&person.id).cloned(),
        })
        .collect();
    let said = says(&list);
    (list, said)
}

/// What the effect that asks looked at last: when any of it changes, the rest starts again.
#[derive(Clone, Debug, PartialEq)]
struct Looked {
    results: u64,
    version: u64,
    scroll: Option<u32>,
    seats: String,
    stale: bool,
}

/// This side's questions about tracks, and what they were answered.
#[derive(Debug, Default)]
pub struct Questions {
    pub known: Known,
    /// The people the answers are from, to tell when somebody else took a seat.
    signs: HashMap<u8, String>,
    /// When each row was last asked about, by its name.
    asked_at: HashMap<String, Instant>,
    /// Whether a question of this side may be open at the Pod.
    pub asking: bool,
    /// The rows of the question that is open at the Pod, by their names, and when it was sent.
    open: (HashSet<String>, Option<Instant>),
    version: u64,
    looked: Option<Looked>,
    due: Option<Instant>,
    /// The results the Pod was last asked about, to tell new results from a list that moved.
    asked_for: Option<u64>,
}

impl Questions {
    /// Takes in the people there now and what the Pod answered.
    pub fn take(&mut self, view: &PodView) {
        let mut now = HashMap::new();
        let mut forgot = false;
        for person in people(view) {
            let sign = seat_sign(person);
            if self.signs.get(&person.id).is_some_and(|was| *was != sign) {
                forget(&mut self.known, person.id);
                forgot = true;
            }
            now.insert(person.id, sign);
        }
        if forgot {
            self.asked_at.clear();
            self.version += 1;
        }
        self.signs = now;
        if let Some(state) = &view.who_has
            && merge(&mut self.known, state)
        {
            self.version += 1;
        }
    }

    /// When the next question is due, if one waits.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// Looks at what the panel stands on and says whether the Pod is to be asked now.
    /// `results` names the list on show (it changes when another one comes), `scroll` is where
    /// the list stands, `seats` is who is there to answer, and `stale` says the results on show
    /// belong to an older text.
    pub fn follow(
        &mut self,
        now: Instant,
        results: u64,
        scroll: Option<f32>,
        seats: String,
        stale: bool,
    ) -> bool {
        let looked = Looked {
            results,
            version: self.version,
            scroll: scroll.map(|at| at.round() as u32),
            seats,
            stale,
        };
        if self.looked.as_ref() != Some(&looked) {
            self.looked = Some(looked);
            self.due = if stale {
                None
            } else {
                let fresh = self.asked_for != Some(results);
                Some(if fresh { now } else { now + REST })
            };
        }
        if self.due.is_some_and(|due| due <= now) {
            self.due = None;
            self.asked_for = Some(results);
            return true;
        }
        false
    }

    /// The tracks to ask about from those on show (`shown`: each one's name), as indices into
    /// it, or none when there is nothing new to ask. The open question's rows that still lack
    /// an answer go into the next one with the new rows, because a question takes the place of
    /// this side's older one at every other side.
    pub fn pick(&mut self, now: Instant, shown: &[Option<String>], seats: &[u8]) -> Vec<usize> {
        let still: HashSet<String> = match self.open.1 {
            Some(at) if now.duration_since(at) < AGAIN => self.open.0.clone(),
            _ => HashSet::new(),
        };
        let recent: HashSet<String> = self
            .asked_at
            .iter()
            .filter(|(key, at)| now.duration_since(**at) < AGAIN && !still.contains(*key))
            .map(|(key, _)| key.clone())
            .collect();
        let picked = wanted(shown, &self.known, seats, &recent);
        let keys: HashSet<String> =
            picked.iter().filter_map(|at| shown.get(*at).cloned().flatten()).collect();
        if !keys.iter().any(|key| !still.contains(key)) {
            return Vec::new();
        }
        for key in &keys {
            self.asked_at.insert(key.clone(), now);
        }
        self.open = (keys, Some(now));
        self.asking = true;
        picked
    }

    /// The question goes with the panel: whether a question taking the open one back is due.
    pub fn close(&mut self) -> bool {
        let was = self.asking;
        self.asking = false;
        self.open = (HashSet::new(), None);
        self.due = None;
        self.looked = None;
        self.asked_for = None;
        was
    }
}

#[cfg(test)]
mod tests {
    use orca_interface::pod::{HasView, ProviderRef};

    use super::*;

    fn state(answers: Vec<(u8, Vec<&str>)>) -> WhoHas {
        WhoHas {
            tracks: vec![
                Some(ProviderRef { provider: "spotify".into(), id: "a".into() }),
                None,
                Some(ProviderRef { provider: "spotify".into(), id: "b".into() }),
            ],
            answers: answers
                .into_iter()
                .map(|(who, found)| HasView {
                    who,
                    found: found.into_iter().map(String::from).collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn answers_are_kept_by_track_and_seat_and_not_known_changes_nothing() {
        let mut known = Known::new();
        let first = state(vec![(1, vec!["matched", "pending", "pending"])]);
        assert!(merge(&mut known, &first));
        assert_eq!(known["spotify:a"][&1], Has::Yes);
        assert!(!known.contains_key("spotify:b"));
        // The same again changes nothing; "not known" does not take back what was known.
        assert!(!merge(&mut known, &first));
        let later = state(vec![(1, vec!["pending", "pending", "unavailable"])]);
        assert!(merge(&mut known, &later));
        assert_eq!(known["spotify:a"][&1], Has::Yes);
        assert_eq!(known["spotify:b"][&1], Has::No);
        let other = state(vec![(2, vec!["alternative", "matched", "pending"])]);
        assert!(merge(&mut known, &other));
        assert_eq!(known["spotify:a"][&2], Has::Other);
    }

    #[test]
    fn a_seat_that_changed_hands_loses_its_answers() {
        let mut known = Known::new();
        merge(&mut known, &state(vec![(1, vec!["matched", "x", "matched"])]));
        merge(&mut known, &state(vec![(2, vec!["matched", "x", "matched"])]));
        forget(&mut known, 1);
        assert!(!known["spotify:a"].contains_key(&1));
        assert!(known["spotify:a"].contains_key(&2));
    }

    fn names(list: &[&str]) -> Vec<Option<String>> {
        list.iter().map(|name| (!name.is_empty()).then(|| (*name).to_owned())).collect()
    }

    #[test]
    fn only_rows_that_lack_an_answer_from_somebody_are_asked_and_ten_at_most() {
        let mut known = Known::new();
        known.entry("t:1".into()).or_default().extend([(0, Has::Yes), (1, Has::No)]);
        known.entry("t:2".into()).or_default().insert(0, Has::Yes);
        let shown = names(&["t:1", "t:2", "", "t:2", "t:3"]);
        let asked = wanted(&shown, &known, &[0, 1], &HashSet::new());
        // t:1 is answered by everybody, t:2 lacks seat 1 (once), the row without an id is
        // skipped, t:3 lacks both.
        assert_eq!(asked, [1, 4]);
        let recent: HashSet<String> = ["t:2".to_owned()].into();
        assert_eq!(wanted(&shown, &known, &[0, 1], &recent), [4]);
        let many: Vec<Option<String>> = (0..30).map(|n| Some(format!("t:{n}"))).collect();
        assert_eq!(wanted(&many, &Known::new(), &[0, 1], &HashSet::new()).len(), ASK_MOST);
    }

    #[test]
    fn new_results_are_asked_about_at_once_and_a_moved_list_after_a_rest() {
        let mut q = Questions::default();
        let t = Instant::now();
        // Results came: due at once.
        assert!(q.follow(t, 1, Some(0.0), "a".into(), false));
        // Nothing changed: not due again.
        assert!(!q.follow(t + Duration::from_millis(500), 1, Some(0.0), "a".into(), false));
        // The list was moved: it rests 150 ms.
        let moved = t + Duration::from_secs(1);
        assert!(!q.follow(moved, 1, Some(56.0), "a".into(), false));
        assert!(!q.follow(moved + Duration::from_millis(149), 1, Some(56.0), "a".into(), false));
        assert!(q.follow(moved + Duration::from_millis(150), 1, Some(56.0), "a".into(), false));
        // Moved again before the rest was over: the rest starts again.
        let again = moved + Duration::from_secs(1);
        assert!(!q.follow(again, 1, Some(112.0), "a".into(), false));
        assert!(!q.follow(again + Duration::from_millis(100), 1, Some(168.0), "a".into(), false));
        assert!(!q.follow(again + Duration::from_millis(200), 1, Some(168.0), "a".into(), false));
        assert!(q.follow(again + Duration::from_millis(250), 1, Some(168.0), "a".into(), false));
        // Other results: at once again.
        assert!(q.follow(again + Duration::from_secs(1), 2, Some(0.0), "a".into(), false));
    }

    #[test]
    fn nothing_is_asked_while_the_results_belong_to_an_older_text() {
        let mut q = Questions::default();
        let t = Instant::now();
        assert!(!q.follow(t, 1, Some(0.0), "a".into(), true));
        assert!(!q.follow(t + Duration::from_secs(1), 1, Some(0.0), "a".into(), true));
        assert_eq!(q.due(), None);
        // The search ended: the results are new, and asked about at once.
        assert!(q.follow(t + Duration::from_secs(2), 1, Some(0.0), "a".into(), false));
    }

    #[test]
    fn a_row_asked_about_is_not_asked_again_for_fifteen_seconds_but_the_open_ones_ride_along() {
        let mut q = Questions::default();
        let t = Instant::now();
        let shown = names(&["t:1", "t:2", "t:3"]);
        assert_eq!(q.pick(t, &shown, &[0, 1]), [0, 1, 2]);
        assert!(q.asking);
        // Nothing new within the rest: the open question stands, nothing is sent.
        assert!(q.pick(t + Duration::from_secs(1), &shown, &[0, 1]).is_empty());
        // A new row comes into view: it is asked with the open question's rows that lack answers.
        let more = names(&["t:1", "t:2", "t:3", "t:4"]);
        assert_eq!(q.pick(t + Duration::from_secs(2), &more, &[0, 1]), [0, 1, 2, 3]);
        // After the open question's time is out, the old rows count as asked a moment ago only
        // until fifteen seconds have passed since they were.
        assert_eq!(q.pick(t + Duration::from_secs(40), &more, &[0, 1]), [0, 1, 2, 3]);
    }

    #[test]
    fn closing_takes_the_question_back_once() {
        let mut q = Questions::default();
        assert!(!q.close());
        q.pick(Instant::now(), &names(&["t:1"]), &[0]);
        assert!(q.close());
        assert!(!q.close());
    }
}
