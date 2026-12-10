//! AT-02.7 / AC-02.7: the store's schema stamp -- it is written, it is
//! checked, and it cannot be left behind when the DDL moves.
//!
//! **The defect this closes was found by dogfooding, not by reasoning** (dc,
//! 2026-08-15). `CREATE TABLE IF NOT EXISTS` makes applying the DDL to an
//! existing database a no-op, so a store written before a shape change opened
//! CLEANLY, handed back a connection, and failed later at whichever query first
//! named a column that was not there. The open path succeeded on a database it
//! could not read; the only thing standing between that and a wrong answer was
//! which verb the operator happened to run.
//!
//! Under D01 as reversed that is not a development nuisance. The store is
//! durable truth and the committed extract is what travels (D34), so a database
//! the tool half-understands is the one artefact that cannot be shrugged off.
//!
//! Three properties, and the third is the one that decays without a test:
//!
//! 1. A new store is stamped.
//! 2. A store this build does not speak is REFUSED AT OPEN, with a remedy that
//!    says what to do -- distinctly for "wrong version" and "no version".
//! 3. **`SCHEMA_VERSION` moves when `DDL` moves.** The stamp is hand-kept, and
//!    a hand-kept number beside a generated artefact is exactly the thing this
//!    estate keeps catching after the fact.

use intentsvcs::remedy::Remedy;
use intentsvcs::store::{DDL, SCHEMA_VERSION, Store, StoreError};
use rusqlite::Connection;

fn version_of(path: &std::path::Path) -> i32 {
  Connection::open(path)
    .expect("open")
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .expect("user_version is readable")
}

#[test]
fn a_new_store_is_stamped_with_this_builds_schema_version() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");

  let store = Store::open(&path).expect("a fresh store opens");
  drop(store);

  assert_eq!(
    version_of(&path),
    SCHEMA_VERSION,
    "a store this binary created carries this binary's schema version"
  );
}

#[test]
fn reopening_a_store_of_the_same_version_is_fine() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");

  drop(Store::open(&path).expect("first open"));
  drop(Store::open(&path).expect("reopening the same shape must not refuse"));

  assert_eq!(version_of(&path), SCHEMA_VERSION);
}

/// **The regression itself.** A database carrying tables and no stamp is what
/// every store written before today looks like, and dc's was one.
#[test]
fn an_unstamped_store_is_refused_at_open_not_at_the_first_query() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");

  // A pre-stamp store, built the way the old code did: DDL applied, nothing
  // recorded about what shape it is. The old `criteria` shape is used
  // deliberately -- this is the exact database that opened cleanly and then
  // failed on `no such column: state`.
  {
    let conn = Connection::open(&path).expect("create");
    conn
      .execute_batch(
        "CREATE TABLE threads (id TEXT PRIMARY KEY, title TEXT NOT NULL);
         CREATE TABLE criteria (
           thread_id TEXT NOT NULL, id TEXT NOT NULL, text TEXT NOT NULL,
           kind TEXT NOT NULL, scope TEXT NOT NULL, evidence TEXT, satisfied INTEGER
         );",
      )
      .expect("lay down a pre-stamp schema");
  }
  assert_eq!(version_of(&path), 0, "the fixture really is unstamped");

  let err = match Store::open(&path) {
    Ok(_) => panic!("an unstamped store must be refused, and it opened"),
    Err(e) => e,
  };
  assert!(
    matches!(err, StoreError::SchemaUnstamped { .. }),
    "got: {err:?} -- an unstamped store is its own case, not a version mismatch"
  );
  // The message an operator reads has to say what happened without them
  // knowing what a pragma is.
  assert!(
    err.to_string().contains("predates schema versioning"),
    "the message names the cause, got: {err}"
  );
  assert!(
    !err.remedy().is_empty(),
    "a refusal with no remedy is where the original defect ended up"
  );
}

