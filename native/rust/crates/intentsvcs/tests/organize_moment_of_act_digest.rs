//! AT-04.5 / AC-04.5: **`organize` refuses when the tree digest computed
//! immediately before the irreversible step differs from the one it measured, and
//! the refusal names the difference.**
//!
//! **IT LOCKS AGAINST ANY PROCESS, NOT AGAINST OTHER `organize` RUNS.** `info`,
//! `st list`, `doctor` and `export` all materialise the store on access, so a
//! peer typing a read verb is enough to move the tree. That is why the defence
//! cannot be "the estate was quiet when I measured" -- quietness is not
//! establishable over any window, and a lock held against one's own kind leaves
//! the common case uncovered.
//!
//! **THE ORDER IS THE PROPERTY, AND IT IS ASSERTED DIRECTLY.** A guard that ran
//! after the removals would be a report, not a refusal. The decisive arm here is
//! not that a stale digest returns an error -- it is that the file is STILL THERE
//! afterwards.

use std::cell::Cell;
use std::path::PathBuf;

use crate::common::{Fixture, ctx, gate_open, sample_thread};
use intentsvcs::ingest::Canon;
use intentsvcs::intentfiles;
use intentsvcs::organize::{Action, Mode, OrganizeError, Plan, Step, TreeState, plan};
use intentsvcs::preconditions;

const PLANNED: &str = "digest-as-planned";
const MOVED: &str = "digest-after-a-peer-wrote";

fn canon() -> Canon {
  Canon {
    threads: vec![sample_thread("ST0001")],
    ..Default::default()
  }
}

/// Canon in which AC-00.1's ship gate is genuinely open.
///
/// **The digest guard is the subject here, so the OTHER gate has to be out of
/// the way -- and the only honest way to move it is to satisfy it.** With the
/// ship gate refusing, `apply` takes no irreversible step at all, so every
/// assertion below would pass for the wrong reason: the file survives because
/// nothing was ever going to remove it, not because the digest moved.
fn gate_is_open() -> Canon {
  Canon {
    threads: vec![gate_open()],
    ..Default::default()
  }
}

/// A plan holding exactly one removal, whose bytes match disk so the gate would
/// clear it. Any refusal is therefore the digest guard and nothing else.
fn removal_plan(fx: &Fixture, rel: &str) -> (PathBuf, Plan) {
  let body = "# gone\n";
  fx.write_file(rel, body);
  let path = fx.path(rel);
  (
    path.clone(),
    Plan {
      steps: vec![Step {
        path,
        action: Action::Dehydrate,
        content: Some(body.as_bytes().to_vec()),
      }],
      digest: PLANNED.to_string(),
      preconditions: preconditions::check(&gate_is_open()),
      // **THE FIXTURE'S OWN TREE, NOT THE REAL ESTATE.** `estate_root` bounds
      // where `prune_emptied` may remove a directory, so a fixture pointing it
      // anywhere real would let a digest-guard test delete outside its tempdir.
      // These arms all refuse before pruning, which is exactly why the value has
      // to be safe rather than merely unused today.
      estate_root: fx.path(""),
      project: fx.project(),
      earlier_renders: std::collections::BTreeMap::new(),
    },
  )
}

#[test]
fn a_matching_digest_lets_the_removal_proceed() {
  let fx = Fixture::new();
  let (path, p) = removal_plan(&fx, "doomed.md");
  let report = p
    .run(Mode::Apply, &|| PLANNED.to_string())
    .expect("an unmoved tree applies");
  assert_eq!(report.dehydrated, vec![path.clone()]);
  assert!(!path.exists(), "the removal must actually happen");
}

#[test]
fn a_moved_tree_refuses_and_the_file_survives() {
  // The arm that distinguishes a guard from a report. If the digest were checked
  // after the removals, this assertion on `path.exists()` is the only one that
  // would fail -- the error would arrive exactly the same.
  let fx = Fixture::new();
  let (path, p) = removal_plan(&fx, "doomed.md");
  let err = p.run(Mode::Apply, &|| MOVED.to_string()).unwrap_err();
  assert!(
    matches!(err, OrganizeError::TreeMoved { .. }),
    "a moved tree must refuse, got {err:?}"
  );
  assert!(
    path.exists(),
    "THE REFUSAL MUST PRECEDE THE IRREVERSIBLE STEP: the file is still here or the guard is a post-mortem"
  );
}

