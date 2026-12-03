//! **A WRITE REPLACES ONLY ITS OWN PROSE IN THE INDEX** (issue Ic29ed93).
//!
//! A verb that changed a record replaced the prose of every thread, package,
//! issue and board, from the snapshot its facade opened with, and a board verb
//! did the same. So a record that a peer changed after that open went back to
//! its older words, and a record that the peer filed left the index. The store
//! and the files stayed right, and `intent search` answered from the older
//! words with nothing said. Each such write also held the writer lock for the
//! whole replacement.
//!
//! **TWO FACADES ON ONE STORE, AS TWO PROCESSES HAVE.** The verb's facade opens
//! first, and the peer writes before the verb acts. Nothing waits and nothing
//! races, so an arm gives the same answer on every run.
//!
//! **AND A DOOR THAT REPLACES THE ESTATE INDEXES WHAT IT LEFT**, because no
//! later write fills an index that such a door left empty or behind the
//! records.

use crate::common::{Fixture, facade_ctx, issue, sample_issue, sample_thread};
use intentsvcs::facade::Facade;
use intentsvcs::id::{IdKind, IssueId};
use intentsvcs::model::WbItemKind;
use intentsvcs::prose::BOARD_OWNER;
use intentsvcs::store::Store;
use intentsvcs::sync::Scope;

/// A section's owner, as the index spells it.
type Owner = (String, String);

/// The owner of each section that holds `word` in the index on disk, read
/// through a handle of its own. A section that is there twice is listed twice.
fn owners_of(fx: &Fixture, word: &str) -> Vec<Owner> {
  let store = Store::open(&fx.project().db_path()).expect("open the store");
  let mut owners: Vec<Owner> = store
    .search(word)
    .expect("the index answers")
    .into_iter()
    .map(|s| (s.owner_type, s.owner_id))
    .collect();
  owners.sort();
  owners
}

fn owned(kind: IdKind, id: &str) -> Owner {
  (kind.row().to_string(), id.to_string())
}

fn by_issue(number: IssueId) -> Vec<Owner> {
  vec![owned(IdKind::Issue, &number.stored())]
}

fn by_board(node: &str) -> Vec<Owner> {
  vec![(BOARD_OWNER.to_string(), node.to_string())]
}

/// The owners of the sample thread's `quokka`: an attachment of the thread's
/// and a work package's body.
fn both_quokkas() -> Vec<Owner> {
  vec![
    owned(IdKind::Thread, "ST0001"),
    owned(IdKind::WorkPackage, "ST0001/03"),
  ]
}

/// Every row of the index as it is stored, its rowid first: a row deleted and
/// inserted again takes a new one.
fn rows(fx: &Fixture) -> Vec<(i64, String, String, String, i64, String)> {
  let conn = rusqlite::Connection::open(fx.project().db_path()).expect("open the store");
  let mut stmt = conn
    .prepare("SELECT rowid, owner_type, owner_id, file, seq, body FROM doc_sections ORDER BY rowid")
    .expect("prepare the read");
  stmt
    .query_map([], |row| {
      Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
      ))
    })
    .expect("read the index")
    .collect::<Result<_, _>>()
    .expect("read every row")
}

/// A thread, two nodes and two open issues, each issue with a word of its own:
/// the one the peer rewords, and the one the verb changes.
fn estate(fx: &Fixture) -> (IssueId, IssueId) {
  fx.write_thread(&sample_thread("ST0001"));
  let mut f = fx.facade_on_disk();
  for (node, name) in [("aa", "Node A"), ("bb", "Node B")] {
    f.wb_register(node, name, "worker").expect("register");
  }
  let mut filed = |title: &str, body: &str| {
    f.issue_add(title, None, None, body)
      .expect("the issue is filed")
  };
  (
    filed("the issue a peer rewords", "an echidna"),
    filed("the issue the verb changes", "a bilby"),
  )
}

/// What a peer writes after the verb's facade opened: other words for one
/// issue, an issue of its own, and an item on its own board. Returns the issue
/// it filed.
fn peer_writes(fx: &Fixture, reworded: IssueId) -> IssueId {
  let mut peer = fx.facade_on_disk();
  peer
    .issue_edit(reworded, Some("a bandicoot"), None, None)
    .expect("the peer rewords an issue");
  let filed = peer
    .issue_add("the issue a peer files", None, None, "a potoroo")
    .expect("the peer files an issue");
  peer
    .wb_add("bb", WbItemKind::Todo, "a dunnart")
    .expect("the peer's item");
  filed
}

/// The index answers as the peer left it: its newer words are found, each
/// once, and the older words are not.
fn the_peers_words_stand(fx: &Fixture, reworded: IssueId, filed: IssueId, when: &str) {
  assert_eq!(
    ["bandicoot", "echidna", "potoroo", "dunnart"].map(|word| owners_of(fx, word)),
    [
      by_issue(reworded),
      Vec::new(),
      by_issue(filed),
      by_board("bb")
    ],
    "{when}, the index holds the peer's words and not the ones they replaced"
  );
}