/// A store from a FUTURE build is refused, and the remedy says which end to
/// move.
///
/// Only the newer direction is reachable through `open` today, and the reason
/// is worth stating because the first cut of this test got it wrong by
/// arithmetic: it walked `[SCHEMA_VERSION + 1, SCHEMA_VERSION - 1]`, and at
/// version 1 the second of those is **0, which is not an older version -- it is
/// the absence of one**. SQLite's `user_version` defaults to 0, so 0 can never
/// mean "schema zero"; it is permanently spoken for by the unstamped past. The
/// older-store direction becomes reachable at version 2 and is asserted below
/// against the error value directly until then.
#[test]
fn a_store_from_a_newer_build_is_refused_at_open() {
  let dir = tempfile::tempdir().expect("tempdir");
  let stamp = SCHEMA_VERSION + 1;
  let path = dir.path().join("newer.db");
  {
    let conn = Connection::open(&path).expect("create");
    conn
      .pragma_update(None, "user_version", stamp)
      .expect("stamp");
    conn.execute_batch(DDL).expect("apply");
  }

  let err = match Store::open(&path) {
    Ok(_) => panic!("a store stamped {stamp} must be refused, and it opened"),
    Err(e) => e,
  };
  let StoreError::SchemaMismatch {
    store,
    found,
    expected,
  } = err
  else {
    panic!("expected a version mismatch at stamp {stamp}, got: {err:?}");
  };
  assert_eq!((found, expected), (stamp, SCHEMA_VERSION));
  // **THE REFUSAL NAMES THE FILE IT IS ABOUT.** "the runtime store" leaves an
  // operator with two checkouts open guessing which one is being refused.
  assert_eq!(
    store,
    path.display().to_string(),
    "the refusal must name the database it refused"
  );
}

/// **THE TWO DOORS REFUSE A STORE ALIKE** (issue 0717, critic finding).
/// `Store::open` and `Store::open_read_only` each spelled the two schema
/// refusals out until both asked one `Refusal::error`, so a sentence changed at
/// one door could be left behind at the other. The read-only door is asked
/// first because it writes nothing.
#[test]
fn the_read_only_door_refuses_a_store_as_the_open_door_does() {
  let dir = tempfile::tempdir().expect("tempdir");
  let unstamped = dir.path().join("unstamped.db");
  Connection::open(&unstamped)
    .expect("create")
    .execute_batch("CREATE TABLE threads (id TEXT PRIMARY KEY, title TEXT NOT NULL);")
    .expect("lay down a pre-stamp table");
  let newer = dir.path().join("newer.db");
  {
    let conn = Connection::open(&newer).expect("create");
    conn
      .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
      .expect("stamp");
    conn.execute_batch(DDL).expect("apply");
  }
  let refusals = |path: &std::path::Path| {
    let read_only = Store::open_read_only(path)
      .err()
      .expect("the read-only door refuses it");
    let open = Store::open(path).err().expect("the open door refuses it");
    (
      (read_only.to_string(), read_only.remedy()),
      (open.to_string(), open.remedy()),
    )
  };

  let (read_only, open) = refusals(&unstamped);
  assert_eq!(read_only, open, "the doors refuse an unstamped store apart");
  let (read_only, open) = refusals(&newer);
  assert_eq!(read_only, open, "the doors refuse a newer store apart");
}

/// The two directions of a version mismatch read differently.
///
/// A refusal that does not say WHICH END is behind leaves the operator guessing
/// whether to move the tool or the data -- and when the store is ahead, only one
/// of those is even possible: there is no migrating a database backwards into a
/// binary that has never heard of its shape.
#[test]
fn the_mismatch_remedy_points_at_the_end_that_can_actually_move() {
  let ahead = StoreError::SchemaMismatch {
    store: "/tmp/a/intent.db".to_string(),
    found: SCHEMA_VERSION + 1,
    expected: SCHEMA_VERSION,
  }
  .remedy();
  let behind = StoreError::SchemaMismatch {
    store: "/tmp/a/intent.db".to_string(),
    found: SCHEMA_VERSION,
    expected: SCHEMA_VERSION + 1,
  }
  .remedy();

  assert!(
    ahead.contains("NEWER"),
    "a store ahead of the binary must say so: {ahead}"
  );
  assert!(
    !behind.contains("NEWER"),
    "a store behind the binary is the migration case, not the upgrade case: {behind}"
  );
  assert_ne!(
    ahead, behind,
    "the two directions need different actions and must not share a sentence"
  );
}

