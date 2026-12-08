//! Issue I00da1a4: **A REFRESH WRITES ITS CHANGE IN PIECES, AND EACH PIECE
//! WHOLE.**
//!
//! Laksa's first search after `EXTRACTOR_VERSION` 7 read each of its code files
//! again and wrote them in three transactions, each over every file. Other
//! processes waited for the writer lock past the store's wait, and their board
//! writes were refused. A refresh now writes at most
//! `Store::INDEX_PIECE_FILES` files in one transaction.
//!
//! **NO TIMING ARM**, for the reason that
//! `a_write_waits_for_the_lock_rather_than_refusing` gives: a wait measured
//! here says more about the host's load than about the store. The arm reads
//! what each transaction leaves behind. A trigger refuses the symbols of one
//! file, as SQLite refuses a write, and that file sorts last, so its piece is
//! the last one.
//!
//! - Before the fix, the index rows of every file committed first and marked
//!   each file as read, and the refused symbols left every file with none. The
//!   next reconcile found nothing to read again, so the symbols stayed lost.
//! - After it, the pieces before the refused one land whole, the refused piece
//!   does not land at all, and the next reconcile reads it again.

use crate::common::Fixture;
use intentsvcs::facade::FacadeError;
use intentsvcs::store::Store;

/// The file whose symbol the trigger refuses. It sorts after every other file
/// under `src/`.
const REFUSED: &str = "src/zz_refused.rs";

fn store(fx: &Fixture) -> rusqlite::Connection {
  rusqlite::Connection::open(fx.project().db_path()).expect("open the store")
}

/// The paths that one query names, in its order.
fn paths(fx: &Fixture, sql: &str) -> Vec<String> {
  store(fx)
    .prepare(sql)
    .expect("prepare")
    .query_map([], |row| row.get(0))
    .expect("query")
    .collect::<Result<_, _>>()
    .expect("read")
}

/// The files under `src/` that the index marks as read by an extractor.
fn marked(fx: &Fixture) -> Vec<String> {
  paths(
    fx,
    "SELECT path FROM index_file WHERE path LIKE 'src/%' AND symbols_version IS NOT NULL
       ORDER BY path",
  )
}

/// The files under `src/` that hold symbols.
fn with_symbols(fx: &Fixture) -> Vec<String> {
  paths(
    fx,
    "SELECT DISTINCT path FROM symbols WHERE path LIKE 'src/%' ORDER BY path",
  )
}

#[test]
fn a_refused_piece_does_not_land_and_the_pieces_before_it_land_whole() {
  let fx = Fixture::new();
  // One file more than a piece carries, so the change needs two pieces.
  let files = Store::INDEX_PIECE_FILES.get() + 1;
  std::fs::create_dir_all(fx.root().join("src")).expect("src");
  for n in 1..files {
    std::fs::write(
      fx.root().join(format!("src/f{n:05}.rs")),
      format!("pub fn f{n}() {{}}\n"),
    )
    .expect("a source file");
  }
  std::fs::write(fx.root().join(REFUSED), "pub fn refused() {}\n").expect("the refused file");
  let mut f = fx.facade_on_disk();
  store(&fx)
    .execute_batch(
      "CREATE TRIGGER refuse_one BEFORE INSERT ON symbols WHEN NEW.name = 'refused'
         BEGIN SELECT RAISE(ABORT, 'the test refuses this symbol'); END;",
    )
    .expect("the trigger is created");

  let refused = f.index_refresh(None);

  assert!(
    matches!(refused, Err(FacadeError::Store(_))),
    "the refused symbol fails the refresh: {refused:?}"
  );
  let landed = marked(&fx);
  assert_eq!(
    landed,
    with_symbols(&fx),
    "a file is marked as read only where its symbols landed"
  );
  assert!(
    !landed.iter().any(|path| path == REFUSED),
    "the refused file is not marked as read: {landed:?}"
  );
  assert!(
    landed.len() >= files - Store::INDEX_PIECE_FILES.get(),
    "each piece before the refused one landed: {} of {files} files",
    landed.len()
  );

  store(&fx)
    .execute_batch("DROP TRIGGER refuse_one")
    .expect("the trigger is dropped");
  f.index_refresh(None)
    .expect("the next reconcile reads the refused piece again");

  assert_eq!(
    with_symbols(&fx).len(),
    files,
    "every file holds its symbols"
  );
  assert_eq!(marked(&fx), with_symbols(&fx));
}
