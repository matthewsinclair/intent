//! **AN ENTITY VERB WRITES ONLY THE FILES ITS OWN ACT CHANGED.**
//!
//! It rendered the whole model from the snapshot its facade opened with. So a
//! file that a peer wrote after that open went back to the older render: a
//! board, another thread's view, an index view. The verb then warned that an
//! edit to a generated file was gone, and nobody had made an edit. On the
//! command line the snapshot is as old as the command. In the explorer it is
//! as old as the open edit, because nothing catches up under one (issue 0520).
//!
//! **TWO FACADES ON ONE STORE, AS TWO PROCESSES HAVE.** The verb's facade opens
//! first, and the peer writes before the verb acts. Nothing waits and nothing
//! races, so an arm gives the same answer on every run.

use crate::common::{Fixture, changed, sample_thread, tree};
use intentsvcs::facade::{Facade, Note, Outcome};
use intentsvcs::id::IssueId;
use intentsvcs::model::WbItemKind;
use intentsvcs::sync::Scope;

/// The thread the peer moves.
const HELD: &str = "ST0001";
/// The thread a verb edits.
const EDITED: &str = "ST0002";

/// Two nodes, two realised threads and one open issue, every file on disk as
/// the store renders it. Returns the issue's id.
fn estate(fx: &Fixture) -> IssueId {
  fx.write_thread(&sample_thread(HELD));
  fx.write_thread(&sample_thread(EDITED));
  let mut f = fx.facade_on_disk();
  f.wb_register("aa", "Node A", "worker")
    .expect("register aa");
  f.wb_register("bb", "Node B", "worker")
    .expect("register bb");
  let number = f
    .issue_add("an open issue", None, Some("tester"), "its body")
    .expect("the issue is filed");
  f.sync_to_disk(&Scope::All).expect("render every file");
  number
}

/// Every path the outcome's overwrite warning names.
fn warned(outcome: &Outcome) -> Vec<String> {
  outcome
    .notes()
    .iter()
    .filter_map(|note| match note {
      Note::OverwroteForeignBytes(paths) => Some(paths.clone()),
      _ => None,
    })
    .flatten()
    .collect()
}

/// Run `verb` on a facade that opened before a peer's writes, and return every
/// file it changed that is not `subject`'s own, with every path its overwrite
/// warning names. The store's files and the verb's event are left out.
fn changed_beyond(
  fx: &Fixture,
  subject: &str,
  verb: impl FnOnce(&mut Facade) -> Outcome,
) -> (Vec<String>, Vec<String>) {
  let project = fx.project();
  let mut f = fx.facade_on_disk();
  let opened = tree(fx.root());

  let mut peer = fx.facade_on_disk();
  peer
    .wb_add("aa", WbItemKind::Todo, "added by the peer")
    .expect("the peer's item");
  peer
    .wb_ask("aa", "bb", "asked by the peer", None, false)
    .expect("the peer's message");
  peer
    .st_hold(HELD, "held by the peer")
    .expect("the peer's hold");
  let left = tree(fx.root());
  for path in [
    project.board_json("aa"),
    project.wb_board_view("aa"),
    project.wb_inbox_view("bb", "aa"),
    project.info_view(HELD),
    project.steel_threads_view(),
  ] {
    let rel = fx.rel(&path);
    assert_ne!(
      left.get(&rel),
      opened.get(&rel),
      "control: the peer's writes moved {rel}, so an older render of it can be told apart"
    );
  }

  let outcome = verb(&mut f);

  let aside = [project.cache_dir(), project.events_dir()].map(|dir| fx.rel(&dir));
  let (own, beyond): (Vec<String>, Vec<String>) = changed(&left, &tree(fx.root()))
    .into_iter()
    .filter(|path| !aside.iter().any(|dir| path.starts_with(dir.as_str())))
    .partition(|path| path.contains(subject));
  assert!(
    !own.is_empty(),
    "control: the verb wrote {subject}'s own files"
  );
  (beyond, warned(&outcome))
}

#[test]
fn an_issue_close_leaves_every_file_a_peer_wrote_after_it_opened() {
  let fx = Fixture::new();
  let number = estate(&fx);
  assert_eq!(
    changed_beyond(&fx, &number.stored(), |f| {
      f.issue_close(number).expect("the issue closes")
    }),
    (Vec::new(), Vec::new()),
    "the close changed only the issue's files, and warned of no lost edit"
  );
}

#[test]
fn a_thread_verb_leaves_every_file_a_peer_wrote_after_it_opened() {
  let fx = Fixture::new();
  estate(&fx);
  assert_eq!(
    changed_beyond(&fx, EDITED, |f| {
      f.ac_edit(
        EDITED,
        "AC-03.1",
        Some("reworded by the verb".to_string()),
        None,
      )
      .expect("the criterion is reworded")
    }),
    (Vec::new(), Vec::new()),
    "the edit changed only its own thread's files, and warned of no lost edit"
  );
}

/// **AN INDEX VIEW IS THE FILE TWO THREAD VERBS SHARE**, so each act changed
/// it, and leaving it out is not an answer. The later verb writes it as the
/// store holds both acts.
#[test]
fn two_thread_verbs_leave_the_index_views_as_the_store_renders_them() {
  let fx = Fixture::new();
  estate(&fx);
  let project = fx.project();
  let lists = || [project.steel_threads_view(), project.todo_view()].map(|view| fx.read_at(&view));

  let mut f = fx.facade_on_disk();
  fx.facade_on_disk()
    .st_hold(HELD, "held by the peer")
    .expect("the peer's hold");
  let peers = lists();
  let held = f
    .st_hold(EDITED, "held by the verb")
    .expect("the verb's hold");
  let verbs = lists();
  assert_ne!(
    verbs, peers,
    "control: the verb changed the index views too"
  );

  fx.facade_on_disk()
    .sync_to_disk(&Scope::All)
    .expect("render every file from the store");
  assert_eq!(
    (verbs, warned(&held)),
    (lists(), Vec::<String>::new()),
    "the index views hold both acts, as a sync renders them, and the verb warned of no lost edit"
  );
}