/// Issue I592f3cc: **a newer store's remedy also names an older copy that a
/// shell or a Claude session runs.** After `intent use dev`, a zsh that ran
/// brew's intent before the switch still ran it by its hashed path, and brew
/// refused the store that the dev build had moved on. The remedy said only
/// "upgrade intent", and the newer intent was already installed. So the remedy
/// names the command that lists each copy and the command that makes the shell
/// look up the path again, for zsh and for bash. A Claude session's intent MCP
/// server is the other holder of an older copy, and only a restart of the
/// session drops it, so the remedy says that too.
#[test]
fn a_newer_stores_remedy_names_an_older_copy_that_the_shell_runs() {
  let remedy = StoreError::SchemaMismatch {
    store: "/tmp/a/intent.db".to_string(),
    found: SCHEMA_VERSION + 1,
    expected: SCHEMA_VERSION,
  }
  .remedy();

  for step in [
    "upgrade intent",
    "the process that refused",
    "`whence -a intent` (zsh)",
    "`type -a intent` (bash)",
    "`rehash` (zsh)",
    "`hash -r` (bash)",
    "intent MCP server",
    "until the session restarts",
  ] {
    assert!(remedy.contains(step), "the remedy names {step}: {remedy}");
  }
}

/// **The stamp cannot be left behind.**
///
/// A hash of the DDL, pinned here beside the version it describes. Change the
/// schema and this fails; the fix is to bump `SCHEMA_VERSION` and re-pin, in the
/// same commit, which is the moment someone has to think about what an existing
/// database now needs.
///
/// The hash is NOT a version -- it cannot be ordered, so it cannot dispatch a
/// migration. It is only the tripwire that makes the orderable number honest.
/// Both are needed and neither substitutes for the other.
///
/// **It hashes what SQLite acts on, not the file.** The first cut hashed the
/// whole constant, and the first thing that touched the DDL afterwards was a
/// comment -- the openness declarations, which change no table, no column and
/// no constraint. That build demanded a version bump, and obeying it would have
/// refused every existing store to record a change SQLite never sees. A guard
/// that cries wolf on a comment is a guard someone re-pins without reading.
#[test]
fn the_schema_version_is_bumped_whenever_the_ddl_changes() {
  // Whole-line comments only. Stripping `--` wherever it appears would need a
  // SQL tokeniser to avoid eating one inside a string literal -- so instead the
  // assumption that there are none is CHECKED, and a future in-line comment
  // fails here rather than silently changing what this hash means.
  let mut schema = String::new();
  for line in DDL.lines() {
    let t = line.trim();
    if t.starts_with("--") || t.is_empty() {
      continue;
    }
    assert!(
      !t.contains("--"),
      "the DDL grew an in-line comment, so stripping whole lines no longer isolates \
       the schema: {t}"
    );
    schema.push_str(t);
    schema.push('\n');
  }
  assert!(
    schema.contains("CREATE TABLE IF NOT EXISTS threads ("),
    "the strip removed the schema itself"
  );

  // FNV-1a, written out rather than pulled in: the property wanted here is
  // "changes when the input changes", which needs no cryptographic strength
  // and should not add a dependency to the shipped crate to get.
  let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
  for byte in schema.as_bytes() {
    hash ^= u64::from(*byte);
    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
  }

  // 11 is the ladder learning its own rule: rung 10 was EDITED after a store
  // had run it, so two shapes were stamped 10 and the reader could not tell
  // them apart. A version is a claim about SHAPE -- changing what a rung
  // produces needs a NEW rung. The DDL itself did not move, which is why this
  // hash is unchanged and only the version is.
  //
  // 8 -> 9 -> 10 in one commit, both rungs on the same subject: prose whose
  // only home was a file. `issues.body` is the issue's authored body, which had
  // no column because it had no model field -- the migration read every v2
  // issue file and kept the frontmatter. `attachments` is the authored files
  // beside a thread that no typed document held, and it is the FIRST NEW TABLE
  // since this ladder began: a `CREATE` rather than an `ALTER`, which is the
  // easy rung, because an empty table is a correct representation of a store
  // that never had one and there is nothing to back-fill.
  //
  // 12 is `ingests`: whether the last load from canon finished. A second NEW
  // TABLE, and the same easy rung as `attachments` for the same reason -- an
  // empty table is a correct representation of a store with no load history,
  // and it is the ONLY correct one here. Back-filling a `succeeded` row would
  // assert a load nobody observed; back-filling a `refused` one would block
  // every upgraded project's egest at once. So the rung creates and stops, and
  // `Store::last_ingest` returning `None` carries "no evidence either way"
  // rather than either invented answer.
  // 17 is `threads.revision`, a per-record write counter. **It shipped named as
  // issue 0206's compare-and-swap token and it is not one** -- `rebuild` deletes
  // before it inserts, so the counter RESETS on every sync rather than rising,
  // and a CAS on it would fail open on the case it was built for. 0206's fix
  // compares content; see the DDL, and
  // `a_write_refuses_a_record_that_moved_under_it.rs` drives the reset. The
  // column is retained because dropping it costs another irreversible rung, and
  // nothing reads it. **This file is where the next person comes to find out
  // what a rung MEANT, which is why the stale claim was worth chasing here.** An
  // `ALTER TABLE ADD COLUMN` rather than a rebuild -- the one column-adding
  // rung that could take the cheap form, because its default is CONSTANT where
  // every earlier one defaulted to `strftime(...)` and SQLite refuses those.
  // Existing rows start at 0, which says this store has recorded no revisions
  // rather than claiming no writes happened.
  // 18 is `wps.status_legacy` (0100): the spelling v2 wrote for a work-package
  // status outside the vocabulary, carried beside the status it was read as, as
  // `scope_legacy` carries a scope. `ADD COLUMN` again, with a NULL default;
  // every existing row is NULL because no migrator carried one before.
  // 19 is `file_index`'s four index columns (ST0069 WP-18): `corpus`, `lang`,
  // `indexed_sha256` and `skipped_reason`, all nullable, so that one row per
  // in-scope path can say why the index does not hold a file rather than the
  // file being absent. A REBUILD and not four `ADD COLUMN`s -- the cheap form
  // was written first and `a_store_stamped_by_an_earlier_draft_of_a_rung...`
  // red it with `duplicate column name: corpus`, for the reason rung 15's note
  // gives; rungs 17 and 18 could take the cheap form only because rung 16
  // rebuilds the tables they alter, and nothing rebuilds `file_index` after
  // rung 3. Rows are carried with four NULLs; the table is DERIVED and could
  // have been dropped, but dropping it would make the next scan report every
  // file in the project as changed.
  // 20 gives those four columns back and creates `index_file` for them. One
  // writer per table, measured: `replace_file_index` deletes every row the sync
  // scan did not produce, so the first row a reconcile wrote for a source file
  // vanished on the next sync, and the two corpora are not nested either way.
  // Rung 19 is NOT edited -- a version is a claim about shape, so once a store
  // has run a rung, changing what it produces needs a new rung. A rebuild
  // rather than `DROP COLUMN` for the same fixture reason rung 19 gives, and
  // the new table starts empty because no reconcile has ever run.
  // 21 is `src_sections`, the source half of the search index: a new table, so
  // the easy rung -- an empty one is the correct and only representation of a
  // store that has never read a line of source.
  // 22 is `symbols` and its two indexes, the structural half. A new table, so
  // the easy rung; the indexes are part of the shape, so they are part of the
  // rung rather than something a later store would be missing quietly.
  // 23 is `embeddings`, the semantic tier's vectors: a new table, the easy
  // rung, and nothing writes it in this cut -- the tier is staged and its
  // chunker is a later package, so an empty table is the honest description of
  // every store that reaches this version.
  //
  // 24 is the coordination entities -- `wb_node`, `wb_item`, `wb_message` --
  // three new tables and the same easy rung, landing in the commit that also
  // writes their file form and registers the node roster, so no table declares
  // a carrier that is not there.
  // 25 is `wb_node.migrated_at` (0317): a rebuild of `wb_node` with the column
  // at its tail, so that no board write lands a render over a board that is
  // still hand-authored markdown.
  // 26 is FTS5 `secure-delete` on `doc_sections` and `src_sections` (0355): a
  // configuration row in each table's `%_config`, set by the rung and the
  // create arm rather than by the DDL, which is why this hash is unchanged. It
  // lets the scoped refresh door delete a file's sections without rebuilding
  // the whole index.
  //
  // 27 is `index_state` (0369): one row a reconcile stamps with the database
  // clock, so a search envelope can say how old its index is.
  //
  // 28 is the typed symbol index (ST0076 WP-01): `symbols` gains what a row IS
  // and where it sits, and `index_file` gains `symbols_version`, the extractor
  // version that wrote a file's symbols. Two rebuilds rather than `ADD COLUMN`,
  // for rung 25's reason, which this file's earlier-draft fixture enforces.
  //
  // 29 is level 3 (ST0076 WP-05, vc decision 25): `resolution`,
  // `resolution_dropped`, `resolved` and `resolved_file`, four new tables and
  // the easy rung, empty until a toolchain runs over the project.
  //
  // 30 is `edited_at` on `wb_item` and `wb_message` (0525), the stamp behind
  // the `(edited)` mark. Two rebuilds rather than `ADD COLUMN`, for rung 15's
  // reason, each re-creating its table's index; existing rows start null.
  //
  // 31 deletes the duplicated rows of `doc_sections` (0605), keeping one per
  // (owner_type, owner_id, file, seq), and re-derives its full-text index. Rows
  // go and the shape stays, so this hash is unchanged, as it was for rung 26.
  //
  // 32 is a message and its mark each in its own table (0612): `wb_message`
  // gains `mid`, the id a mark names across clones, and drops `state` and
  // `handled_at`, and `wb_mark` holds every mark. One rebuild, for rung 15's
  // reason, after a Rust step in the rung's transaction derives each existing
  // row's id, which SQLite cannot compute.
  //
  // 33 is `wb_message.archived_at` (0627), the sender's archive of a message
  // its recipient has handled, which takes it out of the inbox view. One
  // rebuild, for rung 15's reason, as rung 30 added `edited_at`; existing rows
  // start null, since nothing was archived before the rung.
  //
  // 34 is `wb_node.remit` and the new `wb_declaration` (ST0092 WP-03), the
  // remit a project gives a seat and the team its board declares. One rebuild
  // of `wb_node`, for rung 15's reason; existing rows start null, and a store
  // declares no team until `wb init` writes one.
  //
  // 35 is `wb_node.retired_at` and `retired_reason` (ST0092 WP-04), a node's
  // retirement from the roster, set or null together under a table CHECK. One
  // rebuild of `wb_node`, for the CHECK's sake; existing rows start null.
  //
  // 36 is git-style ids (ST0095 WP-06): `wps.seq` and `issues.number` become
  // TEXT in two rebuilds, and `threads.origin` and `project.canon_schema` are
  // added where absent; existing rows start null, every id in its stored form.
  //
  // 37 is realisation on the record (ST0096 WP-01): `threads.realised` and
  // `issues.realised`, added where absent by the rung's step, starting 0.
  //
  // 38 is the index's build state (ST4ef9a52): `index_state.built_at`, the
  // last whole-tree reconcile, and `index_file.unindexed_reason`, why a source
  // file named no symbols. Both are added where absent by the rung's step, and
  // both start NULL.
  //
  // 39 is where a symbol's name starts (issue I4cd6f0a): `symbols.name_line`
  // and `symbols.name_col`, added where absent by the rung's step, and NULL
  // until the next reconcile reads the file again.
  const PINNED_SCHEMA_HASH: u64 = 0x04d0_a0f8_ed9e_e496;
  const PINNED_FOR_VERSION: i32 = 40;

  assert_eq!(
    SCHEMA_VERSION, PINNED_FOR_VERSION,
    "SCHEMA_VERSION moved to {SCHEMA_VERSION}; re-pin PINNED_FOR_VERSION and PINNED_SCHEMA_HASH here \
     in the same commit, and write the migration that gets an existing store from \
     {PINNED_FOR_VERSION} to {SCHEMA_VERSION}"
  );
  assert_eq!(
    hash, PINNED_SCHEMA_HASH,
    "the DDL's SCHEMA changed and SCHEMA_VERSION did not (comments are excluded, so this is \
     a real table, column or constraint).\n\
     `CREATE TABLE IF NOT EXISTS` means an existing store will NOT pick this change up -- it will \
     open cleanly and fail at whichever query first names the new shape.\n\
     Bump SCHEMA_VERSION, re-pin PINNED_SCHEMA_HASH to {hash:#018x}, and ship the migration in the \
     same commit."
  );
}