#[test]
fn the_refusal_names_the_difference() {
  let fx = Fixture::new();
  let (_, p) = removal_plan(&fx, "doomed.md");
  let text = p
    .run(Mode::Apply, &|| MOVED.to_string())
    .unwrap_err()
    .to_string();
  assert!(
    text.contains(PLANNED) && text.contains(MOVED),
    "AC-04.5 asks for the difference to be NAMED, not merely detected: {text}"
  );
  assert!(
    text.contains("re-run"),
    "a refusal over a race must say the remedy is to re-plan, or the operator has no next move: {text}"
  );
}

#[test]
fn a_plan_with_nothing_to_remove_does_not_consult_the_digest() {
  // A hydration-only run has no irreversible step, so there is nothing for the
  // guard to protect. Refusing it because a peer touched an unrelated file would
  // train operators to re-run until it passes, which is how a guard stops being
  // one -- and the criterion says "immediately before the irreversible step",
  // which is a step this plan does not have.
  let fx = Fixture::new();
  let project = fx.project();
  let p = plan(
    &project,
    &canon(),
    &intentfiles::realised_for_action("STEELTHREAD:ST0001\n\n").expect("manifest parses"),
    &ctx(),
    &TreeState::default(),
    PLANNED.to_string(),
  );
  assert!(!p.is_destructive(), "fixture must be hydration-only");
  // `Cell` rather than a plain `bool` because `apply` takes `&dyn Fn`, not
  // `FnMut` -- a digest function that could mutate its environment would be a
  // digest function that could disagree with itself between calls.
  let consulted = Cell::new(false);
  let report = p
    .run(Mode::Apply, &|| {
      consulted.set(true);
      MOVED.to_string()
    })
    .expect("a non-destructive plan applies regardless of the tree moving");
  assert!(
    !consulted.get(),
    "the digest must not even be COMPUTED when there is nothing irreversible to guard"
  );
  assert!(!report.hydrated.is_empty(), "and it must actually hydrate");
}

/// Issue I12e5221: a team estate writes its boards and its event log at each
/// `wb` verb, and the digest read every file of the walk, so `organize
/// --apply` was refused while the seats worked. It reads the files that a plan
/// decides from and acts on: a write to a board or to the event log leaves it,
/// and a write to a thread's realised file or to its record moves it.
#[test]
fn a_write_to_a_board_or_the_event_log_leaves_the_digest_and_a_write_to_a_thread_moves_it() {
  let fx = Fixture::new();
  fx.write_thread(&sample_thread("ST0001"));
  let project = fx.project();
  let canon = intentsvcs::ingest::read(&project).expect("canon reads");
  intentsvcs::views::write_all(&project, &canon, &ctx()).expect("write views");
  let observe = || intentsvcs::organize::observe(&project, &[]).expect("observes the tree");
  let (tree_before, before) = observe();

  fx.write_file("intent/whiteboard/cc/board.json", "{\"node\": \"cc\"}\n");
  fx.write_file("intent/.canon/events/2026/12/10/01M9G4B0ARD.json", "{}\n");
  let (tree_after, after_peers) = observe();
  assert_ne!(
    tree_after.digest_of_every_file(),
    tree_before.digest_of_every_file(),
    "the control: the walk must read the board and the event, or the next assertion proves nothing"
  );
  assert_eq!(
    after_peers, before,
    "a board and an event decide no plan, so a write to them must leave the digest"
  );

  fx.write_at(&project.info_view("ST0001"), "# a peer's render\n");
  let (_, after_view) = observe();
  assert_ne!(
    after_view, before,
    "a thread's realised file is one that a plan acts on"
  );

  let record = project.thread_json("ST0001");
  let text = fx.read_at(&record);
  fx.write_at(&record, &format!("{text}\n"));
  let (_, after_record) = observe();
  assert_ne!(after_record, after_view, "a thread's record decides a plan");
}
