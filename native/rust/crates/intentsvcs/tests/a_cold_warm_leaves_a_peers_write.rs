//! **0131: warming a cold store must not delete a record a peer wrote first.**
//!
//! Two `issues add` on a fresh project each found the store empty and each
//! warmed it from disk -- and the later warm's rebuild deleted every row,
//! including the peer's just-committed `0001`, whose file had not landed yet.
//! The number was free again, the create landed on it, and both writers were
//! told `created`. Measured: every cold run of paired rounds lost `0001`, and
//! no run on a store warmed first did.
//!
//! The race is inside one call, so this pins the invariant that closes it
//! rather than the interleaving: two handles on one on-disk store, as two
//! processes have, and a warm from a disk that does not carry the peer's write.

use crate::common::{Fixture, issue, sample_issue, sample_thread};
use intentsvcs::ingest;
use intentsvcs::store::Store;

#[test]
fn a_cold_warm_from_a_stale_disk_leaves_a_record_a_peer_wrote_first() {
  let fx = Fixture::new();
  let mut peer = Store::open(&fx.project().db_path()).expect("the peer's handle");
  let mut warmer = Store::open(&fx.project().db_path()).expect("the warmer's handle");

  peer
    .rebuild(&[], &[sample_issue(1)])
    .expect("the peer lands its first record");

  let warmed = warmer
    .warm_if_cold(&[], &[], &[], None, &|_, _, _, _| Vec::new())
    .expect("the warm runs against the stale disk canon, which holds nothing");

  let (_, issues) = warmer.load_canon().expect("read the store");
  assert_eq!(
    issues.iter().map(|i| i.number).collect::<Vec<_>>(),
    vec![issue(1)],
    "the warm deleted the record a peer wrote after the store was found empty"
  );
  assert_eq!(
    warmed, None,
    "a store holding a record is not cold, and the warm must say it did nothing"
  );
}

/// **THE WARM INDEXES WHAT IT PUTS IN** (issue Ic29ed93), in the transaction
/// that puts it there. The next open reads the store as warm and writes no
/// index, and a write indexes the records it changes alone, so nothing that
/// follows the warm would.
#[test]
fn a_cold_warm_indexes_the_records_it_puts_in_the_store() {
  let fx = Fixture::new();
  let project = fx.project();
  let threads = [sample_thread("ST0001")];
  let issues = [sample_issue(1)];
  let mut warmer = Store::open(&project.db_path()).expect("the warmer's handle");

  let warmed = warmer
    .warm_if_cold(
      &threads,
      &issues,
      &[],
      None,
      &|threads, issues, boards, declaration| {
        ingest::sections_of(&project, threads, issues, boards, declaration)
      },
    )
    .expect("the warm runs")
    .expect("a store holding nothing is cold");

  let mut given = ingest::record_sections(&project, &threads, &issues);
  assert_eq!(warmed, given, "the warm answers with what it indexed");
  given.sort_by(|a, b| (&a.file, a.seq).cmp(&(&b.file, b.seq)));
  let peer = Store::open(&project.db_path()).expect("the peer's handle");
  assert_eq!(
    peer.doc_sections().expect("read the index"),
    given,
    "the index holds the records' prose once the warm returns"
  );
}