/// **A STORE BUILT BY AN EARLIER LADDER OPENS AND READS -- the case a suite
/// that always starts fresh cannot see.**
///
/// Found by hv driving `intent st list` against this project's own store, not
/// by any test. Rung 10 was EDITED after that store had already run it: it
/// reached version 10 with an `attachments` table that had no `seq`, the rung
/// is version-gated so it can never run again, and `attachments_of` then
/// learned `ORDER BY seq`. Every read of the canon failed with
/// `no such column: seq`.
///
/// **Every other test here builds its store from the current `DDL`, so every
/// other test gets the current shape and passes.** The defect is reachable only
/// from a store that predates the change -- ours, and any real user's. This is
/// the only test in the file whose fixture is a store this binary did not
/// create, and that is the whole point of it.
///
/// **The rule the failure earned: a version number is a claim about SHAPE, so
/// once any store has run a rung, changing what that rung produces needs a NEW
/// rung.** The old rung's output is already stamped and unreachable.
/// **RUNG 33 CARRIES EVERY MESSAGE ACROSS AND ARCHIVES NONE** (issue 0627): a
/// store at 32 holds `wb_message` without `archived_at`, and the rebuild keeps
/// each row, its `mid` and its body, with the new column null, because nothing
/// was archived before the rung. Red at the base, whose DDL has no such column.
#[test]
fn rung_33_carries_every_message_and_archives_none() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");
  {
    let conn = Connection::open(&path).expect("create");
    conn.execute_batch(DDL).expect("apply the current DDL");
    conn
      .execute_batch(
        "DROP TABLE wb_message;
         CREATE TABLE wb_message (
           id INTEGER PRIMARY KEY,
           mid TEXT NOT NULL,
           sender TEXT NOT NULL,
           recipient TEXT NOT NULL,
           body TEXT NOT NULL,
           re TEXT,
           fyi INTEGER NOT NULL DEFAULT 0,
           recorded_at TEXT NOT NULL,
           authored_at TEXT,
           updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           edited_at TEXT
         );
         INSERT INTO wb_message (mid, sender, recipient, body, fyi, recorded_at)
           VALUES ('01K5Z00000000000000000QK01', 'cc', 'vc', 'the kestrel', 1,
                   '2026-10-23T12:00:00.000Z');",
      )
      .expect("lay down the shape at 32");
    conn.pragma_update(None, "user_version", 32).expect("stamp");
  }

  drop(Store::open(&path).expect("a store at 32 opens and is walked forward"));
  assert_eq!(
    version_of(&path),
    SCHEMA_VERSION,
    "walked all the way forward"
  );

  let conn = Connection::open(&path).expect("reopen");
  let row: (String, String, Option<String>) = conn
    .query_row(
      "SELECT mid, body, archived_at FROM wb_message WHERE sender = 'cc'",
      [],
      |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .expect("the message is carried, and the new column exists");
  assert_eq!(
    row,
    (
      "01K5Z00000000000000000QK01".to_string(),
      "the kestrel".to_string(),
      None
    )
  );
}