#[test]
fn an_issue_verb_leaves_the_prose_a_peer_wrote_after_it_opened() {
  let fx = Fixture::new();
  let (reworded, own) = estate(&fx);
  let mut f = fx.facade_on_disk();
  let filed = peer_writes(&fx, reworded);
  the_peers_words_stand(&fx, reworded, filed, "control: before the verb");
  let indexed = rows(&fx);

  f.issue_close(own).expect("the issue closes");

  the_peers_words_stand(&fx, reworded, filed, "after the close");
  assert_eq!(
    rows(&fx),
    indexed,
    "a close leaves the issue's sections as they were, so it writes no row of the index"
  );
}

#[test]
fn a_board_verb_leaves_the_prose_a_peer_wrote_after_it_opened() {
  let fx = Fixture::new();
  let (reworded, _) = estate(&fx);
  let mut f = fx.facade_on_disk();
  let filed = peer_writes(&fx, reworded);
  the_peers_words_stand(&fx, reworded, filed, "control: before the verb");

  f.wb_add("aa", WbItemKind::Todo, "a quoll")
    .expect("the verb's item");

  the_peers_words_stand(&fx, reworded, filed, "after the item");
  assert_eq!(
    owners_of(&fx, "quoll"),
    by_board("aa"),
    "control: the verb's own words are found"
  );
}

/// **A RECORD'S OLDER WORDS LEAVE WITH THE WRITE THAT REPLACED THEM**, also
/// where the words were a part that the write removed, or the whole record.
#[test]
fn what_a_write_replaced_or_removed_leaves_the_index_with_it() {
  let fx = Fixture::new();
  fx.write_issue(&sample_issue(7));
  let (_, own) = estate(&fx);
  let mut f = fx.facade_on_disk();

  f.issue_edit(own, Some("a quoll"), None, None)
    .expect("the issue is reworded");
  assert_eq!(
    (owners_of(&fx, "quoll"), owners_of(&fx, "bilby")),
    (by_issue(own), Vec::new()),
    "a reworded issue is found by its new words alone"
  );

  assert_eq!(owners_of(&fx, "quokka"), both_quokkas(), "control");
  let attachment = intentsvcs::address::parse("intent:///threads/ST0001/attachments/reference.md")
    .expect("an attachment's address");
  f.detach_attachment(&attachment).expect("the detach");
  assert_eq!(
    owners_of(&fx, "quokka"),
    [owned(IdKind::WorkPackage, "ST0001/03")],
    "a detached attachment's section goes, and the package that shares its word keeps its own"
  );

  assert_eq!(owners_of(&fx, "months"), by_issue(issue(7)), "control");
  let moved = f
    .issue_remint(issue(7))
    .expect("the ordinal issue is re-minted");
  assert_eq!(
    owners_of(&fx, "months"),
    by_issue(IssueId::parse(&moved.to).expect("the issue's new id")),
    "a re-minted issue is found at its new id alone"
  );
}

#[test]
fn an_upgraded_projects_prose_is_found_before_any_later_write() {
  let fx = Fixture::ordinal();
  fx.write_thread(&sample_thread("ST0001"));
  fx.write_issue(&sample_issue(7));
  fx.git_init();
  fx.git_commit_all();

  Facade::upgrade(&fx.project(), &facade_ctx()).expect("the upgrade");

  assert_eq!(
    ["quokka", "months"].map(|word| owners_of(&fx, word)),
    [both_quokkas(), by_issue(issue(7))],
    "the upgrade built the store, so it indexed the records it put there"
  );
}

#[test]
fn an_upgrade_keeps_a_boards_words_in_the_index() {
  let fx = Fixture::ordinal();
  fx.write_thread(&sample_thread("ST0001"));
  let mut f = fx.facade_on_disk();
  f.wb_register("aa", "Node A", "worker").expect("register");
  f.wb_add("aa", WbItemKind::Todo, "a quoll")
    .expect("the board's item");
  drop(f);
  fx.git_init();
  fx.git_commit_all();

  Facade::upgrade(&fx.project(), &facade_ctx()).expect("the upgrade");

  assert_eq!(
    ["quoll", "quokka"].map(|word| owners_of(&fx, word)),
    [by_board("aa"), both_quokkas()],
    "the upgrade indexed the boards the store holds beside its records"
  );
}

/// **THE STORE'S WORDS, WHERE THE STORE IS AHEAD OF THE FILE** (issue 0216): the
/// ingest keeps the record the store holds, so the index holds its words. A
/// project with no thread takes no second derivation from its attachments.
#[test]
fn an_ingest_in_a_project_with_no_thread_indexes_what_the_store_holds() {
  let fx = Fixture::new();
  let number = fx
    .facade_on_disk()
    .issue_add("an issue", None, None, "an echidna")
    .expect("the issue is filed");
  {
    let mut store = Store::open(&fx.project().db_path()).expect("open the store");
    let (threads, mut issues) = store.load_canon().expect("read the store");
    assert!(threads.is_empty(), "control: the project holds no thread");
    issues[0].body = "a bandicoot".to_string();
    store
      .rebuild(&threads, &issues)
      .expect("a write whose file has not landed");
  }

  fx.facade_on_disk()
    .ingest_from_disk(&Scope::All)
    .expect("the ingest");

  assert_eq!(
    ["bandicoot", "echidna"].map(|word| owners_of(&fx, word)),
    [by_issue(number), Vec::new()],
    "the index holds the words of the record the ingest kept"
  );
}