/// ST4ef9a52 AT-8d3b94c2.6: **RUNG 38 ADDS THE INDEX'S BUILD STATE AND CLAIMS
/// NONE.** A store at 37 holds `index_file` and `index_state` without the new
/// columns. The rung adds `unindexed_reason` and `built_at`, each NULL
/// on the rows already there, because no store before the rung recorded either
/// fact.
#[test]
fn rung_38_adds_the_index_build_state_and_claims_none() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");
  {
    let conn = Connection::open(&path).expect("create");
    conn.execute_batch(DDL).expect("apply the current DDL");
    conn
      .execute_batch(
        "DROP TABLE index_file;
         CREATE TABLE index_file (
           path TEXT PRIMARY KEY,
           corpus TEXT NOT NULL,
           lang TEXT,
           size INTEGER NOT NULL,
           mtime TEXT NOT NULL,
           indexed_sha256 TEXT,
           skipped_reason TEXT,
           created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           symbols_version INTEGER
         );
         INSERT INTO index_file (path, corpus, lang, size, mtime, symbols_version)
           VALUES ('bin/deploy', 'code', 'shell', 12, '2026-10-23T12:00:00.000Z', 4);
         DROP TABLE index_state;
         CREATE TABLE index_state (
           id INTEGER PRIMARY KEY CHECK (id = 1),
           reconciled_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         );
         INSERT INTO index_state (id) VALUES (1);",
      )
      .expect("lay down the shape at 37");
    conn.pragma_update(None, "user_version", 37).expect("stamp");
  }

  drop(Store::open(&path).expect("a store at 37 opens and is walked forward"));
  assert_eq!(
    version_of(&path),
    SCHEMA_VERSION,
    "walked all the way forward"
  );

  let conn = Connection::open(&path).expect("reopen");
  let reason: Option<String> = conn
    .query_row(
      "SELECT unindexed_reason FROM index_file WHERE path = 'bin/deploy'",
      [],
      |r| r.get(0),
    )
    .expect("the row is carried, and the new column exists");
  assert_eq!(reason, None);
  let built: Option<String> = conn
    .query_row("SELECT built_at FROM index_state WHERE id = 1", [], |r| {
      r.get(0)
    })
    .expect("the row is carried, and the new column exists");
  assert_eq!(
    built, None,
    "no store before the rung has a whole-tree reconcile on record"
  );
}

/// Issue I4cd6f0a: **RUNG 39 ADDS WHERE A SYMBOL'S NAME STARTS AND CLAIMS
/// NONE.** A store at 38 holds `symbols` without the two columns. The rung adds
/// `name_line` and `name_col`, each NULL on the rows already there, because no
/// extractor before version 8 recorded a column.
#[test]
fn rung_39_adds_where_a_name_starts_and_claims_none() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");
  {
    let conn = Connection::open(&path).expect("create");
    conn.execute_batch(DDL).expect("apply the current DDL");
    conn
      .execute_batch(
        "DROP TABLE symbols;
         CREATE TABLE symbols (
           path TEXT NOT NULL,
           lang TEXT NOT NULL,
           name TEXT NOT NULL,
           kind TEXT NOT NULL,
           start_line INTEGER NOT NULL,
           end_line INTEGER NOT NULL,
           created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           subkind TEXT NOT NULL DEFAULT '',
           container TEXT,
           container_kind TEXT,
           trait_name TEXT,
           arity INTEGER,
           arity_min INTEGER,
           qualifier TEXT,
           level INTEGER NOT NULL DEFAULT 1
         );
         INSERT INTO symbols (path, lang, name, kind, start_line, end_line)
           VALUES ('src/lib.rs', 'rust', 'cases', 'ref', 6, 6);",
      )
      .expect("lay down the shape at 38");
    conn.pragma_update(None, "user_version", 38).expect("stamp");
  }

  drop(Store::open(&path).expect("a store at 38 opens and is walked forward"));
  assert_eq!(
    version_of(&path),
    SCHEMA_VERSION,
    "walked all the way forward"
  );

  let conn = Connection::open(&path).expect("reopen");
  let place: (Option<i64>, Option<i64>) = conn
    .query_row(
      "SELECT name_line, name_col FROM symbols WHERE path = 'src/lib.rs'",
      [],
      |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .expect("the row is carried, and the new columns exist");
  assert_eq!(
    place,
    (None, None),
    "no row before the rung recorded where its name starts"
  );
}

/// Issue Ie56432d: **RUNG 40 ADDS THE LINES OF A FILE'S PARSE ERRORS AND
/// CLAIMS NONE.** A store at 39 holds `index_file` without the column. The
/// rung adds `error_lines`, NULL on the rows already there, and NULL says that
/// the whole file counts until extractor version 12 reads the file again.
#[test]
fn rung_40_adds_the_lines_of_a_files_parse_errors_and_claims_none() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");
  {
    let conn = Connection::open(&path).expect("create");
    conn.execute_batch(DDL).expect("apply the current DDL");
    conn
      .execute_batch(
        "DROP TABLE index_file;
         CREATE TABLE index_file (
           path TEXT PRIMARY KEY,
           corpus TEXT NOT NULL,
           lang TEXT,
           size INTEGER NOT NULL,
           mtime TEXT NOT NULL,
           indexed_sha256 TEXT,
           skipped_reason TEXT,
           created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           symbols_version INTEGER,
           unindexed_reason TEXT
         );
         INSERT INTO index_file (path, corpus, lang, size, mtime, unindexed_reason)
           VALUES ('bin/tool', 'code', 'shell', 9, '2026-12-10T00:00:00Z', 'parse-errors');",
      )
      .expect("lay down the shape at 39");
    conn.pragma_update(None, "user_version", 39).expect("stamp");
  }

  drop(Store::open(&path).expect("a store at 39 opens and is walked forward"));
  assert_eq!(
    version_of(&path),
    SCHEMA_VERSION,
    "walked all the way forward"
  );

  let conn = Connection::open(&path).expect("reopen");
  let lines: Option<String> = conn
    .query_row(
      "SELECT error_lines FROM index_file WHERE path = 'bin/tool'",
      [],
      |r| r.get(0),
    )
    .expect("the row is carried, and the new column exists");
  assert_eq!(
    lines, None,
    "no row before the rung recorded the lines of its errors"
  );
}

#[test]
fn a_store_stamped_by_an_earlier_draft_of_a_rung_is_walked_forward_not_refused() {
  let dir = tempfile::tempdir().expect("tempdir");
  let path = dir.path().join("intent.db");

  // Version 10 exactly as the earlier draft of rung 10 left it: `attachments`
  // with no `seq`, keyed on (thread_id, path). Written by hand because no
  // binary that still exists produces this shape. **And no `wb_message` or
  // `wb_mark`**: those arrive at rung 24 and change shape at rungs 30 and 32
  // (issue 0612), and rung 30 reads the shape rung 24 made, so a version-10
  // store holds neither and the ladder builds them as it does for a real one.
  {
    let conn = Connection::open(&path).expect("create");
    conn.execute_batch(DDL).expect("apply the current DDL");
    conn
      .execute_batch(
        "DROP TABLE wb_mark;
         DROP TABLE wb_message;
         DROP TABLE attachments;
         CREATE TABLE attachments (
           thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
           path TEXT NOT NULL,
           text TEXT NOT NULL,
           bytes INTEGER NOT NULL,
           sha256 TEXT NOT NULL,
           written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
           PRIMARY KEY (thread_id, path)
         );
         INSERT INTO threads (id, title, status, created, objective, context, body, preamble)
           VALUES ('ST0001', 't', 'wip', '2026-08-18', '', '', '', '');
         INSERT INTO attachments (thread_id, path, text, bytes, sha256)
           VALUES ('ST0001', 'reference.md', '# R\n', 4, 'deadbeef'),
                  ('ST0001', 'parity/cmd-st.md', '# s\n', 4, 'cafebabe');",
      )
      .expect("lay down the pre-seq shape");
    conn.pragma_update(None, "user_version", 10).expect("stamp");
  }

  let store = Store::open(&path).expect("a store from an earlier ladder must open, not refuse");
  drop(store);

  assert_eq!(
    version_of(&path),
    SCHEMA_VERSION,
    "and it is walked all the way forward"
  );

  let conn = Connection::open(&path).expect("reopen");
  let mut stmt = conn
    .prepare("SELECT seq, path FROM attachments WHERE thread_id = 'ST0001' ORDER BY seq")
    .expect("the column the reader needs now exists");
  let rows: Vec<(i64, String)> = stmt
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
    .expect("query")
    .collect::<Result<_, _>>()
    .expect("rows");

  // **Rows are CARRIED, not dropped.** This store's real counterpart happened
  // to hold none, and a rung that quietly relied on that would be correct once.
  assert_eq!(
    rows,
    vec![
      (0, "reference.md".to_string()),
      (1, "parity/cmd-st.md".to_string())
    ],
    "both rows survive, and `seq` is INSERTION order rather than path order -- \
     a store that already recorded an order keeps it instead of being re-sorted"
  );
}
