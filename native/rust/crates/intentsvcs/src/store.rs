//! The store (design.md D01 as reversed, 2026-08-15): a per-project SQLite DB
//! that is **the durable SSOT**, not an index of the files. `rm` of it is NOT
//! safe -- it costs whatever the committed extract does not carry -- and **DB
//! MIGRATIONS ARE NORMAL**, so there is no "rebuild instead of migrating" story
//! here to lean on.
//!
//! **[`Store::rebuild`] is the disk -> db sync direction and nothing else.** It
//! wipes threads, wps, criteria, tests and issues and reloads them from an
//! extract: the right operation for reconstituting a machine's DB from the
//! interchange form (D34), the wrong one for every other job, which is why the
//! write path stopped calling it. The event log is not in that set at all
//! (D15): append-only, nothing derives it, and hv ruled it a first-class
//! artefact with its own committed file form (`events.jsonl`), so "losable by
//! design" is struck.

use rusqlite::{Connection, params};
use serde_json::json;

use crate::event::Envelope;
use crate::model::{
  AcceptanceTest, BOARD_SCHEMA, Board, BoardRows, Criterion, ISSUE_SCHEMA, Issue, Legacy, Related,
  RowChange, THREAD_SCHEMA, Thread, WbHandled, WbItem, WbMessage, WbMessageState, WbNode, WbSent,
  WorkPackage, enum_str,
};
use crate::prose::{DocSection, ProseChange};
use crate::sync::FileEntry;

/// The DDL face. Applied verbatim on open; committed under `schema/ddl.sql`
/// by the faces machinery and drift-checked against this constant.
///
/// **EVERY LINE BELOW IS PUBLISHED, INCLUDING THE `--` COMMENTS.** `intent
/// schema ddl.sql` prints this constant into the caller's terminal, so a
/// comment in here is not a note to ourselves -- it is documentation shipped to
/// a stranger, and under D37 it must carry nothing of Intent's own project
/// management. The design rationale that used to live inside the string is
/// therefore in the `//` block below, which no generator lifts and no command
/// prints. When editing, the test is simple: **would this sentence help someone
/// who has never seen our repository?** If not, it belongs up here.
//
// WHY THE TIMESTAMPS ARE SHAPED THIS WAY (AC-02.8, D42), kept out of the face.
//
// **The column is named for what it can honestly record, never for uniformity
// across tables** (vc, ruling, 2026-08-15). `threads`, `issues` and
// `file_index` have durable row identity, so they are UPSERTED and their
// `created_at` fires exactly once while `updated_at` moves with each write.
// `related`, `wps`, `criteria` and `tests` are deleted and re-inserted with
// their parent -- a removed WP must vanish -- so a `created_at` there would
// record the latest write while carrying the name of the first, which is
// AC-02.8's remedy reintroducing AC-02.8's defect. They get `written_at`.
//
// **Milliseconds rather than seconds was MEASURED, not preferred.** At second
// resolution two writes in the same second carry identical stamps, which is
// what any script produces, and it was found by a MUTATION TEST rather than by
// reasoning: reverting `threads` to delete-and-reinsert should have moved
// `created_at`, the test asserting it did not still passed, and the reason was
// that both writes landed inside one second. A guard blind to the defect it
// names is worse than no guard -- and the same blindness is load-bearing in the
// product, because under D34 two machines MERGE their event logs and a merge
// orders records by a time nobody typed.
//
// **`written_at` is a scope call with a stated reversal, not a claim about the
// domain** (D39): `wps` and `criteria` do have stable ids, so if per-row
// durable history is wanted the upgrade is delete-missing + upsert-present, and
// `written_at` does not block it. What is not reversible is shipping a
// `created_at` on a table that re-stamps it.
//
// WHY THE DONE CUTOFF IS A COLUMN AND NOT A QUERY (WP-14, hv 2026-08-26), kept
// out of the face for the same reason.
//
// **Derived from the event log it could not cross a git clone.** D53 took the
// log out of the working tree, so a cutoff read back out of it was absent on a
// fresh clone -- every flushed thread reappeared in DONE (52 completed + 2
// cancelled, measured on this repo) and `doctor` called the committed
// `todo.md` hand-edited, permanently. Filing the cutoff as history is what put
// it on the wrong side of D53.
//
// **NOTHING READS A CUTOFF OUT OF THE LOG.** The migration rung that creates
// the table derives the value once and that is the last time it happens.
// `event::todo_watermark` was DELETED rather than left as a fallback: two homes
// for one value is the defect this keeps finding, not a safety net, and both
// answers look plausible at the call site.
//
// **NULL means never flushed, which v2 could not represent** -- it read the
// cutoff back out of the generated file, so an absent file had to fall back to
// a clock.
pub const DDL: &str = "\
-- Intent v3 runtime store (GENERATED FACE -- the master is
-- native/rust/crates/intentsvcs/src/store.rs; regenerate via INTENT_BLESS, never edit).
-- The durable source of truth for a project, not an index of its files.
-- Re-creatable from the committed extract as a CAPABILITY; migrations are
-- normal when the schema moves.
--
-- EVERY TABLE DECLARES HOW ITS DATA LEAVES. `-- openness: carried by <path>`
-- names the file form that holds it losslessly; `-- openness: DERIVED` states
-- why it needs none, and always says why; `-- openness: ON DEMAND <path>` names
-- a file form that is PRODUCED rather than projected, and says why it is not
-- kept in the tree. Absence of a declaration is never the answer -- a table
-- with no line is a table nobody has said how to get data out of, and
-- tests/openness.rs refuses one.
--
-- THE THIRD FORM IS NOT A LOOPHOLE FOR THE SECOND. DERIVED
-- means the data is reconstructible from something else that IS on disk, which
-- `event_log` is not -- it is the one table derived from nothing, so it can
-- never take that exemption however convenient it looks. ON DEMAND says the
-- opposite: the file form is real, lossless and standard, and the estate simply
-- does not keep a copy of it lying in the working tree. **Its evidence is
-- STRONGER than the second form's, not weaker**: `carried by` is proved by a
-- path existing, while ON DEMAND is proved by driving the exporter and watching
-- the bytes come out, which is the property hv's requirement actually asks for
-- -- that the data can LEAVE, not that a file is sitting there.
--
-- TWO KINDS OF TIME LIVE HERE AND THEY ARE NOT INTERCHANGEABLE. Every table
-- carries a record timestamp, written by the database as part of the write and
-- never passed in by a caller:
--
--   (a) A RECORD timestamp is a fact about THIS DATABASE -- when this store
--       wrote this row. It is per-machine, it is deliberately NOT carried in
--       the extract, and a rebuild correctly re-stamps it, because the row
--       genuinely was written then. `created_at` / `updated_at` / `written_at`.
--   (b) A DOMAIN date is a fact about the WORLD -- when a thread was created,
--       when an issue was raised. It is carried in the extract, it is NEVER
--       re-stamped, and it is what `st show` prints. `threads.created`,
--       `threads.completed`, `issues.created`.
--
-- A schema carrying a plausible `created` column is exactly how a table comes
-- to ship with no record time at all and nobody notices.
--
-- Tables with durable row identity are upserted and carry `created_at` +
-- `updated_at`. Tables whose rows are deleted and re-inserted with their parent
-- carry `written_at` -- when THIS VERSION of the row was written -- because a
-- `created_at` there would record the latest write under the name of the first.
--
-- Every stamp is millisecond resolution. At second resolution two writes in the
-- same second collide, and these stamps are what orders records when two
-- machines merge their event logs.
-- openness: carried by intent/.canon/st/<ID>.json
CREATE TABLE IF NOT EXISTS threads (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  slug TEXT,
  status TEXT NOT NULL,
  status_reason TEXT,
  created TEXT NOT NULL,
  completed TEXT,
  acceptance TEXT,
  objective TEXT NOT NULL,
  context TEXT NOT NULL,
  -- Every other authored section, verbatim and in authored order. Sections
  -- byte-identical to the template that created the file are not here: no
  -- author wrote them, and carrying them files scaffolding as authored prose.
  body TEXT NOT NULL DEFAULT '',
  -- Authored prose ABOVE the first heading, minus the `# ` title, STRIPPED.
  -- Its own column and not part of `body`: `body` renders below the objective,
  -- so a preamble carried there comes back in the wrong place -- bytes kept,
  -- position moved, which is harder to see than a drop.
  preamble TEXT NOT NULL DEFAULT '',
  -- The thread's fiat record, as serde JSON, or NULL. Present exactly when the
  -- thread reached `completed` through `st.fc` rather than `st.done`. LAST for
  -- the reason `tests.fiat` is last: a rung that recreates this table carries
  -- the older column list forward, and the new column is the one the SELECT
  -- must not name.
  fiat TEXT,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  -- A per-record write counter, bumped by the change door on every write. Its
  -- scope is the whole thread SUBTREE, not this row: `write_thread` deletes and
  -- re-inserts criteria, tests, related and wps, so every mutation to any of
  -- them passes through the bump below.
  --
  -- **THIS SHIPPED DESCRIBED AS ISSUE 0206's COMPARE-AND-SWAP TOKEN AND IT IS
  -- NOT ONE. CORRECTED HERE RATHER THAN REWRITTEN.** It is not monotonic across
  -- a sync: `rebuild` DELETEs every row before re-inserting it, so the upsert
  -- never hits a conflict, the clause below never fires, and the counter comes
  -- back at this DEFAULT. **It does not go up across a sync; it goes back to
  -- zero** -- measured, after the first version of this argument claimed a bump
  -- and the test's own non-vacuity control said `0 -> 0`.
  --
  -- A CAS on it would therefore FAIL OPEN on the case it was built for: a
  -- facade loaded at 0, a peer write taking the record to 1, a sync resetting
  -- it to 0, and the stale facade seeing `0 == 0` and writing straight over the
  -- peer. `Store::refuse_if_the_record_moved` compares CONTENT and carries the
  -- whole reasoning.
  --
  -- The argument this comment used to make against content -- that it is a
  -- HAND-MAINTAINED POPULATION which fails open for every column added after
  -- it -- was the reason to prefer a counter, and it was **wrong about the
  -- mechanism actually available**: `Thread` derives `PartialEq`, so the
  -- comparison enumerates no more than the counter does. The argument was
  -- sound against a hand-written field list, and nobody was proposing one.
  --
  -- **SO NOTHING READS THIS COLUMN, AND THAT IS SAID HERE RATHER THAN LEFT FOR
  -- THE NEXT READER TO DISCOVER** (vc, 2026-09-02). It is WRITTEN by the clause
  -- below and NAMED by `RECORD_WRITE_METADATA`, whose only use is to EXCLUDE it
  -- from `derived_dump`'s content comparison -- so its one consumer exists in
  -- order to ignore it. There is no `SELECT` of it in any crate. It is retained
  -- rather than dropped because removing a column costs an irreversible
  -- migration rung, which is a worse trade than a harmless counter; **silence
  -- here would send the next reader hunting for a consumer that does not
  -- exist.**
  revision INTEGER NOT NULL DEFAULT 0,
  -- The creation event a hashed id derives from; null on an ordinal. Last,
  -- where rung 36's ADD COLUMN puts it on a migrated store.
  origin TEXT,
  -- Whether the thread is realised on disk, 1 or 0. After origin, where
  -- rung 37's ADD COLUMN puts it.
  realised INTEGER NOT NULL DEFAULT 0
);
-- openness: carried by intent/.canon/st/<ID>.json
CREATE TABLE IF NOT EXISTS related (
  thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  id TEXT NOT NULL,
  note TEXT,
  written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (thread_id, seq)
);
-- Authored files under a thread that no typed document has a place for -- a
-- plan, a reference, a journal. Carried whole; nothing here is parsed.
-- `path` is relative to the THREAD's directory, which is why a file nested
-- under it needs no second table to hold it, and why it is the key.
-- `bytes` and `sha256` DESCRIBE `text` -- they are written by one constructor
-- and never set independently, so a stored hash cannot come to disagree with
-- the content it describes.
-- openness: carried by intent/.canon/records/<ID>/attachments/<PATH>.json
-- `seq` is the ORDER THE PRODUCER CHOSE, carried rather than re-derived. The
-- store gives back what it was given: a read that sorted by `path` would
-- reorder a thread whose attachments arrived any other way, and canon compared
-- against its own round trip would differ for a reason nothing in the data
-- explains. `path` is still unique, so it is a UNIQUE rather than the key.
CREATE TABLE IF NOT EXISTS attachments (
  thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  path TEXT NOT NULL,
  -- NULLABLE, and its absence is what OPAQUE means. An attachment carries text
  -- or it carries bytes, never both and never neither, which the CHECK below
  -- states so the table cannot hold a shape the model forbids.
  text TEXT,
  -- An opaque attachment's bytes. The store is the authoritative record, so
  -- these live HERE as well as in the committed extract's sidecar file -- a
  -- store that held only the hash could report divergence and never hydrate
  -- the file back.
  blob BLOB,
  bytes INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (thread_id, seq),
  UNIQUE (thread_id, path),
  -- **EXACTLY ONE, enforced by the database rather than by every writer.** The
  -- model's constructors already guarantee it, and the model is not the only
  -- thing that has ever written this table -- a migration rung is a writer too,
  -- and rung 11 exists because one of them produced a shape nobody checked.
  CHECK ((text IS NULL) <> (blob IS NULL))
);
-- openness: carried by intent/.canon/records/<ID>/wp/<WP>.json
-- `scope` is NULLABLE and `scope_legacy` sits beside it, exactly as `file` and
-- `legacy` do on `tests`. v2 read scope as free text and one work package in
-- the corpus carries `Medium-Large`, which sits BETWEEN two enum members: the
-- ratified carry policy forbids normalising it (a guess), blocking it (it is
-- in a CLOSED thread) and dropping it (loss), so it is carried as legacy and
-- the enum column holds nothing rather than a lie.
CREATE TABLE IF NOT EXISTS wps (
  thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
  -- The package's stored id, `04` or `c2e41a0b`, as TEXT so an all-digit id
  -- keeps its leading zero (rung 36).
  seq TEXT NOT NULL,
  title TEXT NOT NULL,
  scope TEXT,
  scope_legacy TEXT,
  status TEXT NOT NULL,
  status_reason TEXT,
  objective TEXT NOT NULL,
  body TEXT NOT NULL,
  -- As `threads.preamble`; 5 of the canary's 20 regions are work-package ones.
  preamble TEXT NOT NULL DEFAULT '',
  written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  -- The package's fiat record, as serde JSON, or NULL. Carries an
  -- `inherited_from` when it was written by a cascade from its thread.
  fiat TEXT,
  -- 0100: a status v2 recorded outside the vocabulary, carried verbatim beside
  -- the status it was read as -- `scope_legacy`'s carry, for `status`. Last
  -- because rung 18 appends it.
  status_legacy TEXT,
  -- The creation event a hashed id derives from; null on an ordinal.
  origin TEXT,
  PRIMARY KEY (thread_id, seq)
);
-- `state` is the whole recorded AC state as its serde JSON, replacing the
-- `scope`/`evidence`/`satisfied` trio. One column because the state is one
-- value: the trio could hold combinations the model has no meaning for (a
-- descoped row carrying `satisfied`), and a schema that can represent a
-- contradiction eventually stores one. Same treatment `legacy` already gets.
-- The discriminant stays queryable as `json_extract(state, '$.is')`.
-- openness: carried by intent/.canon/records/<ID>/ac/<LABEL>.json
CREATE TABLE IF NOT EXISTS criteria (
  thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
  id TEXT NOT NULL,
  text TEXT NOT NULL,
  kind TEXT NOT NULL,
  state TEXT NOT NULL,
  written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (thread_id, id)
);
-- openness: carried by intent/.canon/records/<ID>/at/<LABEL>.json
CREATE TABLE IF NOT EXISTS tests (
  thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
  id TEXT NOT NULL,
  kind TEXT NOT NULL,
  file TEXT,
  prose TEXT,
  covers TEXT NOT NULL,
  status TEXT NOT NULL,
  note TEXT,
  legacy TEXT,
  written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  -- The AT's fiat record, as serde JSON, or NULL. **LAST ON PURPOSE: `ALTER
  -- TABLE ... ADD COLUMN` appends, so a store migrated up rung 15 gets it here
  -- and a store created fresh from this DDL has to agree, or the two shapes
  -- differ by column order for the rest of their lives.**
  fiat TEXT,
  PRIMARY KEY (thread_id, id)
);
-- `created` is AUTHORED -- v2 users write it by hand in frontmatter, so it is a
-- fact about the world and stays, with a DB stamp beside it rather than
-- replaced by one.
-- `closed` is NULL on every issue converted from a v2 estate, and that is the
-- older format rather than a gap: its issue frontmatter carried six keys and a
-- closed date was not one of them. There is nothing to back-fill it from, and a
-- filesystem mtime is a fact about a file rather than about the world, so it
-- stays NULL. All-NULL here means converted data, never a reader that failed.
-- `reporter` is free text, and it is the one converted key that had no column
-- until the estate was measured. It is modelled rather than carried as legacy
-- because a name is not a value outside a vocabulary -- there is no enum for it
-- to sit between, so `scope_legacy`'s shape would buy nothing. An issue is a
-- report against a released version, which is what makes who filed it
-- load-bearing rather than incidental.
-- `body` is the issue's authored prose, carried whole and never parsed. It is
-- here rather than in a sibling `<nnnn>.md` because hv ruled that disk becomes
-- optional: prose whose only home is a file is destroyed by the first render,
-- which is the defect this column exists to close rather than a style choice
-- about where markdown lives.
-- openness: carried by intent/.canon/issues/<ID>.json
CREATE TABLE IF NOT EXISTS issues (
  -- The issue's stored id, `0703` or `I3f9a2c1d4e5f6a7b`, as TEXT so an
  -- all-digit id keeps its leading zero (rung 36).
  number TEXT PRIMARY KEY,
  slug TEXT NOT NULL,
  title TEXT NOT NULL,
  status TEXT NOT NULL,
  severity TEXT,
  created TEXT NOT NULL,
  closed TEXT,
  reporter TEXT,
  body TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  -- The creation event a hashed id derives from; null on an ordinal.
  origin TEXT,
  -- Whether the issue's view is realised on disk, 1 or 0.
  realised INTEGER NOT NULL DEFAULT 0
);
-- The sync engine's git-style index (data-model.md). DB-only and derived from
-- the working tree, not from canon, so `rebuild` does not touch it.
-- `findings` is a JSON array; `state` is clean | changed | unparsed.
-- openness: DERIVED -- rebuilt by re-scanning the working tree, and the files it
-- indexes are the user's own data, already readable without Intent.
-- `mtime` is the FILE's, read from the filesystem -- a fact about the file, not
-- about this row. `created_at` / `updated_at` are the row's own, and the two
-- answer different questions: a file untouched since last scan has a moving
-- `updated_at` and a still `mtime`.
--
-- **THIS TABLE HAS ONE WRITER AND THE SEARCH INDEX IS NOT IT.** It briefly
-- carried the index's four columns and they moved to `index_file` one rung
-- later: `replace_file_index` deletes every row the sync scan did not produce,
-- so a row the index had written for a source file disappeared on the next
-- sync -- and the two corpora are not nested either way, because the canon
-- corpus carries the rendered views and the extract that the index corpus
-- deliberately excludes. Neither writer can be given the other's delete rule,
-- so neither shares the other's table.
CREATE TABLE IF NOT EXISTS file_index (
  path TEXT PRIMARY KEY,
  size INTEGER NOT NULL,
  mtime TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  state TEXT NOT NULL,
  findings TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- The SEARCH INDEX's scope table: one row per in-scope path, skipped ones
-- included, so that a file the index does not hold is a ROW SAYING WHY rather
-- than an absence. That is the difference between `intent index status`
-- reporting a skip and a user finding out by not getting a hit.
--
-- The scope is the gitignore-aware repository, which is WIDER than the change
-- detector's corpus above and excludes things that one carries: the rendered
-- views and the canon extract are the store's prose seen twice, and indexing
-- them would return every entity hit beside its own rendering.
--
-- `corpus` is `canon`, `prose` or `code`, and a kind the map does not recognise
-- is `code` with no `lang` rather than absent: a file with no corpus is a file
-- no surface can report. `indexed_sha256` is the content this row was last
-- indexed AT -- NULL where the file has not been read, which includes every
-- skipped row, because nothing hashes a file a skip reason excludes.
-- `skipped_reason` is NULL for a file the index holds.
--
-- `unindexed_reason` says why the index names no
-- symbols, or not all of them, in a source file the last read parsed: NULL
-- for a whole parse and for a file with no source language.
--
-- `error_lines` holds the lines of the parse errors of a file whose reason is
-- `parse-errors`, as JSON ranges `[[first, last], ...]`, each line counted
-- from 1: each line outside them is read whole. NULL for every other file,
-- and for a file whose read placed no error at a line, which counts whole.
--
-- `size` and `mtime` are the FILE's, carried so the stat-then-hash policy can
-- compare them without a second table; `created_at` / `updated_at` are the
-- row's own.
-- openness: DERIVED -- rebuilt by re-walking the working tree, and the files it
-- indexes are the user's own data, already readable without Intent.
CREATE TABLE IF NOT EXISTS index_file (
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
  unindexed_reason TEXT,
  error_lines TEXT
);
-- Prose ingest (data-model.md): bodies stored VERBATIM, never modelled, and
-- FTS5-indexed to power `intent search`. One table, not an external-content
-- pair: the store is rebuilt wholesale from canon, so a shadow content table
-- plus triggers would add a drift hazard to buy nothing. UNINDEXED columns
-- carry the addressing; `heading` and `body` are the searchable surface.
-- openness: DERIVED -- a search index over prose that is already on disk in the
-- files it points at; every row is recomputed by re-reading them.
CREATE VIRTUAL TABLE IF NOT EXISTS doc_sections USING fts5 (
  owner_type UNINDEXED,
  owner_id UNINDEXED,
  file UNINDEXED,
  seq UNINDEXED,
  heading,
  level UNINDEXED,
  body,
  tokenize = 'porter unicode61'
);
-- The source half of the search index: code, one row per file at the lexical
-- tier. FTS5 like the prose table beside it, and with a DIFFERENT TOKENISER on
-- purpose: `unicode61` WITHOUT stemming, because stemming mangles identifiers,
-- while unicode61's default token characters already split `snake_case` into
-- its words, so a search for `disabled` finds `parse_disabled`. `CamelCase`
-- stays one token and is reached by a prefix search, which is why `name_parts`
-- exists as a column: the words inside a camel-cased name are searchable
-- because something puts them there.
--
-- `kind`, `name` and `name_parts` are empty for a whole-file row and are filled
-- by the structural tier, which has a grammar and can say what a span IS. An
-- empty column a later pass fills is honest; a guessed one is not.
--
-- `path` is UNINDEXED for the reason `doc_sections` keeps its addressing
-- unindexed: searching for a path is a different question from searching for
-- what is in a file, and one query must not quietly answer both.
-- openness: DERIVED -- recomputed by re-reading the files it points at, which
-- are the user's own and already on disk.
CREATE VIRTUAL TABLE IF NOT EXISTS src_sections USING fts5 (
  path UNINDEXED,
  seq UNINDEXED,
  start_line UNINDEXED,
  end_line UNINDEXED,
  kind UNINDEXED,
  name,
  name_parts,
  body,
  tokenize = 'unicode61'
);
-- The structural half of the search index: what each grammar's own tags query
-- named in a source file. One row per symbol, definitions and name-matched
-- references alike, told apart by `kind`.
--
-- **`kind` IS `def` OR `ref` AND THE SECOND IS A WEAKER CLAIM THAN IT LOOKS.**
-- A reference row says this identifier occurs here; nothing resolves it to the
-- definition it names, so no surface may render it as a call or a caller.
--
-- NOT an FTS5 table, and not for want of searching: the question this answers
-- is `does a thing with this name exist`, which is an equality on `name`, and
-- an inverted index over identifiers would answer a different question less
-- exactly. The lexical tier beside it is where a substring search belongs.
--
-- `lang` is the language whose grammar produced the row, which is not the same
-- fact as the path's language in `index_file`: this one says what actually
-- parsed it.
--
-- `name_line` and `name_col` say where the name starts, each from 1, the
-- column in characters (issue I4cd6f0a): two references on one line share a
-- span and differ here. Both are NULL on a row that an extractor before
-- version 8 wrote, until the next reconcile reads its file again.
-- openness: DERIVED -- recomputed by re-parsing the files it points at, which
-- are the user's own and already on disk.
CREATE TABLE IF NOT EXISTS symbols (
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
  level INTEGER NOT NULL DEFAULT 1,
  name_line INTEGER,
  name_col INTEGER
);
CREATE INDEX IF NOT EXISTS symbols_by_name ON symbols (name);
CREATE INDEX IF NOT EXISTS symbols_by_path ON symbols (path);
-- Level 3: each language's last resolution run, one row per language.
--
-- **`state` SAYS WHAT THE LAST RUN DID, AND THE COUNTS SAY WHAT THE STORE
-- HOLDS.** `state` is `current`, `missing` or `failed`, and `path`, `line` and
-- `detail` are the last run's failure, NULL after a run that stored. The
-- counts, `run` and `resolved_at` belong to the last run that stored, so a
-- failure writes its own record and nothing else: the rows an earlier run
-- resolved still answer, each checked against its file's hash.
--
-- `resolved_at` is written by the database clock in the statement that stores
-- a run, and is NULL until one has. `run` counts the runs that stored, and
-- each `resolved_file` row names the one that wrote it. `symbols_version` is
-- the extractor version whose written rows that run joined against, the name
-- `index_file` uses for the same fact: a build writing another version has
-- re-extracted them, so every resolved row of the language is stale.
-- openness: DERIVED -- recomputed by running the language's own toolchain
-- over the project's files, which are already on disk.
CREATE TABLE IF NOT EXISTS resolution (
  lang TEXT PRIMARY KEY,
  state TEXT NOT NULL,
  tool TEXT NOT NULL,
  path TEXT,
  line INTEGER,
  detail TEXT,
  resolved_at TEXT,
  run INTEGER NOT NULL DEFAULT 0,
  matched INTEGER NOT NULL DEFAULT 0,
  unmatched INTEGER NOT NULL DEFAULT 0,
  dropped INTEGER NOT NULL DEFAULT 0,
  ambiguous INTEGER NOT NULL DEFAULT 0,
  symbols_version INTEGER,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- The last stored run's `dropped` count, by reason: the core's reasons and
-- the ones the language's reader declares. The rows sum to
-- `resolution.dropped`, and a run that stores replaces them.
-- openness: DERIVED -- recomputed by running the language's own toolchain
-- over the project's files, which are already on disk.
CREATE TABLE IF NOT EXISTS resolution_dropped (
  lang TEXT NOT NULL,
  reason TEXT NOT NULL,
  count INTEGER NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (lang, reason)
);
-- Level 3's rows: a written reference and the definition a toolchain resolved
-- it to, one row per path, line, name and target.
--
-- **A SIDE TABLE AND NOT COLUMNS ON `symbols`**: `replace_symbols_for` deletes and re-inserts a file's rows at every
-- re-extract, so a column there would lose what a run resolved the moment the
-- index next read the file. A reconcile never deletes a row here.
--
-- **NO TIE-BREAK AT WRITE.** A key naming two targets holds both, and the
-- language's `ambiguous` count says how many keys did.
-- openness: DERIVED -- recomputed by running the language's own toolchain
-- over the project's files, which are already on disk.
CREATE TABLE IF NOT EXISTS resolved (
  path TEXT NOT NULL,
  line INTEGER NOT NULL,
  name TEXT NOT NULL,
  target TEXT NOT NULL,
  target_path TEXT,
  target_line INTEGER,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (path, line, name, target)
);
CREATE INDEX IF NOT EXISTS resolved_by_target ON resolved (target);
-- Level 3's staleness facts, once per file: the hash of the bytes the
-- toolchain read, the language, and the run that wrote the file's
-- rows. A file whose `index_file.indexed_sha256` no longer equals `sha256`
-- holds rows resolved against bytes that have moved, and `index status` names
-- it as stale.
-- openness: DERIVED -- recomputed by running the language's own toolchain
-- over the project's files, which are already on disk.
CREATE TABLE IF NOT EXISTS resolved_file (
  path TEXT PRIMARY KEY,
  lang TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  run INTEGER NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- When the search index was last reconciled. One row, id 1.
-- `reconciled_at` is written by the database clock in the statement that
-- records a reconcile; nothing reads a clock at render.
-- `built_at` is the last reconcile of the WHOLE tree,
-- by the same clock. A refresh of changed paths does not write it, so NULL
-- says that the index has never read the whole tree.
-- openness: DERIVED -- a fact about this store's own last reconcile.
CREATE TABLE IF NOT EXISTS index_state (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  reconciled_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  built_at TEXT
);
-- The semantic tier's vectors. One row per indexed unit per model.
--
-- **`model` IS PART OF THE KEY BECAUSE TWO MODELS' SPACES ARE UNRELATED.** A
-- cosine between vectors of different models is a number with no meaning, so a
-- reader selects one model and never mixes; the same chunk may carry a vector
-- from each model it has been through.
--
-- `dims` is stored beside the vector rather than inferred from its length so
-- that a truncated BLOB is a refusal rather than a shorter vector that still
-- scores.
--
-- **THE VECTOR IS A BLOB OF LITTLE-ENDIAN f32**, which is the format the
-- writer and reader in `store.rs` agree on and the only place it is stated.
-- Nothing in this build writes a row: the tier is staged and its chunker is a
-- later package, so an empty table is the honest description of every store.
-- openness: DERIVED -- recomputed by re-embedding the corpus it points at,
-- which is the user's own files.
CREATE TABLE IF NOT EXISTS embeddings (
  chunk_id TEXT NOT NULL,
  model TEXT NOT NULL,
  dims INTEGER NOT NULL,
  vector BLOB NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (chunk_id, model)
);
-- **THE DB STAMPS THE RECORD, AND THE APPLICATION NEVER SUPPLIES A TIME.**
-- `ts` carries a DEFAULT so the stamp is applied AS PART OF THE INSERT. A
-- caller that read a clock and then wrote the value would hold it across a
-- gap, so a retried, deferred or batched write would be stamped when it was
-- PREPARED rather than when it happened -- invisible by inspection. A DEFAULT
-- has no gap: the stamp and the write are one operation.
-- The column is still WRITABLE, and that is not a loophole: restoring the
-- committed extract must carry each envelope's ORIGINAL time, which is a
-- different act from recording that something just happened.
-- **`ts` IS THIS TABLE'S RECORD TIMESTAMP AND THERE IS DELIBERATELY NO SECOND
-- COLUMN.** Stated rather than left as an absence, because a missing
-- measurement must present as a refusal and never as a measurement of nothing:
-- an unexplained gap here reads as an oversight and gets re-audited. An event
-- row is append-only and immutable, so it has no `updated_at` to have: nothing
-- ever updates it, and a column recording an act that cannot happen is a guard
-- that passes vacuously.
-- **THE BACKUP LOG RECORDS ATTEMPTS, NOT SUCCESSES**, and that is the whole
-- reason it is a table rather than a directory listing.
--
-- A directory of snapshot files can only answer what EXISTS. It cannot tell
-- a schedule that has never run from one that runs and fails every time, and
-- those need different actions from a user. A row is written BEFORE the copy
-- is attempted and updated after, so a crashed or failed attempt leaves a row
-- saying so -- a backup that fails is not allowed to be indistinguishable from
-- a backup that was never due.
--
-- `taken_at` is the row's record timestamp under its own name: there is one
-- event here and it is the attempt, so `created_at` and a separate `taken_at`
-- would be two columns for one moment. It is what retention buckets on and
-- what staleness is measured from, and BOTH of those are computed in SQL --
-- the database compares its own stamp against its own `now` and returns a
-- verdict, so no time is ever handed to the application to hold.
-- openness: DERIVED -- an operations log about files on THIS machine's disk.
-- It describes nothing about the project, and the snapshots it points at are
-- plain SQLite databases that any tool can open without Intent.
CREATE TABLE IF NOT EXISTS snapshots (
  id INTEGER PRIMARY KEY,
  path TEXT,
  bytes INTEGER,
  outcome TEXT NOT NULL DEFAULT 'attempted',
  detail TEXT,
  taken_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- **WHETHER THE LAST LOAD FROM CANON FINISHED.**
--
-- A reader of this face needs it because the answer decides whether the store
-- can be projected back over the files: a store whose last load was refused may
-- be older than the canon beside it, and writing it out would overwrite
-- authored work the store never took.
--
-- A row is written BEFORE the load is attempted and updated after, which is the
-- `snapshots` shape and is here for the same reason plus a sharper one: the
-- refusal this exists to record is a SQLite failure INSIDE the rebuild
-- transaction, so anything written in that transaction rolls back with it. The
-- attempt row has to be committed before the rebuild opens, or the store
-- forgets it was ever asked.
--
-- An unfinished row therefore reads `attempted`, which is not `succeeded`, so a
-- crash mid-ingest fails the safe way without anything having to catch it.
-- openness: DERIVED -- an operations log about THIS machine's store, recording
-- whether the store is currently older than the canon beside it. It describes
-- nothing about the project: a clone's copy of the estate cannot inherit
-- another machine's load history, and would be wrong if it did.
CREATE TABLE IF NOT EXISTS ingests (
  id INTEGER PRIMARY KEY,
  outcome TEXT NOT NULL DEFAULT 'attempted',
  detail TEXT,
  started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- openness: carried by intent/.canon/events/<YYYY>/<MM>/<DD>/<ULID>.json -- one
-- committed file per event, written in the same write set as the act it records,
-- named by its id and never rewritten. Acts that describe one machine only, such
-- as heartbeats and restores, stay in this table. Ingest adds every file whose id
-- this table does not hold and deletes nothing. No verb writes the
-- single-file form, events.jsonl, as a file.
CREATE TABLE IF NOT EXISTS event_log (
  id TEXT PRIMARY KEY,
  ts TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  principal TEXT NOT NULL,
  project_id TEXT NOT NULL,
  op TEXT NOT NULL,
  subject_type TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  payload TEXT NOT NULL
);
-- PROJECT-LEVEL RECORDED STATE. A singleton -- `CHECK (id = 1)` -- because there
-- is one project per store and a table that could hold two would need a rule
-- about which one counts.
--
-- `todo_watermark` is the DONE cutoff: the instant of the last
-- `intent todo done --flush`/`--prune`. It is STATE rather than history, which
-- is why it is a column here and not a query over `event_log`. A flush
-- HAPPENING at T is an event and belongs in the log; the current cutoff BEING T
-- is a fact about the project now, so it is recorded here and travels with the
-- project's committed files rather than with its history.
--
-- NULL means never flushed.
--
-- `canon_schema` is the canon's format, spelled as the schema the project's
-- `project.json` carries. NULL is 3.4.0's format, as an absent file is. A load
-- carries it in from the file as it carries the cutoff, and every write reads
-- it here, so a canon recreated from this store recreates the file. Last,
-- where rung 36's ADD COLUMN puts it on a migrated store.
-- openness: carried by intent/.canon/project.json
CREATE TABLE IF NOT EXISTS project (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  todo_watermark TEXT,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  canon_schema TEXT
);
-- THE COORDINATION ENTITIES. One board per node.
--
-- **`recorded_at` CARRIES NO `DEFAULT` AND THAT IS THE REQUIREMENT, NOT AN
-- OMISSION.** With the database as truth and sync running both ways, a
-- disk-to-db resync that re-inserts rows would let `DEFAULT CURRENT_TIMESTAMP`
-- re-stamp them -- rewriting history silently and indistinguishably from a
-- correct value, which is the fabricated-stamp failure reintroduced by its own
-- fix. The SERVICE writes it once, at the write, and a sync in either direction
-- CARRIES it rather than re-deriving it.
--
-- `updated_at` is this store's own record stamp and is the opposite kind of
-- value: per-machine, omitted from the extract, correctly re-stamped by a
-- rebuild. The two live side by side deliberately; neither can do the other's
-- job.
--
-- `authored_at` is the stamp a migrated board's markdown CLAIMED, verbatim and
-- untrusted -- the one column in this store whose contents are known to include
-- invented values, kept as text and never read as a time.
--
-- `migrated_at` is when a node's board became the model's: stamped by `wb
-- migrate`, and by registering a node from its arguments, which has no
-- hand-authored board to carry. Null means the markdown on disk is still the
-- board, so every board write refuses until the node is migrated. It sits at
-- the tail, where the rung that added it rebuilds the table to put it.
--
-- `remit` is the remit this project set for the seat, and only that: a seat
-- with none shows its profile's default, read from the install.
--
-- `retired_at` and `retired_reason` are the node's retirement from the roster:
-- when, and why, set together by `wb retire` and cleared
-- together by `wb register`, which reinstates the same node. A retired node
-- keeps its board and every message.
-- openness: carried by intent/whiteboard/<node>/board.json
CREATE TABLE IF NOT EXISTS wb_node (
  moniker TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  role TEXT NOT NULL,
  session_id TEXT,
  heartbeat_at TEXT NOT NULL,
  status TEXT NOT NULL,
  focus TEXT NOT NULL,
  claims TEXT NOT NULL DEFAULT '[]',
  recorded_at TEXT NOT NULL,
  authored_at TEXT,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  migrated_at TEXT,
  remit TEXT,
  retired_at TEXT,
  retired_reason TEXT,
  CHECK ((retired_at IS NULL) = (retired_reason IS NULL))
);
-- The board's team declaration: one row, the base and layers
-- `wb init` applied, the mediator and the human seat they resolve to, and the
-- hash the roster README's last render recorded. A clone ingests the same team
-- from the canon file.
-- openness: carried by intent/whiteboard/declaration.json -- when declared, by
-- a_declared_team_round_trips_through_its_file
CREATE TABLE IF NOT EXISTS wb_declaration (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  base TEXT NOT NULL,
  layers TEXT NOT NULL DEFAULT '[]',
  mediator TEXT NOT NULL,
  human TEXT NOT NULL,
  readme_baseline TEXT,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
-- openness: carried by intent/whiteboard/<node>/board.json
CREATE TABLE IF NOT EXISTS wb_item (
  id INTEGER PRIMARY KEY,
  node TEXT NOT NULL,
  kind TEXT NOT NULL,
  seq INTEGER NOT NULL,
  text TEXT NOT NULL,
  state TEXT NOT NULL,
  archived_at TEXT,
  recorded_at TEXT NOT NULL,
  authored_at TEXT,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  edited_at TEXT
);
-- **`mid` IS THE MESSAGE'S ID AND THE ONE KEY ACROSS CLONES**: minted at the
-- send, carried in the sender's board, named by the recipient's mark. Every
-- order a message is read in is `mid` order, which is send order, so it is
-- the same in every clone; `id` is this store's row number and nothing else.
-- A message is the SENDER's: this table is the store's image of every board's
-- `sent`, and holds nothing the recipient writes. `archived_at` is the sender's
-- archive of a message its recipient has handled, which leaves the inbox view.
-- openness: carried by intent/whiteboard/<node>/board.json
CREATE TABLE IF NOT EXISTS wb_message (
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
  edited_at TEXT,
  archived_at TEXT
);
-- **EVERY MARK HAS ONE HOME, AND IT IS HERE**: the store's image of every
-- board's `handled`. A message is handled when a mark names its `mid`; a mark
-- whose message no board carries yet is the same row with an empty join, kept
-- and counted by nothing.
-- openness: carried by intent/whiteboard/<node>/board.json
CREATE TABLE IF NOT EXISTS wb_mark (
  mid TEXT PRIMARY KEY,
  sender TEXT NOT NULL,
  recipient TEXT NOT NULL,
  handled_at TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS wb_item_by_node ON wb_item (node, kind, seq);
CREATE UNIQUE INDEX IF NOT EXISTS wb_message_by_mid ON wb_message (mid);
CREATE INDEX IF NOT EXISTS wb_message_by_sender ON wb_message (sender, mid);
CREATE INDEX IF NOT EXISTS wb_message_by_recipient ON wb_message (recipient, mid);
CREATE INDEX IF NOT EXISTS wb_mark_by_recipient ON wb_mark (recipient, mid);
";

/// **The shape of [`DDL`], stamped into every store this binary creates**
/// (`PRAGMA user_version`). Bump it in the same commit as any DDL change --
/// `tests/store_schema_version.rs` fails if the DDL moves and this does not.
///
/// It exists because `CREATE TABLE IF NOT EXISTS` makes applying the DDL to an
/// existing database a NO-OP. Without a stamp, opening a store written by an
/// older binary SUCCEEDS, hands back a connection on the old shape, and defers
/// the failure to whichever query first names a column that is not there --
/// so the distance between "this is broken" and "you find out" is however long
/// it takes to run the right verb. Found by dc dogfooding on 2026-08-15, about
/// forty minutes after the criteria table changed shape underneath it:
///
/// ```text
/// error: could not read the committed canon
///   caused by: sqlite: no such column: state in SELECT id, text, kind, state FROM criteria ...
/// ```
///
/// **1 is the first stamped version, and the unstamped past is deliberately
/// not version 0 of anything.** Databases written before this stamp existed
/// carry `user_version = 0` and no record of which of the day's several shapes
/// they hold, so there is no state to migrate FROM. They are refused, by name,
/// rather than migrated on a guess -- see [`StoreError::SchemaUnstamped`].
pub const SCHEMA_VERSION: i32 = 40;

/// What opening a store does to it, decided once (issue 0717).
///
/// **ONE DECISION, TWO ASKERS.** `Store::init` acts on it, and
/// [`Store::opening_at`] answers with it without opening the store for write,
/// so a caller that must not change a store's schema asks this binary what it
/// would do instead of restating the rule. The commit gate's view-skew guard
/// kept a copy of it, comparing two SQLite headers, for want of this door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
  /// No store, or an empty one: opening makes it at [`SCHEMA_VERSION`].
  Create,
  /// A store at [`SCHEMA_VERSION`]: opening changes no shape.
  Open,
  /// An older store: opening migrates it from `from`, one way.
  Migrate { from: i32 },
  /// A store this build does not speak: refused, alike from every door.
  Refuse(Refusal),
}

/// Why a store is refused at open, whichever door opens it (issue 0717).
///
/// **ONE HOME FOR THE TWO SCHEMA REFUSALS.** `Store::init` and
/// [`Store::open_read_only`] each spelled both out before, so a change to one
/// door's sentence could leave the other's behind; each now asks
/// [`Refusal::error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
  /// Tables written before the stamp existed: their shape is not knowable.
  Unstamped,
  /// A newer store: no rung could help. The remedy is to move the tool forward,
  /// never the data back.
  Newer { found: i32 },
}

impl Refusal {
  /// The refusal of the store named `store`, as a person reads it.
  pub fn error(self, store: String) -> StoreError {
    match self {
      Self::Unstamped => StoreError::SchemaUnstamped { store },
      Self::Newer { found } => StoreError::SchemaMismatch {
        store,
        found,
        expected: SCHEMA_VERSION,
      },
    }
  }
}

impl Opening {
  /// The decision, from a store's stamp (`PRAGMA user_version`) and whether it
  /// holds any table. A fresh database has written nothing and loses nothing.
  pub fn decide(found: i32, has_tables: bool) -> Self {
    match found {
      0 if !has_tables => Self::Create,
      0 => Self::Refuse(Refusal::Unstamped),
      v if v == SCHEMA_VERSION => Self::Open,
      // An OLDER store is migrated, not refused: migrations are normal.
      v if v < SCHEMA_VERSION => Self::Migrate { from: v },
      found => Self::Refuse(Refusal::Newer { found }),
    }
  }

  /// The decision for the database behind `conn`, its stamp and its tables read
  /// through SQLite: the one reading [`Store::init`] and [`Store::opening_at`]
  /// both ask, so neither reads a stamp its own way.
  fn of(conn: &Connection) -> Result<Self, StoreError> {
    let found: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    Ok(Self::decide(found, Store::has_tables(conn)?))
  }

  /// Whether opening writes the store's shape: makes it, or migrates it.
  pub fn writes(self) -> bool {
    match self {
      Self::Create | Self::Migrate { .. } => true,
      Self::Open | Self::Refuse(_) => false,
    }
  }

  /// The word a machine reads for it.
  pub fn word(self) -> &'static str {
    match self {
      Self::Create => "create",
      Self::Open => "open",
      Self::Migrate { .. } => "migrate",
      Self::Refuse(Refusal::Unstamped) => "refuse-unstamped",
      Self::Refuse(Refusal::Newer { .. }) => "refuse-newer",
    }
  }
}

/// FTS5 `secure-delete` on both search tables: a `DELETE` takes the row's terms
/// out of the inverted index rather than writing a tombstone for them.
///
/// A configuration row in each table's `%_config`, not a change of shape, so
/// it is not in [`DDL`], which runs on every open: rung 26 sets it on an
/// existing store and the create arm of [`Store::init`] on a fresh one.
// Issue 0355: without it the scoped refresh door had to rebuild the whole index
// after each delete to clear the tombstones issue 0234 measured.
const FTS_SECURE_DELETE: &str =
  "INSERT INTO doc_sections(doc_sections, rank) VALUES('secure-delete', 1);
INSERT INTO src_sections(src_sections, rank) VALUES('secure-delete', 1);";

/// Rung 31: one `doc_sections` row per (owner_type, owner_id, file, seq), the
/// first written, and the full-text index re-derived from what remains (0605).
///
/// **`secure-delete` OFF ACROSS THE DELETE AND ON AGAIN AFTER THE `rebuild`**,
/// as `Store::write_doc_sections` does and for its reason (0420): on a store
/// that doubled eleven times the delete removes nearly every row, and under
/// `secure-delete` each one would rewrite the index pages that the `rebuild`
/// then discards. A store with no duplicate keeps every row, and the `rebuild`
/// re-derives the same index.
const DOC_SECTIONS_DEDUPE: &str =
  "INSERT INTO doc_sections(doc_sections, rank) VALUES('secure-delete', 0);
DELETE FROM doc_sections WHERE rowid NOT IN (
  SELECT min(rowid) FROM doc_sections GROUP BY owner_type, owner_id, file, seq
);
INSERT INTO doc_sections(doc_sections) VALUES('rebuild');
INSERT INTO doc_sections(doc_sections, rank) VALUES('secure-delete', 1);";

/// **The record-timestamp columns (AC-02.8, D42), named once.**
///
/// Every one is written by the database and never passed in by a caller. They
/// are a fact about THIS store rather than about the project, so they are
/// deliberately absent from the extract and correctly re-stamped by a rebuild.
///
/// Public and single-sourced because two readers need the same answer and a
/// hand-kept copy in either would rot: [`Store::derived_dump`] excludes them so
/// rebuild-identity compares modelled content, and `tests/record_timestamps.rs`
/// DISCOVERS the stamped columns from the DDL rather than listing them, so a
/// table added tomorrow is covered without anyone remembering to add it here.
pub const RECORD_TIMESTAMPS: &[&str] = &["created_at", "updated_at", "written_at", "taken_at"];

/// Per-machine write metadata that is NOT modelled content, and is not a
/// timestamp either.
///
/// **A SEPARATE LIST RATHER THAN A FOURTH ENTRY IN [`RECORD_TIMESTAMPS`], and
/// the reason is that the other list's NAME is load-bearing.** Two tests read
/// it as "the columns that are record timestamps" and assert a property that
/// only timestamps have -- `one_clock` checks each carries a `strftime`
/// DEFAULT. `revision` is an INTEGER counter with a constant default, so
/// adding it there would either break those tests or force them to special-case
/// a member, which is how a list stops meaning its own name.
///
/// The EXCLUSION reasoning is shared, and it is [`RECORD_TIMESTAMPS`]'s
/// verbatim: `derived_dump` answers "is the modelled CONTENT identical", and a
/// value that is re-stamped by the act of writing makes that property false by
/// construction. `revision` moves on every write through the change door,
/// including a write that changes nothing else. **A sync does not bump it, it
/// RESETS it** -- `rebuild` deletes before it inserts, so the conflict clause
/// never runs. Either way the value is not modelled content.
pub const RECORD_WRITE_METADATA: &[&str] = &["revision"];

/// **The migration ladder: one rung per version step, applied in order.**
///
/// `MIGRATIONS ARE NORMAL` had a stamp and a refusal and no ladder, which was
/// deliberate sequencing (refusing with a remedy is the invariant; migrating
/// is the convenience) and stopped being enough the moment the DDL actually
/// moved. A store at 1 opened by this binary is now MIGRATED rather than
/// refused.
///
/// **A rung can only ever start at 1.** SQLite defaults `user_version` to 0,
/// so 0 is permanently the ABSENCE of a version rather than schema zero: there
/// is no state to migrate FROM, and those stores stay refused by name. The
/// stamp bought the future, not the past.
///
/// Each rung is `(to_version, sql)` and runs in one transaction with the
/// version bump, so an interrupted migration leaves the old version and the
/// old shape rather than a half-migrated store claiming the new one.
const MIGRATIONS: &[(i32, &str)] = &[(
  2,
  // 1 -> 2: `event_log.ts` gains a DEFAULT so the DATABASE stamps the row at
  // INSERT (D42). SQLite cannot alter an existing column's default, so the
  // table is rebuilt -- and every existing row keeps its original `ts`,
  // because the stamps already recorded are history and re-stamping them
  // would move the whole log to the moment of the upgrade.
  "CREATE TABLE event_log_v2 (
     id TEXT PRIMARY KEY,
     ts TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
     principal TEXT NOT NULL,
     project_id TEXT NOT NULL,
     op TEXT NOT NULL,
     subject_type TEXT NOT NULL,
     subject_id TEXT NOT NULL,
     payload TEXT NOT NULL
   );
   INSERT INTO event_log_v2 (id, ts, principal, project_id, op, subject_type, subject_id, payload)
     SELECT id, ts, principal, project_id, op, subject_type, subject_id, payload FROM event_log;
   DROP TABLE event_log;
   ALTER TABLE event_log_v2 RENAME TO event_log;",
), (
  3,
  // 2 -> 3: every table gains its DB-written record timestamp (AC-02.8).
  //
  // Rebuilt rather than ALTERed, and not by preference: SQLite refuses
  // `ADD COLUMN` for a NOT NULL column whose default is non-constant, and
  // `strftime(...)` is non-constant by definition. The alternative -- a
  // nullable column -- would ship a record timestamp that is allowed to be
  // absent, which is the measurement-of-nothing this criterion exists to stop.
  //
  // **EXISTING ROWS TAKE THE MIGRATION'S OWN STAMP, AND THAT IS NOT THE
  // RE-STAMPING RUNG 2 REFUSED TO DO.** There the column already held recorded
  // history and rewriting it would have moved the whole log to the moment of
  // the upgrade. Here there is no prior value to destroy: the column did not
  // exist, so nothing was ever recorded, and the honest answer to "when did
  // this store write this row" is the rebuild that is writing it now.
  //
  // **`event_log` is rebuilt again here, for PRECISION** -- `%S` to `%f`. Its
  // stamps are carried through unchanged; only the DEFAULT that future rows
  // will take moves. See the DDL for why a second is not fine enough.
  "CREATE TABLE threads_v3 (
     id TEXT PRIMARY KEY,
     title TEXT NOT NULL,
     slug TEXT,
     status TEXT NOT NULL,
     status_reason TEXT,
     created TEXT NOT NULL,
     completed TEXT,
     acceptance TEXT,
     objective TEXT NOT NULL,
     context TEXT NOT NULL,
     created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
   );
   INSERT INTO threads_v3 (id, title, slug, status, status_reason, created, completed, acceptance, objective, context)
     SELECT id, title, slug, status, status_reason, created, completed, acceptance, objective, context FROM threads;
   DROP TABLE threads;
   ALTER TABLE threads_v3 RENAME TO threads;

   CREATE TABLE related_v3 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     seq INTEGER NOT NULL,
     id TEXT NOT NULL,
     note TEXT,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, seq)
   );
   INSERT INTO related_v3 (thread_id, seq, id, note)
     SELECT thread_id, seq, id, note FROM related;
   DROP TABLE related;
   ALTER TABLE related_v3 RENAME TO related;

   CREATE TABLE wps_v3 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     seq INTEGER NOT NULL,
     title TEXT NOT NULL,
     scope TEXT NOT NULL,
     status TEXT NOT NULL,
     status_reason TEXT,
     objective TEXT NOT NULL,
     body TEXT NOT NULL,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, seq)
   );
   INSERT INTO wps_v3 (thread_id, seq, title, scope, status, status_reason, objective, body)
     SELECT thread_id, seq, title, scope, status, status_reason, objective, body FROM wps;
   DROP TABLE wps;
   ALTER TABLE wps_v3 RENAME TO wps;

   CREATE TABLE criteria_v3 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     id TEXT NOT NULL,
     text TEXT NOT NULL,
     kind TEXT NOT NULL,
     state TEXT NOT NULL,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, id)
   );
   INSERT INTO criteria_v3 (thread_id, id, text, kind, state)
     SELECT thread_id, id, text, kind, state FROM criteria;
   DROP TABLE criteria;
   ALTER TABLE criteria_v3 RENAME TO criteria;

   CREATE TABLE tests_v3 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     id TEXT NOT NULL,
     kind TEXT NOT NULL,
     file TEXT,
     prose TEXT,
     covers TEXT NOT NULL,
     status TEXT NOT NULL,
     note TEXT,
     legacy TEXT,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, id)
   );
   INSERT INTO tests_v3 (thread_id, id, kind, file, prose, covers, status, note, legacy)
     SELECT thread_id, id, kind, file, prose, covers, status, note, legacy FROM tests;
   DROP TABLE tests;
   ALTER TABLE tests_v3 RENAME TO tests;

   CREATE TABLE issues_v3 (
     number INTEGER PRIMARY KEY,
     slug TEXT NOT NULL,
     title TEXT NOT NULL,
     status TEXT NOT NULL,
     severity TEXT,
     created TEXT NOT NULL,
     closed TEXT,
     created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
   );
   INSERT INTO issues_v3 (number, slug, title, status, severity, created, closed)
     SELECT number, slug, title, status, severity, created, closed FROM issues;
   DROP TABLE issues;
   ALTER TABLE issues_v3 RENAME TO issues;

   CREATE TABLE file_index_v3 (
     path TEXT PRIMARY KEY,
     size INTEGER NOT NULL,
     mtime TEXT NOT NULL,
     sha256 TEXT NOT NULL,
     state TEXT NOT NULL,
     findings TEXT NOT NULL,
     created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
   );
   INSERT INTO file_index_v3 (path, size, mtime, sha256, state, findings)
     SELECT path, size, mtime, sha256, state, findings FROM file_index;
   DROP TABLE file_index;
   ALTER TABLE file_index_v3 RENAME TO file_index;

   CREATE TABLE event_log_v3 (
     id TEXT PRIMARY KEY,
     ts TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     principal TEXT NOT NULL,
     project_id TEXT NOT NULL,
     op TEXT NOT NULL,
     subject_type TEXT NOT NULL,
     subject_id TEXT NOT NULL,
     payload TEXT NOT NULL
   );
   INSERT INTO event_log_v3 (id, ts, principal, project_id, op, subject_type, subject_id, payload)
     SELECT id, ts, principal, project_id, op, subject_type, subject_id, payload FROM event_log;
   DROP TABLE event_log;
   ALTER TABLE event_log_v3 RENAME TO event_log;",
), (
  4,
  // 3 -> 4: the backup log. A new table, so this is an ADD rather than a
  // rebuild -- nothing existing changes shape and no row moves.
  "CREATE TABLE IF NOT EXISTS snapshots (
     id INTEGER PRIMARY KEY,
     path TEXT,
     bytes INTEGER,
     outcome TEXT NOT NULL DEFAULT 'attempted',
     detail TEXT,
     taken_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
   );",
), (
  5,
  // 4 -> 5: `wps.scope` loses NOT NULL and `scope_legacy` arrives beside it,
  // for the marked-legacy carry form (vc's ruling, data-model.md).
  //
  // **A REBUILD rather than an ALTER, and only the first half needs one.**
  // Adding a nullable column is a legal `ALTER TABLE ADD COLUMN`; DROPPING a
  // NOT NULL is not expressible in SQLite at all, so the table is rebuilt and
  // both changes ride together rather than leaving the column constrained
  // against the model that no longer is.
  //
  // Every existing row keeps its scope. Nothing is re-derived and nothing is
  // guessed: a store built before this rung has no legacy scopes in it, so
  // `scope_legacy` is correctly NULL everywhere and the column arrives empty.
  "CREATE TABLE wps_v5 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     seq INTEGER NOT NULL,
     title TEXT NOT NULL,
     scope TEXT,
     scope_legacy TEXT,
     status TEXT NOT NULL,
     status_reason TEXT,
     objective TEXT NOT NULL,
     body TEXT NOT NULL,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, seq)
   );
   INSERT INTO wps_v5 (thread_id, seq, title, scope, status, status_reason, objective, body, written_at)
     SELECT thread_id, seq, title, scope, status, status_reason, objective, body, written_at FROM wps;
   DROP TABLE wps;
   ALTER TABLE wps_v5 RENAME TO wps;",
), (
  6,
  // 5 -> 6: `issues.reporter` arrives, for the one v2 issue key that had no
  // column (WP-10; 40 of 40 issues in this estate carry it).
  //
  // **An `ALTER` rather than a rebuild, and the difference is the constraint
  // rather than the change.** A nullable column with no default is the one
  // shape SQLite's `ADD COLUMN` accepts, so nothing is dropped, no row moves,
  // and no foreign key is momentarily dangling.
  //
  // Every existing row gets NULL, which is correct and not a gap to fill
  // later: a store built before this rung was built by a binary that never
  // read the field, so there is no reporter it could have known and declined
  // to record. The values arrive with the migration that reads them.
  "ALTER TABLE issues ADD COLUMN reporter TEXT;",
), (
  7,
  // 6 -> 7: `threads.body` -- every authored section that is not the objective
  // or the context, the same two-field shape D28 gave the work package.
  //
  // **An ALTER rather than a rebuild, and legally so**: SQLite refuses
  // `ADD COLUMN` for a NOT NULL column only when its default is non-constant,
  // and `''` is constant. Rung 5 rebuilt because it DROPPED a constraint;
  // nothing here changes shape.
  //
  // **Existing rows take `''` and that is the honest value, not a placeholder.**
  // A store at version 6 was written by an ingest that never read these
  // sections, so there is no prior content to preserve and no author's prose
  // being overwritten. The sections are re-read on the next ingest.
  "ALTER TABLE threads ADD COLUMN body TEXT NOT NULL DEFAULT '';",
), (
  8,
  // 7 -> 8: `preamble` on BOTH tables -- the region above the first heading,
  // which was not carried anywhere and was being reported as LOST-PROSE.
  //
  // **Two statements in one rung, because one field arrived at two levels.**
  // 15 of the canary's 20 regions are thread-level and 5 are work-package, so
  // shipping only the thread half would close 75% of a conservation hole and
  // leave the rest reporting as lost with no record of why.
  //
  // Same ALTER argument as rung 7: `''` is a constant default, so SQLite
  // permits it on a NOT NULL column, and nothing here changes shape.
  //
  // **APPENDED AT THE TAIL, and rung 7 is why that is written down twice.**
  // The walk runs this array in order; placed at the head, this would run
  // before rung 3 rebuilds `threads` by selecting the columns it knew about --
  // silently dropping the column just added, then stamping the new version over
  // a store with the old shape.
  "ALTER TABLE threads ADD COLUMN preamble TEXT NOT NULL DEFAULT '';
   ALTER TABLE wps ADD COLUMN preamble TEXT NOT NULL DEFAULT '';",
), (
  9,
  // 8 -> 9: `issues.body` -- the issue's authored prose, which had no home in
  // the model at all and lived only in the v2 files the migration reads.
  //
  // Same ALTER argument as rungs 7 and 8, and appended at the tail for rung
  // 8's reason: the walk runs this array in order, and a rung placed ahead of
  // rung 3's rebuild is dropped by it and then stamped over as though it had
  // landed.
  //
  // **`''` on every existing row is the honest value here for a sharper reason
  // than on rung 7.** A store at version 8 was written by a binary whose
  // `Issue` had no `body` field, so no ingest could have read one and no
  // author's prose is being overwritten. The content arrives when the estate
  // is re-read -- and on an already-migrated estate that means re-running the
  // v2 conversion, because the v3 canon written before this rung never carried
  // it either. That is a data question, not a schema one, and it is why the
  // migrator's carry is the same commit as this column.
  "ALTER TABLE issues ADD COLUMN body TEXT NOT NULL DEFAULT '';",
), (
  10,
  // 9 -> 10: `attachments` -- the authored files under a thread that no typed
  // document has a place for.
  //
  // **A CREATE rather than an ALTER, which is the first new table since the
  // ladder began, and it is the easy case**: an empty table is a correct
  // representation of a store that never read one, so there is nothing to
  // back-fill and no existing row to reshape.
  //
  // Appended at the tail for rung 8's reason -- the walk runs this array in
  // order, and anything placed ahead of rung 3's rebuild is silently dropped
  // by it and then stamped over as though it had landed.
  //
  // **`CREATE TABLE` here is NOT redundant with the `IF NOT EXISTS` in `DDL`,
  // and the difference is which stores each one reaches.** `DDL` runs on a
  // store being created; this runs on one that already exists and is being
  // walked forward. A store at version 9 has been through `DDL` once, at a
  // revision that did not contain this table.
  "CREATE TABLE IF NOT EXISTS attachments (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     seq INTEGER NOT NULL,
     path TEXT NOT NULL,
     text TEXT NOT NULL,
     bytes INTEGER NOT NULL,
     sha256 TEXT NOT NULL,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, seq),
     UNIQUE (thread_id, path)
   );",
), (
  11,
  // 10 -> 11: `attachments` gains `seq` -- and this rung exists because I
  // EDITED RUNG 10 AFTER A STORE HAD ALREADY RUN IT.
  //
  // **THE RULE, and it belongs here rather than in the commit that learned it:
  // a version number is a CLAIM ABOUT SHAPE, so once any store has run a rung,
  // changing what that rung PRODUCES requires a new rung and never an edit to
  // the old one.** The old rung's output is already stamped and permanently
  // unreachable -- version-gated so it cannot run again, and `CREATE TABLE IF
  // NOT EXISTS` would skip it even if it did. It is the ladder's form of not
  // rewriting published history.
  //
  // What actually happened: this project's own store ran rung 10 at a revision
  // before `seq` existed, reached 10, and kept a table with no `seq` column.
  // Then `attachments_of` learned `ORDER BY seq` and every read of the canon
  // failed with `no such column: seq` -- found by hv driving `st list` through
  // the CLI, not by any test.
  //
  // **AND NO TEST COULD HAVE FOUND IT, which is the part worth keeping.** Every
  // test starts from a fresh store, so every test gets the current `DDL` with
  // `seq` and passes. The defect is reachable only from a store that existed
  // BEFORE the change -- ours, and any real user's. A suite that always starts
  // fresh cannot see a migration defect at all.
  //
  // **A REBUILD, and it reads only the columns BOTH shapes have**, because two
  // different tables are stamped 10 and nothing in the store can tell them
  // apart. `seq` is synthesised from `rowid`, which is insertion order -- so a
  // store that already had the column keeps the order it recorded rather than
  // being silently re-sorted, and one that never had it gets the order its rows
  // arrived in. Rows are carried; the live store happened to hold none, and a
  // rung must not assume that.
  "CREATE TABLE attachments_v11 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     seq INTEGER NOT NULL,
     path TEXT NOT NULL,
     text TEXT NOT NULL,
     bytes INTEGER NOT NULL,
     sha256 TEXT NOT NULL,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, seq),
     UNIQUE (thread_id, path)
   );
   INSERT INTO attachments_v11 (thread_id, seq, path, text, bytes, sha256, written_at)
     SELECT thread_id,
            ROW_NUMBER() OVER (PARTITION BY thread_id ORDER BY rowid) - 1,
            path, text, bytes, sha256, written_at
       FROM attachments;
   DROP TABLE attachments;
   ALTER TABLE attachments_v11 RENAME TO attachments;",
),(
  12,
  // 11 -> 12: `ingests` arrives. Purely additive -- no existing table is read
  // or rewritten -- so the rung is the bare `CREATE`.
  //
  // **The rung is not redundant with the `IF NOT EXISTS` in [`DDL`], and this
  // is the trap [`SCHEMA_VERSION`]'s own doc names from the other side.** The
  // DDL apply after the ladder would indeed create the table; what it would not
  // do is move `user_version`, so an 11-stamped store would migrate on every
  // open forever, correct in shape and permanently unstamped. The rung exists
  // to carry the version, and the `CREATE` is here so the two never disagree
  // about which rung created what.
  //
  // **Existing stores arrive with the table EMPTY, and that is the right
  // starting state rather than a gap.** An empty history means nothing was
  // recorded, which is exactly true of every store written before this shipped
  // -- back-filling a `succeeded` row would be asserting a load nobody
  // observed, and back-filling a `refused` one would block the egest on every
  // upgraded project at once. `Store::last_ingest` returning `None` is the
  // honest answer and the egest guard reads it as "no evidence either way".
  "CREATE TABLE IF NOT EXISTS ingests (
     id INTEGER PRIMARY KEY,
     outcome TEXT NOT NULL DEFAULT 'attempted',
     detail TEXT,
     started_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
   );",
), (
  13,
  // 12 -> 13: `attachments.text` becomes NULLABLE and `blob` arrives, so an
  // OPAQUE attachment has somewhere to be (ST0057 AC-03.1). The CHECK is
  // AC-03.2 -- form follows content, both ways -- stated where the database
  // enforces it rather than where a writer promises it.
  //
  // **THE CRITERION IDS LIVE HERE, IN A RUST COMMENT, AND NOT IN THE `DDL`
  // STRING ABOVE.** `intent schema ddl.sql` PRINTS that string, so a `-- ...
  // (ST0057 AC-03.2)` inside it ships this project's own work tracking to every
  // consumer of the published contract. `no_pm_state_in_output` caught exactly
  // that, on this table, in this commit. The SQL comments say what the column
  // means; the reasoning about which row required it says so out here.
  //
  // **A REBUILD rather than two `ALTER`s, because SQLite cannot drop a NOT NULL
  // constraint in place.** `ADD COLUMN blob BLOB` alone would leave `text NOT
  // NULL` standing, and every opaque insert would then fail at the database
  // with a constraint error rather than being impossible to express -- which is
  // the failure that looks like a bug in the caller.
  //
  // **Rung 12 is ic's `ingests` table and this is 13, deliberately.** ic bumped
  // 11 -> 12 in the same working tree on the same afternoon; two rungs sharing
  // a number is precisely what rung 11's own note is about -- two shapes
  // stamped one version, and nothing in the store able to tell them apart.
  //
  // Every existing row is text by construction: `text NOT NULL` was the old
  // shape, so no row can carry bytes and none needs a `blob`. The CHECK is
  // therefore satisfied by the carried rows without inspecting them, and if it
  // were not the rung would fail LOUDLY at the constraint rather than quietly
  // dropping whatever offended it.
  "CREATE TABLE attachments_v13 (
     thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
     seq INTEGER NOT NULL,
     path TEXT NOT NULL,
     text TEXT,
     blob BLOB,
     bytes INTEGER NOT NULL,
     sha256 TEXT NOT NULL,
     written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
     PRIMARY KEY (thread_id, seq),
     UNIQUE (thread_id, path),
     CHECK ((text IS NULL) <> (blob IS NULL))
   );
   INSERT INTO attachments_v13 (thread_id, seq, path, text, blob, bytes, sha256, written_at)
     SELECT thread_id, seq, path, text, NULL, bytes, sha256, written_at
       FROM attachments;
   DROP TABLE attachments;
   ALTER TABLE attachments_v13 RENAME TO attachments;",
), (
  14,
  // 13 -> 14: the `project` singleton arrives, and it is an ADD -- nothing
  // existing changes shape and no row moves.
  //
  // **THE SEED IS THE WHOLE POINT OF THE RUNG AND IT RUNS EXACTLY ONCE.** An
  // existing store already holds its flush history, so the cutoff is derivable
  // from it right here -- and after this statement nothing derives a cutoff
  // from `event_log` ever again. The alternative, leaving the read in place as
  // a fallback, is two homes for one value.
  //
  // **A STORE WITH NO FLUSHES STILL GETS ITS ROW, CARRYING NULL.** `MAX` over
  // an empty set is NULL and an aggregate with no GROUP BY still returns one
  // row, so the singleton exists either way -- and NULL is the correct reading
  // of a project that has never flushed, not a gap to paper over.
  //
  // The fraction is dropped to match what the cutoff is compared against: the
  // log stamps milliseconds, `Thread.completed` is a date, and a cutoff is a
  // value people read and retype.
  //
  // **BOTH STATEMENTS ARE REPLAY-SAFE, AND THAT IS A REQUIREMENT OF THE LADDER
  // RATHER THAN CAUTION.** A store can carry the CURRENT DDL and still be
  // stamped at an older version -- that is exactly the fixture
  // `a_store_stamped_by_an_earlier_draft_of_a_rung_is_walked_forward_not_refused`
  // builds -- so this rung meets a `project` table that the DDL already
  // created. A bare `CREATE TABLE` refused with `table project already exists`
  // and the whole walk-forward failed on it. `OR IGNORE` guards the row for the
  // same reason: the singleton may already be there, and a rung that cannot be
  // replayed is a rung that strands every store that took a partial ladder.
  "CREATE TABLE IF NOT EXISTS project (
     id INTEGER PRIMARY KEY CHECK (id = 1),
     todo_watermark TEXT,
     updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
   );
   INSERT OR IGNORE INTO project (id, todo_watermark)
     SELECT 1, substr(MAX(ts), 1, 19) || 'Z' FROM event_log WHERE op = 'todo.flush';",
  ),
  (
    15,
    // 14 -> 15: ST0066. `tests` gains a home for the AT's fiat record.
    //
    // **A COLUMN RATHER THAN ZERO DDL, AND THE RULING'S PREMISE IS WHY THE
    // DIFFERENCE IS EASY TO MISS.** hv's 2026-08-28 ruling records that ATs
    // cost zero DDL, measured on `tests.status` being unconstrained TEXT with
    // no CHECK -- correct, and it is a measurement about the STATUS VALUE.
    // `fiat` is a separate FIELD, forced there because `AtStatus` derives
    // `Copy` and async-graphql `Enum` and so cannot carry a payload the way
    // `AcState::Fiat` does. A criterion's record rides inside `criteria.state`;
    // an AT's had nowhere to live.
    //
    // **A REBUILD RATHER THAN AN `ALTER TABLE ADD COLUMN`, AND THE TEST THAT
    // FORCED IT IS THE ONE WORTH READING.** The obvious form is
    // `ALTER TABLE tests ADD COLUMN fiat TEXT`, it is additive and nullable, and
    // it would have been the FIRST rung on this ladder that is not a rebuild.
    // `a_store_stamped_by_an_earlier_draft_of_a_rung_is_walked_forward_not_refused`
    // reds it with `duplicate column name: fiat`, because that fixture builds
    // its store from the CURRENT `DDL` -- which already carries the column --
    // and then stamps an older version onto it. Every sibling rung survives that
    // fixture by recreating the table outright rather than depending on what the
    // old one had.
    //
    // **The load-bearing detail is that the `SELECT` never names `fiat`.** That
    // is what makes one statement correct against both worlds: a real store at
    // 14 has no such column to carry, and the test's store has one whose
    // contents are irrelevant because nothing has been able to write it yet.
    // `written_at` is not carried for the same reason its siblings do not carry
    // it -- a record timestamp is per-machine and re-stamped by a rebuild by
    // design.
    "CREATE TABLE tests_v15 (
       thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
       id TEXT NOT NULL,
       kind TEXT NOT NULL,
       file TEXT,
       prose TEXT,
       covers TEXT NOT NULL,
       status TEXT NOT NULL,
       note TEXT,
       legacy TEXT,
       written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       fiat TEXT,
       PRIMARY KEY (thread_id, id)
     );
     INSERT INTO tests_v15 (thread_id, id, kind, file, prose, covers, status, note, legacy)
       SELECT thread_id, id, kind, file, prose, covers, status, note, legacy FROM tests;
     DROP TABLE tests;
     ALTER TABLE tests_v15 RENAME TO tests;",
  ),
  (
    16,
    // 15 -> 16: ST0066 again, for the ST and WP kinds. `threads` and `wps` each
    // gain a home for a fiat record.
    //
    // **TWO TABLES IN ONE RUNG BECAUSE IT IS ONE RULING.** hv's D1 declared
    // `st.fc` and `wp.fc` together, from the same from-states as their `done`
    // siblings and landing on the same states. Splitting them across two rungs
    // would let a store exist at a version where a thread can be fiat-closed and
    // its cascade has nowhere to land -- a half-applied ruling, reachable only
    // by interrupting a migration, and the ladder is one-way so it would stay
    // there.
    //
    // **REBUILDS RATHER THAN `ALTER TABLE ADD COLUMN`, for the reason rung 15
    // records**: `a_store_stamped_by_an_earlier_draft_of_a_rung_is_walked_forward_not_refused`
    // builds its store from the CURRENT `DDL`, which already carries both
    // columns, then stamps an older version onto it -- so an `ADD COLUMN` reds
    // with `duplicate column name: fiat`. Neither `SELECT` names `fiat`, which
    // is what makes one statement correct against both worlds: a real store at
    // 15 has no such column, and the test's store has one whose contents are
    // irrelevant because nothing has been able to write it yet.
    //
    // `created_at` and `updated_at` ARE carried on `threads`, unlike `written_at`
    // on the child tables. They are entity dates rather than record stamps: when
    // this thread was created is a fact about the thread, and re-stamping it to
    // the moment of a migration would silently rewrite the age of every thread
    // in the estate.
    "CREATE TABLE threads_v16 (
       id TEXT PRIMARY KEY,
       title TEXT NOT NULL,
       slug TEXT,
       status TEXT NOT NULL,
       status_reason TEXT,
       created TEXT NOT NULL,
       completed TEXT,
       acceptance TEXT,
       objective TEXT NOT NULL,
       context TEXT NOT NULL,
       body TEXT NOT NULL DEFAULT '',
       preamble TEXT NOT NULL DEFAULT '',
       fiat TEXT,
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     INSERT INTO threads_v16 (id, title, slug, status, status_reason, created, completed, acceptance, objective, context, body, preamble, created_at, updated_at)
       SELECT id, title, slug, status, status_reason, created, completed, acceptance, objective, context, body, preamble, created_at, updated_at FROM threads;
     DROP TABLE threads;
     ALTER TABLE threads_v16 RENAME TO threads;
     CREATE TABLE wps_v16 (
       thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
       seq INTEGER NOT NULL,
       title TEXT NOT NULL,
       scope TEXT,
       scope_legacy TEXT,
       status TEXT NOT NULL,
       status_reason TEXT,
       objective TEXT NOT NULL,
       body TEXT NOT NULL,
       preamble TEXT NOT NULL DEFAULT '',
       written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       fiat TEXT,
       PRIMARY KEY (thread_id, seq)
     );
     INSERT INTO wps_v16 (thread_id, seq, title, scope, scope_legacy, status, status_reason, objective, body, preamble)
       SELECT thread_id, seq, title, scope, scope_legacy, status, status_reason, objective, body, preamble FROM wps;
     DROP TABLE wps;
     ALTER TABLE wps_v16 RENAME TO wps;",
  ),
  (
    17,
    // 16 -> 17: `threads.revision`, a per-record write counter. It shipped
    // named as issue 0206's compare-and-swap token; see the DDL for why it is
    // not one -- it is not monotonic across a sync -- and what replaced it. The
    // RUNG is unaffected either way: the column is still there and still counts
    // writes between rebuilds.
    //
    // **NO TABLE REBUILD, because the default is CONSTANT.** Every rung above
    // that added a column rebuilt its table, and the reason was always the
    // same: SQLite refuses `ADD COLUMN` with a non-constant default, and those
    // columns defaulted to `strftime(...)`. `0` is constant, so the cheap form
    // is available here and the rebuild would be ceremony -- which matters
    // beyond tidiness, since a rebuild carries a column list that the NEXT
    // rung's author has to remember not to name.
    //
    // **EXISTING ROWS START AT 0 AND THAT LOSES NOTHING.** The column did not
    // exist, so no write has ever been counted; 0 is the honest statement that
    // this store has recorded no revisions rather than a claim that no writes
    // happened. The first write through the change door takes every row it
    // touches to 1.
    "ALTER TABLE threads ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;",
  ),
  (
    18,
    // 17 -> 18: `wps.status_legacy` (0100), the spelling v2 wrote for a
    // work-package status outside the vocabulary. The migrator defaulted it to
    // `not-started` and kept nothing of what v2 said, while `scope_legacy`
    // beside it carried the same class of value verbatim.
    //
    // No table rebuild: NULL is a constant default, as rung 17's `0` is.
    // Existing rows arrive NULL, which is true of every store written before
    // this -- none holds a carried status, because no migrator carried one.
    "ALTER TABLE wps ADD COLUMN status_legacy TEXT;",
  ),
  (
    19,
    // 18 -> 19: `file_index` gains the search index's four columns (ST0069
    // WP-18). See the DDL for what each NULL means; the short form is that the
    // five columns above them are the change detector's, over the canon corpus
    // `sync::scan` walks, and these four are the index's, over the repository.
    //
    // **A REBUILD RATHER THAN FOUR `ADD COLUMN`s, FOR RUNG 15's REASON AND NOT
    // BY PREFERENCE.** The cheap form was written first and
    // `a_store_stamped_by_an_earlier_draft_of_a_rung_is_walked_forward_not_
    // refused` red it with `duplicate column name: corpus`: that fixture builds
    // its store from the CURRENT `DDL`, which already carries the columns, and
    // stamps an older version onto it. Rungs 17 and 18 take the cheap form only
    // because rung 16 rebuilds the two tables they alter, which puts those
    // tables back to their pre-17 shape inside the same walk; `file_index` was
    // last rebuilt at rung 3, so nothing does that for it.
    //
    // **The load-bearing detail is that the `SELECT` never names the four.** A
    // real store at 18 has no such columns to carry, and the fixture's store
    // has them holding nothing, because nothing has been able to write them.
    //
    // **EVERY CARRIED ROW ARRIVES WITH FOUR NULLS AND THAT IS THE TRUE
    // DESCRIPTION OF IT.** This table is DERIVED, so dropping it outright was
    // available and loses nothing durable -- and it would make the next scan
    // report every file in the project as changed. Carrying the rows keeps the
    // change detector's answer about what moved, and the index fills its own
    // columns on its first reconcile rather than inheriting a guess from here.
    "CREATE TABLE file_index_v19 (
       path TEXT PRIMARY KEY,
       size INTEGER NOT NULL,
       mtime TEXT NOT NULL,
       sha256 TEXT NOT NULL,
       state TEXT NOT NULL,
       findings TEXT NOT NULL,
       corpus TEXT,
       lang TEXT,
       indexed_sha256 TEXT,
       skipped_reason TEXT,
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     INSERT INTO file_index_v19 (path, size, mtime, sha256, state, findings)
       SELECT path, size, mtime, sha256, state, findings FROM file_index;
     DROP TABLE file_index;
     ALTER TABLE file_index_v19 RENAME TO file_index;",
  ),
  (
    20,
    // 19 -> 20: the index gets its own table and gives back the four columns
    // rung 19 put on `file_index`.
    //
    // **ONE WRITER PER TABLE, MEASURED RATHER THAN PREFERRED.**
    // `replace_file_index` deletes every row the sync scan did not produce, so
    // the first row a reconcile wrote for a source file vanished on the next
    // sync. The two corpora are not nested either way -- the canon corpus
    // carries the rendered views and the extract, which the index corpus
    // deliberately excludes -- so neither writer can be handed the other's
    // delete rule, and the NOT NULL columns made it worse: an index row for a
    // source file would have had to supply a `sha256` for a file the cap says
    // not to read, and a `state` from a vocabulary that is about canon ingest.
    //
    // **RUNG 19 IS NOT EDITED, AND THAT IS THE LADDER'S OWN RULE.** A version
    // is a claim about SHAPE, so once a store has run a rung, changing what it
    // produces needs a NEW rung; 19 shipped, so 20 undoes it in the open.
    //
    // A rebuild rather than `DROP COLUMN`, for the reason rung 19 gives about
    // the fixture that stamps an old version onto the current DDL -- there the
    // columns are already gone, and `DROP COLUMN` would fail on a table that
    // never had them. The `SELECT` names only what survives.
    //
    // The new table starts EMPTY and that is correct: no reconcile has ever
    // run, so there is nothing to carry, and an empty index is the honest
    // description of a store that has never built one.
    "CREATE TABLE IF NOT EXISTS index_file (
       path TEXT PRIMARY KEY,
       corpus TEXT NOT NULL,
       lang TEXT,
       size INTEGER NOT NULL,
       mtime TEXT NOT NULL,
       indexed_sha256 TEXT,
       skipped_reason TEXT,
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     CREATE TABLE file_index_v20 (
       path TEXT PRIMARY KEY,
       size INTEGER NOT NULL,
       mtime TEXT NOT NULL,
       sha256 TEXT NOT NULL,
       state TEXT NOT NULL,
       findings TEXT NOT NULL,
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     INSERT INTO file_index_v20 (path, size, mtime, sha256, state, findings)
       SELECT path, size, mtime, sha256, state, findings FROM file_index;
     DROP TABLE file_index;
     ALTER TABLE file_index_v20 RENAME TO file_index;",
  ),
  (
    21,
    // 20 -> 21: the source half of the search index, `src_sections`.
    //
    // A new table, which is the easy rung for the reason rung 12's note gives:
    // an empty table is a correct representation of a store that has never
    // indexed a line of source, and it is the only correct one. There is
    // nothing to back-fill, because nothing has ever read a source file.
    //
    // **THE STATEMENT IS REPEATED FROM THE DDL RATHER THAN SHARED, which the
    // ladder's shape requires**: a rung is a claim about the shape at a
    // VERSION, so a rung that read the current DDL would silently change what
    // it did the next time the DDL moved.
    "CREATE VIRTUAL TABLE IF NOT EXISTS src_sections USING fts5 (
       path UNINDEXED,
       seq UNINDEXED,
       start_line UNINDEXED,
       end_line UNINDEXED,
       kind UNINDEXED,
       name,
       name_parts,
       body,
       tokenize = 'unicode61'
     );",
  ),
  (
    22,
    // 21 -> 22: `symbols`, the structural half of the search index.
    //
    // A new table and its two indexes, which is the easy rung for rung 12's
    // reason: an empty table is the correct and only representation of a store
    // that has never parsed a source file.
    //
    // **THE INDEXES ARE PART OF THE SHAPE AND SO THEY ARE PART OF THE RUNG.**
    // A store that reached this version without them would answer the same
    // questions by scanning, correctly and slowly, and nothing would say why.
    "CREATE TABLE IF NOT EXISTS symbols (
       path TEXT NOT NULL,
       lang TEXT NOT NULL,
       name TEXT NOT NULL,
       kind TEXT NOT NULL,
       start_line INTEGER NOT NULL,
       end_line INTEGER NOT NULL,
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     CREATE INDEX IF NOT EXISTS symbols_by_name ON symbols (name);
     CREATE INDEX IF NOT EXISTS symbols_by_path ON symbols (path);",
  ),
  (
    23,
    // 22 -> 23: `embeddings`, the semantic tier's vectors.
    //
    // A new table, the easy rung. Nothing writes it in this cut -- the tier is
    // staged and its chunker is a later package -- so an empty table is the
    // honest description of every store that reaches this version, and there is
    // nothing to back-fill.
    "CREATE TABLE IF NOT EXISTS embeddings (
       chunk_id TEXT NOT NULL,
       model TEXT NOT NULL,
       dims INTEGER NOT NULL,
       vector BLOB NOT NULL,
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       PRIMARY KEY (chunk_id, model)
     );",
  ),
  (
    24,
    // 23 -> 24: the coordination entities (D30, WP-14).
    //
    // Three new tables, the easy rung: no existing column changes shape and
    // there is nothing to back-fill, because the boards are still hand-authored
    // markdown on disk at this version. **An empty set of tables is the honest
    // description of every store that reaches 24** -- the live board migrates
    // as a separate deliberate act (AC-14.9), at a cutover, and not as a side
    // effect of opening a store.
    //
    // `recorded_at` carries no DEFAULT here for the same reason it carries none
    // in the DDL: AC-14.11 refuses a DB-side default as the mechanism, because
    // a disk-to-db resync re-inserting rows would re-stamp them and rewrite
    // history indistinguishably from a correct value.
    "CREATE TABLE IF NOT EXISTS wb_node (
       moniker TEXT PRIMARY KEY,
       name TEXT NOT NULL,
       role TEXT NOT NULL,
       session_id TEXT,
       heartbeat_at TEXT NOT NULL,
       status TEXT NOT NULL,
       focus TEXT NOT NULL,
       claims TEXT NOT NULL DEFAULT '[]',
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     CREATE TABLE IF NOT EXISTS wb_item (
       id INTEGER PRIMARY KEY,
       node TEXT NOT NULL,
       kind TEXT NOT NULL,
       seq INTEGER NOT NULL,
       text TEXT NOT NULL,
       state TEXT NOT NULL,
       archived_at TEXT,
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     CREATE TABLE IF NOT EXISTS wb_message (
       id INTEGER PRIMARY KEY,
       sender TEXT NOT NULL,
       recipient TEXT NOT NULL,
       body TEXT NOT NULL,
       re TEXT,
       fyi INTEGER NOT NULL DEFAULT 0,
       state TEXT NOT NULL,
       handled_at TEXT,
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     CREATE INDEX IF NOT EXISTS wb_item_by_node ON wb_item (node, kind, seq);
     CREATE INDEX IF NOT EXISTS wb_message_by_recipient ON wb_message (recipient, id);",
  ),
  (
    25,
    // 24 -> 25: `wb_node.migrated_at` (0317).
    //
    // **A BOARD WRITE LANDS A RENDER, SO ON A NODE WHOSE BOARD IS STILL ITS
    // MARKDOWN IT WOULD ERASE THE BOARD.** The column says which nodes are past
    // that point, and every board write refuses a node that is not.
    //
    // **THE BACK-FILL MARKS THE NODES THAT ALREADY CARRY MIGRATED CONTENT**: a
    // header claim in `authored_at`, or any item or message row. Registration
    // writes none of those, so a node registered from its header and never
    // carried stays null and keeps its hand-authored board. The value is the
    // rung's own clock read, because when an earlier binary migrated a node was
    // never recorded and inventing it would be the fabricated stamp.
    //
    // **A REBUILD RATHER THAN `ALTER TABLE ADD COLUMN`, for rung 15's reason.**
    // The cheap form was written first and
    // `a_store_stamped_by_an_earlier_draft_of_a_rung...` red it with `duplicate
    // column name: migrated_at`: that fixture builds the current DDL and stamps
    // an older version, and nothing rebuilds `wb_node` after rung 24. The
    // `SELECT` names only the columns rung 24 made, so it reads either shape.
    "CREATE TABLE wb_node_rebuilt (
       moniker TEXT PRIMARY KEY,
       name TEXT NOT NULL,
       role TEXT NOT NULL,
       session_id TEXT,
       heartbeat_at TEXT NOT NULL,
       status TEXT NOT NULL,
       focus TEXT NOT NULL,
       claims TEXT NOT NULL DEFAULT '[]',
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       migrated_at TEXT
     );
     INSERT INTO wb_node_rebuilt (moniker, name, role, session_id, heartbeat_at, status, focus,
       claims, recorded_at, authored_at, updated_at, migrated_at)
       SELECT moniker, name, role, session_id, heartbeat_at, status, focus, claims, recorded_at,
         authored_at, updated_at,
         CASE WHEN authored_at IS NOT NULL
           OR EXISTS (SELECT 1 FROM wb_item WHERE wb_item.node = wb_node.moniker)
           OR EXISTS (SELECT 1 FROM wb_message WHERE wb_message.recipient = wb_node.moniker)
         THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END
       FROM wb_node;
     DROP TABLE wb_node;
     ALTER TABLE wb_node_rebuilt RENAME TO wb_node;",
  ),
  (
    26,
    // 25 -> 26: FTS5 `secure-delete` on `doc_sections` and `src_sections`
    // (0355), so a scoped delete leaves no tombstones and the refresh door need
    // not rebuild the whole index. Tombstones an older store already carries
    // stay until the next wholesale write, whose rebuild clears them.
    FTS_SECURE_DELETE,
  ),
  (
    27,
    // 26 -> 27: `index_state`, the one row that says when the search index was
    // last reconciled (0369).
    INDEX_STATE,
  ),
  (
    28,
    // 27 -> 28: the typed symbol index (ST0076 WP-01). `symbols` gains what a
    // row IS and where it sits; `index_file` gains the extractor version that
    // wrote a file's symbols. Every carried row reads NULL there, so the next
    // reconcile re-extracts the file rather than mixing two shapes silently.
    //
    // **TWO REBUILDS RATHER THAN `ALTER TABLE ADD COLUMN`, for rung 25's
    // reason.** The cheap form was written first and
    // `a_store_stamped_by_an_earlier_draft_of_a_rung...` red it with `duplicate
    // column name: subkind`: that fixture builds the current DDL and stamps an
    // older version, and nothing rebuilds either table after rung 22 and rung
    // 20. Each `SELECT` names only the columns those rungs made, so it reads
    // either shape. The carried symbol rows keep an empty `subkind` until their
    // file is re-extracted, which is the untyped shape they were written in.
    "CREATE TABLE symbols_rebuilt (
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
     INSERT INTO symbols_rebuilt (path, lang, name, kind, start_line, end_line, created_at,
       updated_at)
       SELECT path, lang, name, kind, start_line, end_line, created_at, updated_at FROM symbols;
     DROP TABLE symbols;
     ALTER TABLE symbols_rebuilt RENAME TO symbols;
     CREATE INDEX IF NOT EXISTS symbols_by_name ON symbols (name);
     CREATE INDEX IF NOT EXISTS symbols_by_path ON symbols (path);
     CREATE TABLE index_file_rebuilt (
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
     INSERT INTO index_file_rebuilt (path, corpus, lang, size, mtime, indexed_sha256,
       skipped_reason, created_at, updated_at)
       SELECT path, corpus, lang, size, mtime, indexed_sha256, skipped_reason, created_at,
         updated_at
       FROM index_file;
     DROP TABLE index_file;
     ALTER TABLE index_file_rebuilt RENAME TO index_file;",
  ),
  (
    29,
    // 28 -> 29: level 3 (ST0076 WP-05, vc decision 25): `resolution`,
    // `resolution_dropped`, `resolved` and `resolved_file`, four new tables and
    // the easy rung. They
    // start empty, which is the correct and only description of a store no
    // toolchain has run over.
    RESOLUTION_TABLES,
  ),
  (
    30,
    // 29 -> 30: `wb_item.edited_at` and `wb_message.edited_at` (0525), so an
    // item or a message `wb edit` changed renders `(edited)`.
    //
    // **THE MARK IS THE ONE TRACE AN EDIT OF A DRAFT LEAVES**: 0523's first case
    // amends the event in place, deliberately, so a peer who acted on what it
    // read can see that the text changed without seeing what it said. No row
    // was edited through a verb that recorded it before this rung, so the
    // column starts null.
    //
    // **A REBUILD RATHER THAN `ALTER TABLE ADD COLUMN`, for rung 15's reason**
    // (rung 25 tells it), with each table's index re-created after it. Each
    // `SELECT` names only the columns the table had before, so it reads either
    // shape.
    "CREATE TABLE wb_item_rebuilt (
       id INTEGER PRIMARY KEY,
       node TEXT NOT NULL,
       kind TEXT NOT NULL,
       seq INTEGER NOT NULL,
       text TEXT NOT NULL,
       state TEXT NOT NULL,
       archived_at TEXT,
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       edited_at TEXT
     );
     INSERT INTO wb_item_rebuilt (id, node, kind, seq, text, state, archived_at, recorded_at,
       authored_at, updated_at)
       SELECT id, node, kind, seq, text, state, archived_at, recorded_at, authored_at, updated_at
       FROM wb_item;
     DROP TABLE wb_item;
     ALTER TABLE wb_item_rebuilt RENAME TO wb_item;
     CREATE TABLE wb_message_rebuilt (
       id INTEGER PRIMARY KEY,
       sender TEXT NOT NULL,
       recipient TEXT NOT NULL,
       body TEXT NOT NULL,
       re TEXT,
       fyi INTEGER NOT NULL DEFAULT 0,
       state TEXT NOT NULL,
       handled_at TEXT,
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       edited_at TEXT
     );
     INSERT INTO wb_message_rebuilt (id, sender, recipient, body, re, fyi, state, handled_at,
       recorded_at, authored_at, updated_at)
       SELECT id, sender, recipient, body, re, fyi, state, handled_at, recorded_at, authored_at,
         updated_at
       FROM wb_message;
     DROP TABLE wb_message;
     ALTER TABLE wb_message_rebuilt RENAME TO wb_message;
     CREATE INDEX IF NOT EXISTS wb_item_by_node ON wb_item (node, kind, seq);
     CREATE INDEX IF NOT EXISTS wb_message_by_recipient ON wb_message (recipient, id);",
  ),
  (
    31,
    // 30 -> 31: the prose index's duplicated rows go (0605). Every scoped
    // ingest from v3.1.0 to v3.2.3 inserted the file and whiteboard halves of
    // `doc_sections` again beside themselves, so an affected store holds 2^n
    // copies of each of those sections; the shape is unchanged and only rows
    // go, which is why the DDL hash is too.
    DOC_SECTIONS_DEDUPE,
  ),
  (
    32,
    // 31 -> 32: a message is its sender's and a mark its recipient's (0612).
    // `wb_message` gains `mid` and drops `state` and `handled_at`; every mark
    // moves to `wb_mark`, its one home.
    //
    // **THE IDS ARE DERIVED IN RUST, BEFORE THIS SQL, IN THE SAME
    // TRANSACTION** ([`Store::rung_step`]): a message that predates the shape
    // takes the id `model::derived_message_ids` gives its row, the same id a
    // fresh store gives it from the old files, and SQLite cannot compute it.
    // That step adds `mid` to the old table; this SQL moves the marks out and
    // rebuilds the table without the recipient's columns, for rung 15's
    // reason, with each index re-created after it.
    "CREATE TABLE IF NOT EXISTS wb_mark (
       mid TEXT PRIMARY KEY,
       sender TEXT NOT NULL,
       recipient TEXT NOT NULL,
       handled_at TEXT NOT NULL,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );
     INSERT INTO wb_mark (mid, sender, recipient, handled_at, updated_at)
       SELECT mid, sender, recipient, coalesce(handled_at, recorded_at), updated_at
       FROM wb_message WHERE state = 'handled';
     CREATE TABLE wb_message_rebuilt (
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
     INSERT INTO wb_message_rebuilt (id, mid, sender, recipient, body, re, fyi, recorded_at,
       authored_at, updated_at, edited_at)
       SELECT id, mid, sender, recipient, body, re, fyi, recorded_at, authored_at, updated_at,
         edited_at
       FROM wb_message;
     DROP TABLE wb_message;
     ALTER TABLE wb_message_rebuilt RENAME TO wb_message;
     CREATE UNIQUE INDEX IF NOT EXISTS wb_message_by_mid ON wb_message (mid);
     CREATE INDEX IF NOT EXISTS wb_message_by_sender ON wb_message (sender, mid);
     CREATE INDEX IF NOT EXISTS wb_message_by_recipient ON wb_message (recipient, mid);
     CREATE INDEX IF NOT EXISTS wb_mark_by_recipient ON wb_mark (recipient, mid);",
  ),
  (
    33,
    // 32 -> 33: `wb_message.archived_at` (0627), the sender's archive of a
    // message its recipient has handled, which takes it out of the inbox view.
    // Nothing was archived before this rung, so the column starts null.
    //
    // **A REBUILD RATHER THAN `ALTER TABLE ADD COLUMN`, for rung 15's reason**,
    // as rung 30 did for `edited_at`, with each index re-created after it. The
    // `SELECT` names only the columns the table had before.
    "CREATE TABLE wb_message_rebuilt (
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
       edited_at TEXT,
       archived_at TEXT
     );
     INSERT INTO wb_message_rebuilt (id, mid, sender, recipient, body, re, fyi, recorded_at,
       authored_at, updated_at, edited_at)
       SELECT id, mid, sender, recipient, body, re, fyi, recorded_at, authored_at, updated_at,
         edited_at
       FROM wb_message;
     DROP TABLE wb_message;
     ALTER TABLE wb_message_rebuilt RENAME TO wb_message;
     CREATE UNIQUE INDEX IF NOT EXISTS wb_message_by_mid ON wb_message (mid);
     CREATE INDEX IF NOT EXISTS wb_message_by_sender ON wb_message (sender, mid);
     CREATE INDEX IF NOT EXISTS wb_message_by_recipient ON wb_message (recipient, mid);",
  ),
  (
    34,
    // 33 -> 34: `wb_node.remit` and the one-row `wb_declaration` (ST0092 WP-03),
    // the remit a project set for a seat and the team its board declares.
    // Nothing was declared before this rung, so the column starts null and the
    // table empty.
    //
    // **A REBUILD RATHER THAN `ALTER TABLE ADD COLUMN`, for rung 15's reason**,
    // as rung 25 rebuilt `wb_node` for `migrated_at`. The `SELECT` names only
    // the columns the table had before.
    "CREATE TABLE wb_node_rebuilt (
       moniker TEXT PRIMARY KEY,
       name TEXT NOT NULL,
       role TEXT NOT NULL,
       session_id TEXT,
       heartbeat_at TEXT NOT NULL,
       status TEXT NOT NULL,
       focus TEXT NOT NULL,
       claims TEXT NOT NULL DEFAULT '[]',
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       migrated_at TEXT,
       remit TEXT
     );
     INSERT INTO wb_node_rebuilt (moniker, name, role, session_id, heartbeat_at, status, focus,
       claims, recorded_at, authored_at, updated_at, migrated_at)
       SELECT moniker, name, role, session_id, heartbeat_at, status, focus, claims, recorded_at,
         authored_at, updated_at, migrated_at
       FROM wb_node;
     DROP TABLE wb_node;
     ALTER TABLE wb_node_rebuilt RENAME TO wb_node;
     CREATE TABLE IF NOT EXISTS wb_declaration (
       id INTEGER PRIMARY KEY CHECK (id = 1),
       base TEXT NOT NULL,
       layers TEXT NOT NULL DEFAULT '[]',
       mediator TEXT NOT NULL,
       human TEXT NOT NULL,
       readme_baseline TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
     );",
  ),
  (
    35,
    // 34 -> 35: `wb_node.retired_at` and `retired_reason` (ST0092 WP-04), a
    // node's retirement from the roster. Nothing was retired before this
    // rung, so both start null.
    //
    // **A REBUILD RATHER THAN `ALTER TABLE ADD COLUMN`**, as rung 34 rebuilt
    // `wb_node`: the CHECK that keeps the two set together is a table
    // constraint, which `ADD COLUMN` cannot add.
    "CREATE TABLE wb_node_rebuilt (
       moniker TEXT PRIMARY KEY,
       name TEXT NOT NULL,
       role TEXT NOT NULL,
       session_id TEXT,
       heartbeat_at TEXT NOT NULL,
       status TEXT NOT NULL,
       focus TEXT NOT NULL,
       claims TEXT NOT NULL DEFAULT '[]',
       recorded_at TEXT NOT NULL,
       authored_at TEXT,
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       migrated_at TEXT,
       remit TEXT,
       retired_at TEXT,
       retired_reason TEXT,
       CHECK ((retired_at IS NULL) = (retired_reason IS NULL))
     );
     INSERT INTO wb_node_rebuilt (moniker, name, role, session_id, heartbeat_at, status, focus,
       claims, recorded_at, authored_at, updated_at, migrated_at, remit)
       SELECT moniker, name, role, session_id, heartbeat_at, status, focus, claims, recorded_at,
         authored_at, updated_at, migrated_at, remit
       FROM wb_node;
     DROP TABLE wb_node;
     ALTER TABLE wb_node_rebuilt RENAME TO wb_node;",
  ),
  (
    36,
    // 35 -> 36: ST0095 WP-06, git-style ids. A work package's and an issue's
    // id become TEXT, their stored form (`04`, `0703`, or a hash), and every
    // record gains `origin`, the creation event a hashed id derives from. Every
    // id the store holds is an ordinal at this rung, so each is written in its
    // stored form and every `origin` starts null.
    //
    // **A REBUILD OF `wps` AND `issues`**, because a column's type cannot be
    // altered in place, and `issues.number` was the rowid: an INTEGER PRIMARY
    // KEY would read an all-digit id back as a number and lose its leading
    // zero. `threads` only gains a column, and so does `project`, whose
    // `canon_schema` holds the canon's format: `rung_step` adds each where it is
    // absent, since `ADD COLUMN` has no `IF NOT EXISTS`. Every `canon_schema`
    // starts null, 3.4.0's format, the only one this store's last writer wrote.
    "CREATE TABLE wps_v36 (
       thread_id TEXT NOT NULL REFERENCES threads (id) ON DELETE CASCADE,
       seq TEXT NOT NULL,
       title TEXT NOT NULL,
       scope TEXT,
       scope_legacy TEXT,
       status TEXT NOT NULL,
       status_reason TEXT,
       objective TEXT NOT NULL,
       body TEXT NOT NULL,
       preamble TEXT NOT NULL DEFAULT '',
       written_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       fiat TEXT,
       status_legacy TEXT,
       origin TEXT,
       PRIMARY KEY (thread_id, seq)
     );
     INSERT INTO wps_v36 (thread_id, seq, title, scope, scope_legacy, status, status_reason,
       objective, body, preamble, written_at, fiat, status_legacy)
       SELECT thread_id, CASE typeof(seq) WHEN 'integer' THEN printf('%02d', seq) ELSE seq END,
         title, scope, scope_legacy, status, status_reason,
         objective, body, preamble, written_at, fiat, status_legacy
       FROM wps;
     DROP TABLE wps;
     ALTER TABLE wps_v36 RENAME TO wps;
     CREATE TABLE issues_v36 (
       number TEXT PRIMARY KEY,
       slug TEXT NOT NULL,
       title TEXT NOT NULL,
       status TEXT NOT NULL,
       severity TEXT,
       created TEXT NOT NULL,
       closed TEXT,
       reporter TEXT,
       body TEXT NOT NULL DEFAULT '',
       created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
       origin TEXT
     );
     INSERT INTO issues_v36 (number, slug, title, status, severity, created, closed, reporter,
       body, created_at, updated_at)
       SELECT CASE typeof(number) WHEN 'integer' THEN printf('%04d', number) ELSE number END,
         slug, title, status, severity, created, closed, reporter,
         body, created_at, updated_at
       FROM issues;
     DROP TABLE issues;
     ALTER TABLE issues_v36 RENAME TO issues;",
  ),
  (
    37,
    // 36 -> 37: ST0096 WP-01, realisation is the record's own state (R1). A
    // thread and an issue each gain `realised`, which starts 0: the store
    // answers realisation from it only once `intent upgrade` has folded
    // `.intentfiles` into the canon, and the next load carries the canon's
    // value in.
    //
    // **ADDED BY ITS STEP, WHERE ABSENT**, as rung 36's columns are: a store
    // the current DDL laid down already has both.
    "",
  ),
  (
    38,
    // 37 -> 38: ST4ef9a52 WP 6baaa180 and WP 8d3b94c2. `index_state.built_at`
    // records the last reconcile of the whole tree, and
    // `index_file.unindexed_reason` records why a source file named no
    // symbols. Both start NULL, added by the rung's step where absent: no store
    // before this rung recorded either fact, so an existing index reads as
    // never built until its next whole-tree reconcile, and the extractor
    // version that rises with this rung makes that reconcile read each source
    // file again.
    "",
  ),
  (
    39,
    // 38 -> 39: issue I4cd6f0a. `symbols.name_line` and `symbols.name_col` say
    // where a symbol's name starts, so two references on one line are two
    // places. Both start NULL, added by the rung's step where absent: no row
    // before this rung recorded a column, and extractor version 8, which rises
    // with this rung, makes the next reconcile read each source file again.
    "",
  ),
  (
    40,
    // 39 -> 40: issue Ie56432d. `index_file.error_lines` holds the lines of a
    // file's parse errors, so that an answer counts only the names on them.
    // It starts NULL, added by the rung's step where absent, and NULL says
    // that the whole file counts: extractor version 12, which rises with this
    // rung, makes the next reconcile read each source file again.
    "",
  ),
];

/// The Rust step of a migration rung, run in the rung's own transaction ahead
/// of its SQL: see [`Store::rung_step`].
type RungStep = fn(&rusqlite::Transaction<'_>) -> Result<(), StoreError>;

/// The `symbols` columns a [`crate::index::symbols::Symbol`] is read from, in
/// the order `Store::symbol_rows` reads them.
const SYMBOL_COLUMNS: &str = "path, lang, name, kind, start_line, end_line, subkind, container, \
  container_kind, trait_name, arity, arity_min, qualifier, level, name_line, name_col";

/// The one-row table a reconcile stamps (issue 0369). Shared by the DDL and
/// rung 27 so the fresh arm and the migration arm create the same table.
const INDEX_STATE: &str = "CREATE TABLE IF NOT EXISTS index_state (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  reconciled_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);";

/// Level 3's four tables (ST0076 WP-05), as rung 29 creates them on an
/// existing store: the shapes [`DDL`] declares, without its comments.
const RESOLUTION_TABLES: &str = "CREATE TABLE IF NOT EXISTS resolution (
  lang TEXT PRIMARY KEY,
  state TEXT NOT NULL,
  tool TEXT NOT NULL,
  path TEXT,
  line INTEGER,
  detail TEXT,
  resolved_at TEXT,
  run INTEGER NOT NULL DEFAULT 0,
  matched INTEGER NOT NULL DEFAULT 0,
  unmatched INTEGER NOT NULL DEFAULT 0,
  dropped INTEGER NOT NULL DEFAULT 0,
  ambiguous INTEGER NOT NULL DEFAULT 0,
  symbols_version INTEGER,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE TABLE IF NOT EXISTS resolution_dropped (
  lang TEXT NOT NULL,
  reason TEXT NOT NULL,
  count INTEGER NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (lang, reason)
);
CREATE TABLE IF NOT EXISTS resolved (
  path TEXT NOT NULL,
  line INTEGER NOT NULL,
  name TEXT NOT NULL,
  target TEXT NOT NULL,
  target_path TEXT,
  target_line INTEGER,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (path, line, name, target)
);
CREATE INDEX IF NOT EXISTS resolved_by_target ON resolved (target);
CREATE TABLE IF NOT EXISTS resolved_file (
  path TEXT PRIMARY KEY,
  lang TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  run INTEGER NOT NULL,
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);";

/// Which of the two write acts is happening (D42).
///
/// Named rather than a `bool`, because `write_event(conn, e, true)` at a call
/// site says nothing about which world it is in, and the two worlds are
/// "record that this is happening now" and "reinstate a record of something
/// that happened then". Getting them the wrong way round rewrites history to
/// the moment of the restore, silently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stamp {
  /// The DEFAULT fires: the database stamps the row as part of the INSERT.
  ByTheDatabase,
  /// The envelope's own `ts` is carried verbatim -- transport, not recording.
  CarriedFromTheExtract,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
  #[error("sqlite: {0}")]
  Sqlite(#[from] rusqlite::Error),
  #[error("serialisation: {0}")]
  Serde(#[from] serde_json::Error),
  #[error("creating the runtime cache directory: {0}")]
  Cache(#[source] std::io::Error),
  /// Whether a store is at a path could not be told, because the file system
  /// refused the question (issue 0717). Nothing was opened and nothing was
  /// made: read as "absent", it would judge or make a second store beside one
  /// that may be there.
  #[error("could not tell whether {store} exists: {source}")]
  Unprobed {
    store: String,
    #[source]
    source: std::io::Error,
  },
  /// An in-memory store was asked for the read-only door `intent search --sql`
  /// reads through. There is no file to open a second connection to, and a
  /// fresh in-memory database opened beside it would be EMPTY -- every query
  /// answering zero rows, which is indistinguishable from a true miss.
  #[error("this store is in memory, so there is no file to open a read-only connection to")]
  NoReadOnlyDoor,
  /// The store holds a schema this binary does not speak. **Refused at open**,
  /// which is the whole point: the alternative is answering questions from a
  /// database whose shape disagrees with the queries.
  #[error("{store} holds schema version {found}; this build of intent speaks {expected}")]
  SchemaMismatch {
    store: String,
    found: i32,
    expected: i32,
  },
  /// The store predates schema versioning altogether.
  #[error("{store} predates schema versioning and does not record which shape it holds")]
  SchemaUnstamped { store: String },
  /// A read-only open was asked of a store that opening would write: make it,
  /// or migrate it (issue 0717). Nothing was opened, and nothing was written.
  #[error(
    "opening {store} would {} it, and a read-only open writes nothing, so it was not opened",
    .opening.word()
  )]
  WouldWrite { store: String, opening: Opening },
  /// A migration rebuilt a table and left rows pointing at a parent that is no
  /// longer there. Foreign keys are off for the rebuild and re-checked inside
  /// the same transaction, so this is the check firing and rolling the rung
  /// back rather than the damage going unnoticed.
  #[error(
    "migrating the runtime store left {violations} row(s) referencing a parent that is not there"
  )]
  MigrationLeftDanglingRows { violations: i64 },
  /// **A CREATE LANDED ON A KEY THAT ALREADY EXISTS** (issue 0131, hv ruled
  /// 2026-08-28: a verb named `add`/`new` must FAIL on an existing key rather
  /// than replace it).
  ///
  /// This is a REFUSAL, not a crash. It is raised from the UNIQUE constraint
  /// itself rather than from a preceding `SELECT`, so there is no window
  /// between the check and the write for a second writer to enter -- which is
  /// the whole defect: two nodes filed concurrently, both were told
  /// `created: ...0126.json`, and one filing reached neither the store nor the
  /// extract with nothing saying so.
  #[error(
    "{} {key} already exists, and a create must not replace it",
    .kind.wire()
  )]
  CreateHitAnExistingKey {
    kind: crate::id::IdKind,
    key: String,
  },
  /// **THE RECORD THIS WRITE WAS DERIVED FROM HAS MOVED** (issue 0206, vc
  /// ruled 2026-09-01: refuse and name, never retry).
  ///
  /// A canon verb is a read-modify-write over a snapshot loaded when the facade
  /// opened. Two sessions editing DIFFERENT fields of one thread each write the
  /// whole record back, and the second silently carries the first's field at
  /// its pre-edit value. Measured on the shipping binary: **9 of 15 concurrent
  /// pairs lost a write, every one of them `rc=0` with no error text.**
  ///
  /// **RAISED INSIDE THE MUTATION'S OWN TRANSACTION**, which is what makes it a
  /// compare-and-swap rather than a check. Comparing in the facade before the
  /// call would narrow the window and leave it open; shipping that as a CAS
  /// would overclaim.
  ///
  /// **IT CARRIES NO WRITE COUNT, AND THE OMISSION IS DELIBERATE.** The obvious
  /// field is "how many writes landed under you", which needs the revision this
  /// session LOADED at -- state the facade would have to carry and keep in step
  /// at five assignment sites. The count is worth less than that invariant
  /// costs, and a number nobody can derive is how a message starts lying.
  #[error(
    "{} {key} changed while this command was running, and this write was derived from the copy it held before that",
    .kind.wire()
  )]
  RecordMovedUnderTheWrite {
    kind: crate::id::IdKind,
    key: String,
  },
  /// **`intent index rebuild` WILL NOT REPAIR A TABLE IT DOES NOT OWN** (issue
  /// 0453). The two search-index tables are derived and are dropped and
  /// recreated; every other table holds records the store owns, so one that
  /// cannot be read stops the repair before anything is dropped.
  #[error(
    "the store's `{table}` table could not be read, and it is not a search-index table `intent index rebuild` can recreate"
  )]
  IndexRepairBlocked {
    table: String,
    #[source]
    cause: rusqlite::Error,
  },
  /// A search-index table could not be dropped, recreated or read back by
  /// `intent index rebuild` (issue 0453).
  #[error("the search-index table `{table}` could not be rebuilt")]
  IndexRepairFailed {
    table: &'static str,
    #[source]
    cause: rusqlite::Error,
  },
  /// A whiteboard message's id could not be minted: in the seeded build only,
  /// its sequence file gave no next id (ST0095 AC-03.3). Nothing was written.
  #[error(transparent)]
  Mint(#[from] crate::id::MintError),
}

/// Is this SQLite failure the writer lock held past the wait? The one test
/// [`StoreError::is_busy`] and [`repair_fault`] both ask.
fn busy(cause: &rusqlite::Error) -> bool {
  matches!(cause, rusqlite::Error::SqliteFailure(e, _) if e.code == rusqlite::ErrorCode::DatabaseBusy)
}

/// An index repair's SQLite failure, as the refusal `wrap` names -- **unless
/// it is a busy store, which keeps its own remedy** (issue 0436): a lock held
/// past the wait is not a table that cannot be read.
fn repair_fault(
  cause: rusqlite::Error,
  wrap: impl FnOnce(rusqlite::Error) -> StoreError,
) -> StoreError {
  if busy(&cause) {
    StoreError::Sqlite(cause)
  } else {
    wrap(cause)
  }
}

impl StoreError {
  /// SQLite refused because another connection held the writer lock for the
  /// whole of this connection's wait (`Store::BUSY_TIMEOUT_MS`).
  ///
  /// **ONE HOME FOR THE CLASSIFICATION** (issue 0436): the remedy below reads
  /// it, and so does every error that wraps a store cause and would otherwise
  /// give that cause a remedy of its own.
  pub fn is_busy(&self) -> bool {
    matches!(self, Self::Sqlite(cause) if busy(cause))
  }

  /// Is this FTS5 refusing the QUERY EXPRESSION, rather than the store being
  /// unable to answer it?
  ///
  /// **ONE HOME FOR THE CLASSIFICATION, beside [`Self::is_busy`]** (issue 0436,
  /// and now issue 0443): the caller is choosing which of two errors to raise
  /// and would otherwise carry the pattern inline, where the next caller copies
  /// it.
  ///
  /// **IT ANSWERS `false` FOR ANYTHING IT DOES NOT RECOGNISE, AND THAT IS THE
  /// WHOLE DESIGN.** The two wrong answers are not symmetric. Calling a store
  /// fault a bad query blames the reader's input for the store's state and
  /// hands them a task that cannot succeed. Calling a bad query a store fault
  /// says something is wrong and leaves FTS5's own message in the cause chain,
  /// where it already prints. So this is an allowlist and drift lands on the
  /// recoverable side.
  ///
  /// **IT MATCHES ON TEXT BECAUSE SQLite OFFERS NOTHING ELSE.** A malformed
  /// expression and a missing table are both `SQLITE_ERROR`, so the code cannot
  /// separate them. That couples this to the bundled SQLite, so the tests pin
  /// it by DRIVING a malformed expression against the bundled library rather
  /// than by asserting the string. **THE SET IS READ OUT OF THE fts5 REGION OF
  /// THE AMALGAMATION, NOT TRANSCRIBED FROM PROSE**, and is byte-identical
  /// between 3.46.0 and 3.53.2.
  ///
  /// **THREE STRINGS ARE OUT ON PURPOSE, AND EACH LOOKS LIKE IT BELONGS.**
  /// `syntax error near "` UNPREFIXED is the core SQL parser's: operator SQL
  /// reaches it on the `search_sql` door, and relaxing the prefix would call
  /// every malformed statement an FTS5 expression fault. `no such cursor:` is a
  /// cursor-lifecycle fault, not the reader's expression, and `BadQuery`
  /// accuses the reader. `syntax error after column name` and `malformed MATCH
  /// expression` are fts3/fts4's, which this store cannot emit.
  ///
  /// **AND `unterminated string` HAS TWO HOMES**, core and fts5, byte-identical.
  /// Both are the reader's doing, so for choosing a remedy that is harmless;
  /// it means this answer is not evidence that a fault came from the INDEX.
  pub fn is_bad_fts5_expression(&self) -> bool {
    let Self::Sqlite(rusqlite::Error::SqliteFailure(_, Some(msg))) = self else {
      return false;
    };
    msg.starts_with("fts5: syntax error near ")
      || msg == "fts5: parser stack overflow"
      || msg.starts_with("unknown special query: ")
      || msg == "unterminated string"
      // Unreachable against this store's own tables -- `doc_sections` and
      // `src_sections` both omit `detail=`, so both are `detail=full`, and they
      // are the only fts5 tables there are. Carried for correctness, NOT
      // counted as coverage.
      || msg == "fts5: column queries are not supported (detail=none)"
      || msg == "fts5: phrase queries are not supported (detail!=full)"
      || msg == "fts5: NEAR queries are not supported (detail!=full)"
  }
}

impl crate::remedy::Remedy for StoreError {
  /// What the operator should DO. Distinct per variant -- a remedy that fits
  /// two causes is telling the operator to guess which one they hit.
  ///
  /// The two schema variants are separated because the ACTION differs: one is
  /// "your build is out of step with your database", which is recoverable by
  /// moving either end, and the other is "nothing knows what this database
  /// is", which is not recoverable by the tool at all. Collapsing them would
  /// promise a migration for the case that cannot have one.
  fn remedy(&self) -> String {
    match self {
      // **IT NAMES THE FILE AND BOTH VERSIONS, AND THEN POINTS AT `--version`
      // FOR THE BUILD RATHER THAN INLINING IT.** A refusal that says only "the
      // runtime store" leaves an operator with two projects to guess between,
      // and a version number alone does not say WHICH BINARY is the old one --
      // `intent --version` names the commit the running binary was built from,
      // which is the question, and it now has exactly one home. Inlining the
      // commit here would be a second.
      //
      // **IT NAMES BOTH CAUSES OF AN OLDER BUILD** (issue I592f3cc). A newer
      // intent can be installed and first on PATH while the process that
      // refused is an older copy: a shell ran it by the path that it hashed
      // before, or a Claude session's MCP server started with it. "Upgrade
      // intent" alone then sends the operator to upgrade what is already
      // there. The steps are `switch::OLDER_COPY`, which the switch's note
      // gives too.
      Self::SchemaMismatch {
        store,
        found,
        expected,
      } if found > expected => format!(
        "{store} was written by a NEWER intent than the one you are running: it holds version \
         {found}, and this build speaks {expected}. `intent --version` names the build you are \
         on. A store does not migrate down. If no newer intent is installed, upgrade intent. If \
         one is, the process that refused is an older copy that a shell or a Claude session \
         found before. {}",
        crate::switch::OLDER_COPY
      ),
      // **IT NAMES THE CONDITION, NOT A COMMAND, because there is no command
      // that turns an in-memory store into a file.** A remedy proposing one
      // would send an operator looking for a flag that does not exist.
      Self::NoReadOnlyDoor => "the read-only door reads a store on disk, and this process opened one in memory. Run the command in a project, where the store is a file".to_string(),
      Self::WouldWrite { opening: Opening::Migrate { .. }, .. } => "run the command without \
        --read-only to migrate the store. A migration is one way, so take `intent backup` first \
        if an older Intent must go on reading it"
        .to_string(),
      Self::WouldWrite { .. } => "run the command without --read-only, or any verb, to make the \
        store at this build's schema from the committed canon"
        .to_string(),
      Self::Unprobed { store, .. } => format!(
        "make {store} and each directory above it readable by this user, then run the command \
         again"
      ),
      Self::CreateHitAnExistingKey { kind, key } => format!(
        "nothing was written and nothing was replaced. If you meant to CREATE, re-run and take the \
         next free key. If you meant to CHANGE {} {key}, use the verb that changes it -- a \
         create that silently overwrote would have destroyed the record already there, which is \
         what this refuses",
        kind.wire()
      ),
      // **NAMES THE OTHER WRITE AS A FACT ABOUT THE WORLD, NOT AS A FAULT.**
      // Two people working one thread is what this project does; the remedy is
      // to re-read and re-apply, and it says so in those words rather than
      // implying the operator did something wrong.
      //
      // **IT DOES NOT OFFER A RETRY FLAG, DELIBERATELY** (vc, 2026-09-01). An
      // automatic retry re-derives the edit from a snapshot the operator never
      // saw, which is the original defect wearing a success message.
      Self::RecordMovedUnderTheWrite { kind, key } => format!(
        "nothing was written. Somebody else changed {} {key} while this command was running -- \
         re-run it and it will read the current record first. If you are running two sessions \
         against one project, this is that, working",
        kind.wire()
      ),
      Self::SchemaMismatch { store, .. } => format!(
        "run `intent doctor` -- it names {store}'s version against this build's, and reports \
         whether a migration for it has shipped"
      ),
      Self::SchemaUnstamped { store } => {
        // NO RECOVERY COMMAND, because there is none and inventing one is
        // worse than admitting it. The database was written on the day the
        // schema moved several times without a stamp, so its shape is not
        // knowable and a migration cannot be dispatched for it. What CAN be
        // said honestly is where the work is: the committed extract carries
        // everything that was ever synced out (D34), which for a project under
        // version control is a `git status` away from being checked.
        format!(
          "{store} cannot be migrated -- nothing recorded which shape it holds. Check what your \
           committed extract carries before replacing it; anything never synced out of this store \
           exists only here"
        )
      }
      // **A BUSY STORE IS NOT A DAMAGED ONE** (issue 0436). Every transaction
      // opens IMMEDIATE and waits for the writer lock (issue 0420), so this
      // reaches an operator only when another process held that lock past the
      // whole wait. Nothing was written and nothing needs repairing, and the
      // arm below, written for a failed statement, would leave that unsaid.
      Self::Sqlite(_) if self.is_busy() => format!(
        "nothing was written and nothing is damaged -- another process held the store's write lock for longer than this command's {}-second wait. Re-run once that write has finished",
        Store::BUSY_TIMEOUT_MS / 1000
      ),
      // CARRIES THE WARNING THE FACADE USED TO SHOW FOR EVERY STORE FAILURE,
      // because this is the variant it was written for: an unclassified
      // statement failure is the one where an operator starts reaching for
      // the file. The store is truth and the files are an extract that may be
      // older than it, so deleting it is not a reset -- it is the loss.
      Self::Sqlite(_) => {
        "the change was not made. Do NOT delete the store -- it is the source of truth, not a cache, and the committed extract may be older than it. Run `intent doctor` to inspect the estate".to_string()
      }
      Self::Serde(_) => {
        "a stored value could not be read back as its modelled type -- run `intent doctor`, and do not delete the store to clear it".to_string()
      }
      Self::Cache(_) => {
        "check that `intent/.cache/` is writable by you".to_string()
      }
      // The migration ran inside a transaction that has already rolled back,
      // so the store is still at its old version and its old shape -- which is
      // the recoverable case, and worth saying, because "migration failed"
      // reads as damage.
      // **IT NAMES WHAT WAS NOT TOUCHED, BECAUSE THAT IS THE QUESTION.** The
      // operator asked for a repair and is being refused one; what they need
      // next is to know the store is exactly as they found it.
      Self::IndexRepairBlocked { table, .. } => format!(
        "nothing was dropped or changed. `intent index rebuild` recreates only the two derived search-index tables, `doc_sections` and `src_sections`; `{table}` holds records the store owns, so it is not recreated from anything. Do NOT delete the store to get past this: it is the source of truth. Recover from a snapshot of it under `intent/.backup/db/` by hand, and run `intent doctor` to see what else it reports"
      ),
      Self::IndexRepairFailed { table, .. } => format!(
        "SQLite refused the rebuild of `{table}` with the error above. The canon and every table the store owns are untouched, and the search-index tables are as SQLite left them -- `intent index status` reports what they hold. Do NOT delete the store to get past this: it is the source of truth. Recover from a snapshot of it under `intent/.backup/db/` by hand"
      ),
      Self::MigrationLeftDanglingRows { .. } => {
        "the migration was rolled back and the store is untouched at its previous version -- this is a defect in intent rather than in your data; report it with the version `intent doctor` prints".to_string()
      }
      Self::Mint(cause) => crate::remedy::Remedy::remedy(cause),
    }
  }
}

/// Read a model enum back from its stored wire spelling.
///
/// The mirror of [`enum_str`], and routed through serde for the same reason:
/// the wire names have ONE authority (the serde attributes on the model), so a
/// hand-written parse table here could disagree with the one that wrote them.
fn enum_from<T: serde::de::DeserializeOwned>(wire: &str) -> Result<T, StoreError> {
  Ok(serde_json::from_value(serde_json::Value::String(
    wire.to_string(),
  ))?)
}

/// One row out of [`Store::search_hits`]: the section, where the engine
/// matched inside its body, and the rank that ordered it.
///
/// **NAMED RATHER THAN A TUPLE** because the rank made a third anonymous
/// position, and `(section, at, rank)` states nothing at a call site about
/// which is which.
pub struct SearchRow {
  pub section: DocSection,
  /// Byte offset within `section.body` of the first match on the line that
  /// holds the most matched tokens, when the engine located one (issues 0195
  /// and I16012ca).
  pub at: Option<usize>,
  /// FTS5's own rank for this row. Negative, lower is better, and comparable
  /// only against other rows of the same query.
  pub rank: f64,
}
/// One source row a lexical query matched.
#[derive(Debug, Clone)]
pub struct SourceRow {
  pub section: crate::index::source::Section,
  /// Where in the body the best line's first match begins, when the
  /// highlighter could say (issue I16012ca).
  pub at: Option<usize>,
  /// FTS5's own rank, carried rather than recomputed, and comparable only
  /// within this tier.
  pub rank: f64,
}

/// Which half of the prose table a write owns.
///
/// **THE PROSE TABLE IS THE ONE PLACE SEVERAL WRITERS SHARE A TABLE, and they
/// can because the row says which is which.** `owner_type` is `file` for the
/// repository's own prose, `wb_node` for a whiteboard node's carried history
/// and an entity kind for canon's, so each writer's delete-missing names its
/// own half in SQL. See [`Store::rederive_doc_sections`] for why the index's
/// other tables are not arranged this way.
///
/// **THE WHITEBOARD HALF IS SCOPED TO ONE NODE AND THE OTHER TWO ARE NOT**,
/// because it is written one node at a time by `wb migrate` while the others
/// are re-derived whole from a model. A migration of dc that emptied cc's
/// history would be the estate-wide write the verb's own scope exists to
/// prevent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProseHalf<'a> {
  Canon,
  Files,
  Whiteboard(&'a str),
}

/// How the canon half of the prose index is derived from records:
/// `ingest::sections_of`. The derivation is not the store's to make, so it is
/// handed in, as [`Store::rebuild_deciding`]'s decision is.
pub type ProseEmitter<'a> = &'a dyn Fn(
  &[Thread],
  &[Issue],
  &[Board],
  Option<&crate::model::TeamDeclaration>,
) -> Vec<DocSection>;

/// One `doc_sections` row, from its first seven columns in declaration order.
fn section_from(row: &rusqlite::Row<'_>) -> rusqlite::Result<DocSection> {
  Ok(DocSection {
    owner_type: row.get(0)?,
    owner_id: row.get(1)?,
    file: row.get(2)?,
    seq: row.get::<_, i64>(3)? as u32,
    heading: row.get(4)?,
    level: row.get::<_, i64>(5)? as u8,
    body: row.get(6)?,
  })
}

/// fts5's own check of one search table: what it objected to, or `None` for
/// its single `ok`. The per-table `PRAGMA integrity_check(<table>)` is a read
/// (SQLite 3.44 on), where the `'integrity-check'` command is an `INSERT`.
///
/// **A CHECK THAT CANNOT RUN IS AN OBJECTION**: on a damaged index the error is
/// the damage speaking, so it is carried as the finding, never as clean.
fn fts5_objection(conn: &rusqlite::Connection, table: &str) -> Option<String> {
  conn
    .prepare(&format!("PRAGMA main.integrity_check({table})"))
    .and_then(|mut stmt| {
      stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()
    })
    .map_or_else(
      |e| Some(e.to_string()),
      |lines| match lines.as_slice() {
        [only] if only == "ok" => None,
        _ => Some(lines.join("; ")),
      },
    )
}

/// The three probes `doctor` reports, read on one FTS5 table -- see
/// [`Store::read_search_index`], which reads both tables through this, and
/// [`repair_if_damaged`], which reads the damaged one before it repairs it.
fn read_one_search_table(
  tx: &rusqlite::Connection,
  table: &str,
) -> Result<crate::doctor::SearchIndexReading, StoreError> {
  let vocab = format!("temp.doctor_{table}_instances");
  tx.execute_batch(&format!(
    "DROP TABLE IF EXISTS {vocab};
     CREATE VIRTUAL TABLE {vocab} USING fts5vocab(main, {table}, instance);"
  ))?;
  let orphaned = tx
    .prepare(&format!(
      "SELECT DISTINCT doc FROM {vocab}
        WHERE doc NOT IN (SELECT id FROM main.{table}_content) ORDER BY doc"
    ))
    .and_then(|mut stmt| {
      stmt
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()
    })
    .map_or_else(
      |e| crate::doctor::Orphans::Unreadable(e.to_string()),
      crate::doctor::Orphans::Docids,
    );
  tx.execute(&format!("DROP TABLE {vocab}"), [])?;
  let structure = fts5_objection(tx, table);
  let count =
    |sql: String| -> Result<i64, StoreError> { Ok(tx.query_row(&sql, [], |row| row.get(0))?) };
  Ok(crate::doctor::SearchIndexReading {
    table: table.to_string(),
    orphaned,
    structure,
    docsize_without_content: count(format!(
      "SELECT count(*) FROM main.{table}_docsize
        WHERE id NOT IN (SELECT id FROM main.{table}_content)"
    ))?,
    content_without_docsize: count(format!(
      "SELECT count(*) FROM main.{table}_content
        WHERE id NOT IN (SELECT id FROM main.{table}_docsize)"
    ))?,
  })
}

/// Check one search table after a scoped delete, and rebuild it in the same
/// write when fts5's own check objects (hv, 3.2.2).
///
/// **WHY A SCOPED DELETE CAN LEAVE A TABLE DAMAGED, AS A SOURCE READING AND
/// NOT A REPRODUCTION.** Both search tables carry FTS5 `secure-delete` (schema
/// 26, issue 0355), so a `DELETE` edits the index pages in place rather than
/// writing a tombstone. In the bundled SQLite 3.53.2, `fts5FlushSecureDelete`
/// looks each deleted term's rowid up in the segments and returns `SQLITE_OK`
/// when the lookup MISSES; the flush then drops the delete key, so that term's
/// entry stays in the index with no content row behind it and no tombstone to
/// hide it. Measured on Intent's own store on 2026-09-25: docid 882, an earlier
/// `views.rs`, kept 25 whole terms after its scoped delete, every one of them
/// a high-frequency term, and fts5's check read a checksum mismatch. 1,600
/// scoped delete-and-reinsert cycles on a copy of that store, under 3.53.2 and
/// 3.54.0, did not reproduce it, so the cause inside FTS5 cannot be fixed here
/// and this is the repair Intent owns instead.
///
/// **`src_sections` IN THE REFRESH, AND ONLY AFTER A DELETE THAT REMOVED A
/// ROW.** An insert cannot orphan anything. The check costs about 80 ms on this
/// repository's `src_sections`; `doc_sections`' costs about 330 ms, which is
/// past what a watcher's refresh should hold the writer lock for, so intentd
/// runs it beside the scheduled backup through [`Store::repair_search_table`].
fn repair_if_damaged(
  tx: &rusqlite::Connection,
  table: &str,
) -> Result<Option<crate::index::IndexRepair>, StoreError> {
  if fts5_objection(tx, table).is_none() {
    return Ok(None);
  }
  let found = read_one_search_table(tx, table)?;
  tx.execute(
    &format!("INSERT INTO {table}({table}) VALUES('rebuild')"),
    [],
  )?;
  Ok(Some(crate::index::IndexRepair::new(
    &found,
    fts5_objection(tx, table),
  )))
}

/// Load `paths` into the connection's scratch table `temp.gone`, emptied
/// first, so a scoped delete is ONE statement per table (issue 0393).
///
/// **A DELETE PER PATH SCANNED THE WHOLE FTS5 TABLE PER PATH.** Neither section
/// table can look a row up by path, so each `WHERE path = ?` read every row, and
/// a directory of ~190k indexed paths vanishing turned a refresh into 190k full
/// scans in three tables -- 8+ minutes at a core without finishing, where a
/// wholesale rebuild of the same tree took about a minute. Staging the paths
/// is one B-tree insert each; the delete that follows is one pass per table.
/// Temporary, so it is per-connection and never reaches the committed store.
fn stage_gone(tx: &rusqlite::Transaction<'_>, paths: &[String]) -> Result<(), StoreError> {
  tx.execute_batch(
    "CREATE TEMP TABLE IF NOT EXISTS gone (path TEXT PRIMARY KEY); DELETE FROM temp.gone;",
  )?;
  let mut stage = tx.prepare_cached("INSERT OR IGNORE INTO temp.gone (path) VALUES (?1)")?;
  for path in paths {
    stage.execute(params![path])?;
  }
  Ok(())
}

/// The one upsert into `file_index`, shared by the whole-index replace and the
/// per-projection record. `created_at` is the row's own, so a conflict keeps it.
/// THE ONE PLACE AN INDEX ROW BECOMES A ROW, so the full rebuild and the
/// incremental pass cannot disagree about what a column holds -- including the
/// `COALESCE` that keeps a hash a writer did not supply.
/// The `index_file` columns that [`index_row_of`] reads, in its order.
const INDEX_FILE_COLUMNS: &str = "path, corpus, lang, size, mtime, indexed_sha256, \
  skipped_reason, symbols_version, unindexed_reason, error_lines";

/// THE ONE PLACE AN `index_file` ROW BECOMES A [`crate::index::Row`], from a
/// statement that selects [`INDEX_FILE_COLUMNS`].
fn index_row_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<crate::index::Row> {
  Ok(crate::index::Row {
    path: row.get(0)?,
    corpus: row.get(1)?,
    lang: row.get(2)?,
    size: row.get::<_, i64>(3)? as u64,
    mtime: row.get(4)?,
    indexed_sha256: row.get(5)?,
    skipped_reason: row.get(6)?,
    symbols_version: row.get(7)?,
    unindexed_reason: row.get(8)?,
    error_lines: error_lines_at(row, 9)?,
  })
}

/// The `index_file.error_lines` at column `at`, read into ranges (issue
/// Ie56432d).
///
/// **TEXT THAT IS NOT RANGES FAILS THE READ**, with a typed conversion error.
/// Read as `None`, it would make the whole file count, and nobody would learn
/// that the row is damaged (IN-AG-NO-SILENT-001).
fn error_lines_at(
  row: &rusqlite::Row<'_>,
  at: usize,
) -> rusqlite::Result<Option<Vec<crate::index::LineRange>>> {
  let Some(text) = row.get::<_, Option<String>>(at)? else {
    return Ok(None);
  };
  serde_json::from_str(&text).map(Some).map_err(|error| {
    rusqlite::Error::FromSqlConversionFailure(at, rusqlite::types::Type::Text, Box::new(error))
  })
}

fn upsert_index_row(conn: &rusqlite::Connection, r: &crate::index::Row) -> Result<(), StoreError> {
  conn.execute(
    "INSERT INTO index_file (path, corpus, lang, size, mtime, indexed_sha256, skipped_reason, symbols_version, unindexed_reason, error_lines)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
     ON CONFLICT (path) DO UPDATE SET
       corpus = excluded.corpus,
       lang = excluded.lang,
       size = excluded.size,
       mtime = excluded.mtime,
       -- **PRESERVED WHERE THE WRITER DID NOT SUPPLY ONE.** A survey
       -- stats files and does not read them, so it arrives with this
       -- unset for every row; taking it literally would erase, on every
       -- reconcile, the record of what the index actually holds. NULL
       -- from a writer means `I do not know`, and the column already has
       -- a way to say `nothing`: a row that has never been read has NULL
       -- here and no writer has claimed otherwise.
       indexed_sha256 = COALESCE(excluded.indexed_sha256, index_file.indexed_sha256),
       skipped_reason = excluded.skipped_reason,
       -- Preserved for the same reason: only a pass that read the file knows
       -- which extractor wrote its symbols.
       symbols_version = COALESCE(excluded.symbols_version, index_file.symbols_version),
       -- **NOT A COALESCE, BECAUSE NULL HERE CAN BE AN ANSWER**:
       -- from a pass that read the file, NULL says that its parse was whole.
       -- A writer that read the file sends its extractor version, so that
       -- version says which of the two a NULL means.
       unindexed_reason = CASE WHEN excluded.symbols_version IS NULL
         THEN index_file.unindexed_reason ELSE excluded.unindexed_reason END,
       -- The same rule, for the same reason: the lines go with the reason.
       error_lines = CASE WHEN excluded.symbols_version IS NULL
         THEN index_file.error_lines ELSE excluded.error_lines END,
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    params![
      r.path,
      r.corpus,
      r.lang,
      r.size as i64,
      r.mtime,
      r.indexed_sha256,
      r.skipped_reason,
      r.symbols_version,
      r.unindexed_reason,
      r.error_lines
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?,
    ],
  )?;
  Ok(())
}

/// THE ONE PLACE A PROSE SECTION BECOMES A ROW.
fn insert_doc_section(conn: &rusqlite::Connection, s: &DocSection) -> Result<(), StoreError> {
  conn.execute(
    "INSERT INTO doc_sections (owner_type, owner_id, file, seq, heading, level, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    params![
      s.owner_type,
      s.owner_id,
      s.file,
      s.seq as i64,
      s.heading,
      s.level as i64,
      s.body,
    ],
  )?;
  Ok(())
}

/// THE ONE PLACE A SOURCE SECTION BECOMES A ROW.
fn insert_src_section(
  conn: &rusqlite::Connection,
  s: &crate::index::source::Section,
) -> Result<(), StoreError> {
  conn.execute(
    "INSERT INTO src_sections (path, seq, start_line, end_line, kind, name, name_parts, body)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    params![
      s.path,
      s.seq as i64,
      s.start_line as i64,
      s.end_line as i64,
      s.kind,
      s.name,
      s.name_parts,
      s.body,
    ],
  )?;
  Ok(())
}

/// THE ONE PLACE A SYMBOL BECOMES A ROW, for the rebuild and for each piece of
/// a refresh. The statement is prepared once for all of `symbols`, because a
/// piece can carry thousands of them.
fn insert_symbols(
  conn: &rusqlite::Connection,
  symbols: &[crate::index::symbols::Symbol],
) -> Result<(), StoreError> {
  let mut insert = conn.prepare_cached(
    "INSERT INTO symbols (path, lang, name, kind, start_line, end_line, subkind, container,
       container_kind, trait_name, arity, arity_min, qualifier, level, name_line, name_col)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
  )?;
  for s in symbols {
    insert.execute(params![
      s.path,
      s.lang,
      s.name,
      s.kind.as_str(),
      s.span.start_line as i64,
      s.span.end_line as i64,
      s.subkind,
      s.container,
      s.container_kind,
      s.trait_name,
      s.arity,
      s.arity_min,
      s.qualifier,
      s.level,
      s.name_at.map(|at| at.line),
      s.name_at.map(|at| at.column),
    ])?;
  }
  Ok(())
}

/// The writer lock, held across work that has to land with no other
/// connection's commit in between (issue `0441`). Taken by
/// [`Store::hold_unless_moved`].
///
/// **DROPPED WITHOUT [`Held::release`], IT ROLLS BACK**, so a failure between
/// taking the lock and releasing it records nothing: the transaction's own
/// guarantee rather than a second one.
pub struct Held<'a> {
  tx: rusqlite::Transaction<'a>,
}

impl Held<'_> {
  /// Record landed files in the file index under the held lock -- the write
  /// [`Store::record_file_entries`] makes in a transaction of its own.
  pub fn record_file_entries(&self, entries: &[FileEntry]) -> Result<(), StoreError> {
    upsert_file_entries(&self.tx, entries)
  }

  /// Take the committed event files the log does not hold, under the held
  /// lock -- the write [`Store::ingest_events`] makes in a transaction of its
  /// own (ST0078 P1).
  pub fn ingest_events(&self, events: &[Envelope]) -> Result<Vec<String>, StoreError> {
    insert_absent_events(&self.tx, events)
  }

  /// Replace the whiteboard tables with `boards` under the held lock -- the
  /// write [`Store::replace_boards`] makes in a transaction of its own (issue
  /// 0554 (a)). The restore is a diff, so a row it leaves alone keeps its id.
  pub fn restore_boards(self, boards: &[Board]) -> Result<Self, StoreError> {
    let mut w = WbWrite {
      tx: self.tx,
      moved: 0,
    };
    w.restore(boards)?;
    Ok(Self { tx: w.tx })
  }

  /// Commit what was recorded and let the next writer in.
  pub fn release(self) -> Result<(), StoreError> {
    self.tx.commit()?;
    Ok(())
  }
}

/// Insert each envelope whose id the log does not hold, through
/// [`Store::write_event`] with the envelope's own stamp, and return the ids
/// inserted. An id the log holds is skipped, never compared: the row is the
/// record this machine holds.
fn insert_absent_events(
  conn: &rusqlite::Connection,
  events: &[Envelope],
) -> Result<Vec<String>, StoreError> {
  let mut taken = Vec::new();
  for e in events {
    let held: bool = conn.query_row(
      "SELECT EXISTS (SELECT 1 FROM event_log WHERE id = ?1)",
      params![e.id],
      |row| row.get(0),
    )?;
    if !held {
      Store::write_event(conn, e, Stamp::CarriedFromTheExtract)?;
      taken.push(e.id.clone());
    }
  }
  Ok(taken)
}

fn upsert_file_entries(
  tx: &rusqlite::Transaction<'_>,
  entries: &[FileEntry],
) -> Result<(), StoreError> {
  for e in entries {
    tx.execute(
      "INSERT INTO file_index (path, size, mtime, sha256, state, findings) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
       ON CONFLICT (path) DO UPDATE SET
         size = excluded.size,
         mtime = excluded.mtime,
         sha256 = excluded.sha256,
         state = excluded.state,
         findings = excluded.findings,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
      params![
        e.path,
        e.size as i64,
        e.mtime,
        e.sha256,
        enum_str(&e.state),
        serde_json::to_string(&e.findings)?,
      ],
    )?;
  }
  Ok(())
}

pub struct Store {
  conn: Connection,
  /// Where this store LIVES, or `None` for an in-memory one.
  ///
  /// **KEPT BECAUSE A SECOND CONNECTION NEEDS IT** (WP-17). `init` already took
  /// the path and used it only to name the store in a refusal, so the one fact
  /// a reader-opener requires was read and dropped. The read-only door asks
  /// THIS type to open its own second connection rather than rebuilding the
  /// path itself: a second opener is a divergent copy of how this store is
  /// opened, and the two would disagree the first time either moved.
  path: Option<std::path::PathBuf>,
  /// How many loads-from-canon are open on this store right now.
  ///
  /// **Re-entrancy, because the operation that must be recorded is not the one
  /// that writes.** `Facade::sync_from_disk` calls `ingest::resync`, which
  /// rebuilds the store, and then does more work that can still refuse. If the
  /// inner call closed the record, the outer refusal would land on a store
  /// whose history said `succeeded` -- the exact silence this table exists to
  /// break, arrived at through the machinery built to break it.
  ///
  /// So the OUTERMOST open load owns the row, and an inner one joins it.
  ingest_depth: u32,
  /// The row the outermost open load is recording into.
  ingest_attempt: Option<i64>,
  /// Every event this store has written and COMMITTED since the last
  /// [`Store::take_landed_events`], carrying the stamp the database gave it.
  ///
  /// **THE ONE PLACE THE FACADE LEARNS WHICH EVENTS NEED A FILE** (ST0078 P1).
  /// `write_event` is the only place an envelope becomes a row, and it is
  /// reached from four doors -- a mutation, a whiteboard write, a disk act and
  /// `init` -- so collecting here means a door added later is covered without
  /// remembering to be. An envelope is pushed only once its transaction has
  /// committed, because a file for an event the store rolled back would be a
  /// record of something that did not happen. `RefCell` because
  /// [`Store::append_event`] writes through `&self`.
  landed_events: std::cell::RefCell<Vec<Envelope>>,
  /// What [`Store::open`]'s birth of `intent/.cache` did about Dropbox, until
  /// [`Store::take_cache_marking`] takes it (ST0083 WP-07).
  cache_marking: Option<crate::dropbox::Marking>,
}

/// Everything ONE mutation changes, written in ONE transaction.
///
/// Grouped into a struct rather than passed as six arguments because the whole
/// point is that they are indivisible: under D01 as reversed, the DB is the
/// truth, so a mutation that recorded the entity and lost its envelope would
/// be an unaudited change to the source of truth -- and AC-04.5 requires the
/// envelope end to end. Before this they were three separate calls, one of
/// which did not open a transaction at all.
/// How a backup attempt ended.
///
/// Named rather than a `bool`, for the reason `Stamp` is: `finish(id, true)`
/// at a call site says nothing about which world it is in, and the two worlds
/// are "a snapshot exists" and "a snapshot was supposed to exist".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotOutcome {
  Ok,
  Failed,
}

/// One recorded backup attempt.
///
/// `path` and `bytes` are optional because a row exists from the moment the
/// attempt STARTS -- an attempt that died before producing a file is a real
/// record with nothing to point at, and that is the state this table was added
/// to make visible.
#[derive(Debug, Clone)]
pub struct SnapshotRecord {
  pub id: i64,
  pub path: Option<String>,
  pub bytes: Option<u64>,
  /// `attempted` · `ok` · `failed`.
  pub outcome: String,
  pub detail: Option<String>,
  pub taken_at: String,
}

/// Failed backup attempts since the newest good snapshot.
///
/// **A COUNT AND THE NEWEST REASON, WHICH IS WHAT A REPORT NEEDS AND ALL OF
/// IT.** The count says whether this is a blip or a pattern; the newest detail
/// says what to fix. Every failure's detail would be a log, and `intent backup
/// --list` is already the place that prints one.
///
/// **`attempts: 0` IS A VALUE, NOT AN ABSENCE.** *Nothing has failed since the
/// last good backup* is a real and useful answer -- it is what a healthy store
/// says -- so this is not an `Option`. The distinction this subsystem's surface
/// notes draw at `keys.4.note` is between a setting that is unset and one set
/// to zero; here zero was measured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAttempts {
  /// How many attempts have failed since the newest good snapshot -- or ever,
  /// if there has never been a good one.
  pub attempts: u32,
  /// What the newest of those failures recorded, if it recorded anything.
  ///
  /// `None` when there are no failures, and ALSO when the newest failure
  /// stored no detail. **Those are the same to a reporter** -- both mean
  /// there is no reason to print -- which is why they are not distinguished
  /// here; `attempts` already carries whether any failure happened.
  pub newest_detail: Option<String>,
}

/// How a load from canon ended (AC-03.13).
///
/// Named rather than a `bool` for the reason `Stamp` and [`SnapshotOutcome`]
/// are: the two worlds here are "the store now holds what canon holds" and "the
/// store is older than the canon beside it", and a `true` at a call site says
/// neither.
///
/// **There is no `Attempted` variant, and its absence is the mechanism.** That
/// value is written by [`Store::begin_ingest`] and spelled by no caller, so it
/// can only ever mean "nothing reported an outcome" -- a crash, a panic, a
/// process killed mid-rebuild. A caller able to write it could report the
/// unfinished state deliberately, and then an unfinished state would stop being
/// evidence of anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestOutcome {
  Succeeded,
  Refused,
}

impl IngestOutcome {
  fn as_str(self) -> &'static str {
    match self {
      Self::Succeeded => "succeeded",
      Self::Refused => "refused",
    }
  }
}

/// One recorded load of canon into this store.
///
/// `detail` is optional because a row exists from the moment the load STARTS,
/// and an attempt that died before anything could describe it is a real record
/// with nothing to say -- which is the state this table was added to make
/// visible.
#[derive(Debug, Clone)]
pub struct IngestRecord {
  pub id: i64,
  /// `attempted` · `succeeded` · `refused`.
  pub outcome: String,
  pub detail: Option<String>,
  pub started_at: String,
  pub updated_at: String,
}

impl IngestRecord {
  /// **The single home of what counts as a finished, accepted load.**
  ///
  /// Spelled once rather than at each reader, so the egest guard and `doctor`
  /// cannot come to disagree about whether `attempted` is good enough.
  ///
  /// It tests for SUCCESS rather than against failure, and that is the whole
  /// safety of it: `attempted`, and any string a future rung might add, read
  /// false. A `!= "refused"` test would call a crashed load healthy, and a
  /// crashed load leaves exactly the stale store AC-03.13 is about.
  pub fn succeeded(&self) -> bool {
    self.outcome == IngestOutcome::Succeeded.as_str()
  }
}

/// What the database stored for one thread's DOMAIN dates.
///
/// Handed back from the write rather than predicted before it, which is the
/// whole of D42 at this seam: the caller had no time to give, so the only way
/// it can know the date is to be told by the write that set it.
#[derive(Debug, Clone)]
pub struct ThreadDates {
  pub id: crate::id::ThreadId,
  pub created: String,
  pub completed: Option<String>,
}

/// What the database stored for one issue's DOMAIN dates.
///
/// **Separate from [`ThreadDates`] rather than a generic pair, because the two
/// second dates are different facts.** A thread's `completed` and an issue's
/// `closed` are both "the day it stopped being open" and they belong to
/// different entities with different keys, so one struct carrying `id: String`
/// would force an issue's number through a string and lose the type that makes
/// the call sites unmixable.
#[derive(Debug, Clone)]
pub struct IssueDates {
  pub number: crate::id::IssueId,
  pub created: String,
  pub closed: Option<String>,
}

/// Every domain date a mutation's writes actually landed, by entity kind (D42).
///
/// **This exists because `issues` was the second entity to carry domain dates
/// and the channel only had room for the first.** `commit_mutation` returned
/// `Vec<ThreadDates>`, so an issue created by a mutation had no way to tell the
/// caller what date the database put on it -- and the caller renders the
/// committed extract from what it holds. The extract would have carried the
/// empty string it handed in while truth carried the date, which is truth and
/// its projection disagreeing on the one field neither of them can recompute.
#[derive(Debug, Clone, Default)]
pub struct StoredDates {
  pub threads: Vec<ThreadDates>,
  pub issues: Vec<IssueDates>,
  /// The stamp the database put on THIS mutation's event.
  ///
  /// **The third arm, and the doc above predicted it.** `issues` was the second
  /// entity to carry a domain date and the channel only had room for the first;
  /// a fiat close is the third case, and it is not an entity date at all -- it
  /// is a value nested inside a criterion's state, which no column can fill.
  ///
  /// `Store::write_event` has always RETURNED the stamp it wrote, precisely
  /// because "the caller has no other way to learn it and must never compute
  /// it". `commit_mutation` discarded that return for as long as nothing needed
  /// it. Carrying it here is what lets `FiatRecord.at` obey D42 by the same
  /// mechanism `threads.created` does, rather than by a clock read in Rust.
  ///
  /// **One stamp per mutation is the CORRECT semantics for a cascade, not a
  /// simplification of it.** A fiat close that reaches an ancestor and its
  /// children is one act at one instant recorded by one event, so every row it
  /// closes sharing that event's time is what actually happened.
  pub event_ts: String,
}

#[derive(Clone, Copy)]
pub struct Mutation<'a> {
  pub threads: &'a [&'a Thread],
  pub issues: &'a [&'a Issue],
  pub removed_threads: &'a [crate::id::ThreadId],
  pub removed_issues: &'a [crate::id::IssueId],
  /// The entities this mutation brings into EXISTENCE, as opposed to changes
  /// it makes to entities that already have rows.
  ///
  /// Diffed by the caller against the canon it loaded, never declared by the
  /// verb -- see [`Door`]. Anything named here is written through
  /// [`Door::Create`], so the DATABASE decides, inside this transaction,
  /// whether the key was really free (issue 0131).
  pub created_threads: &'a [crate::id::ThreadId],
  pub created_issues: &'a [crate::id::IssueId],
  /// The stored records this mutation's changes were DERIVED FROM, for the
  /// entities it is CHANGING rather than creating (issue 0206).
  ///
  /// **THIS IS THE OTHER HALF OF [`Door`], and the split is exact.** A create
  /// asks the database whether the key was free; a change asks it whether the
  /// record still says what the writer thought it said. Anything named in
  /// `created_*` has no prior copy by definition and appears in neither of
  /// these.
  ///
  /// Diffed by the caller against the canon it loaded, never declared by the
  /// verb -- the same rule `created_threads` states, for the same reason.
  pub expected_threads: &'a [&'a Thread],
  pub expected_issues: &'a [&'a Issue],
  /// What this mutation did to the prose index: the sections of the records it
  /// changed, and no other record's (issue Ic29ed93).
  pub prose: &'a ProseChange,
  /// The events this mutation records, written inside its own transaction.
  ///
  /// **A SLICE RATHER THAN ONE, BECAUSE A FIAT CASCADE MOVES SEVERAL ENTITIES IN
  /// ONE HUMAN ACT AND EACH MOVE OWES AN EVENT** (vc's ruling, 2026-08-30). The
  /// alternative -- one event for the whole cascade -- is not merely less
  /// detailed: a consumer replaying the log would get a thread closed and
  /// children sitting in states nothing in the log explains, so **replay would
  /// produce an estate that differs from the real one.**
  ///
  /// **They ride in ONE transaction for the same reason the envelope and the rows
  /// always have.** N transactions would put a window between the ancestor's
  /// close and its children's, and a cascade interrupted there is exactly the
  /// state-without-an-event defect one layer along.
  ///
  /// The FIRST is the mutation's own subject; the rest are what it reached.
  pub envelopes: &'a [&'a Envelope],
  /// Project-level state this mutation also sets, inside the same transaction.
  ///
  /// **THE POINT IS THE WORD `also`.** AC-14.7 requires that a flush's history
  /// and its state cannot land separately, and until 2026-08-27 they could:
  /// `todo_flush` committed the event through this door and then wrote the
  /// watermark through a second, unwrapped statement afterwards. Two
  /// transactions, in that order, with a window between them -- so a failure
  /// there left a `todo.flush` in the log that no cutoff reflected, and
  /// AC-14.2 had deliberately removed the fallback that would have hidden it.
  pub project_state: ProjectStateEdit,
}

/// Whether a write is a CREATE or a CHANGE.
///
/// **NOT A READER OF THE OP STRING**, for exactly the reason [`ProjectStateEdit`]
/// is not: the op vocabulary already has two consumers that fail in opposite
/// directions, and inferring the door from `op.ends_with(".add")` would be a
/// third table to forget a member in. `intent st new` and `intent issues add`
/// are not the only ways a row comes into existence.
///
/// It is DIFFED against the canon the facade loaded -- an entity `next` holds
/// and the loaded canon does not is a create -- which is the same rule
/// `apply_with_state` already uses to decide what gets WRITTEN, and it is
/// chosen there over a caller-supplied list for a stated reason: a declaration
/// can name the wrong id, and comparing cannot forget.
///
/// **THE STALE-READ CASE RESOLVES THE RIGHT WAY, AND THAT IS THE POINT.** If
/// the loaded canon is out of date and the key was taken since, the diff still
/// says `Create`, the constraint still fires, and the caller gets a refusal --
/// which is the correct answer to "I thought this number was free". The
/// alternative reading of a stale canon is the defect itself.
///
/// The distinction is not cosmetic -- it selects the SQL. `Change` upserts,
/// because `issues close` clones canon, edits one field and writes the whole
/// row back. `Create` uses a plain INSERT, so a key that already exists raises
/// the UNIQUE constraint and the write is refused.
///
/// **WHY THE CONSTRAINT AND NOT A PRECEDING `SELECT`.** A check-then-write has
/// a window, and a window is the defect: issue 0131 records two nodes filing
/// concurrently, both told `created: ...0126.json`, one filing gone with
/// nothing reporting it. The constraint is evaluated by the database as part of
/// the insert, so there is no gap for a second writer to arrive in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
  /// This write brings the row into existence. An existing key REFUSES.
  Create,
  /// This write changes a row that already exists (or restores one from the
  /// extract). Upserts.
  Change,
}

/// Project-level state a mutation carries alongside its rows.
///
/// **AN EXPLICIT PARAMETER RATHER THAN A THIRD READER OF THE OP STRING.** The
/// obvious implementation is for the mutation path to notice `op ==
/// "todo.flush"` and act, and that is exactly the shape vc's Highlander finding
/// F1 is about: the op vocabulary already has two consumers that fail in
/// opposite directions, and a third would be one more table to forget a member
/// in. The caller knows what it is doing; it says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectStateEdit {
  /// The ordinary case: rows and an event, nothing project-level.
  Unchanged,
  /// Set the DONE cutoff to the moment this transaction commits.
  ///
  /// **THE DATABASE STAMPS IT (D42), so no clock is read in this process** --
  /// the same rule the event log's `ts` DEFAULT follows, for the same reason.
  ///
  /// Second resolution rather than the log's milliseconds, because this value
  /// is compared against `Thread.completed`, which is a DATE, and is read and
  /// retyped by people. **It is not derived from the flush EVENT**: deriving it
  /// would put a cutoff back in the log, which is the one thing this table
  /// exists to stop.
  SetTodoWatermark,
}

/// Rows left on a board whose node is not on the roster: what a hand `DELETE`
/// on `wb_node` leaves behind, and what a restore removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WbOrphans {
  pub node: String,
  pub items: usize,
  /// The messages the node SENT, which are its board's (issue 0612).
  pub messages: usize,
  /// The node's marks on messages it handled.
  pub marks: usize,
}

/// One message as `wb edit message` addresses it (issue 0523): the row it is,
/// what it says, and the stamp its inbox heading renders.
///
/// **`id` IS THIS STORE'S ROW NUMBER AND NEVER LEAVES IT.** It names the row a
/// write updates inside one call, and nothing records it: a message's durable
/// address is its recipient, its heading's minute and its place within that
/// minute, all of which a rebuilt store gives back unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRow {
  pub id: i64,
  pub body: String,
  pub recorded_at: String,
  /// Set when its sender archived it (issue 0627). An archived message keeps
  /// its place, so an address counted over these rows never moves.
  pub archived_at: Option<String>,
}

/// One message an archive moved (issue 0627): its id, the one key across
/// clones, its recipient and the stamp its inbox heading rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivedMessage {
  pub mid: String,
  pub recipient: String,
  pub recorded_at: String,
}

/// One whiteboard verb's writes, inside the transaction that records it.
///
/// **THE ONLY DOOR A BOARD ROW IS WRITTEN THROUGH** (issues 0411 and 0415).
/// A verb gets one from [`Store::wb_write`], which takes the verb's envelope
/// before it hands this over, and a restore from [`Store::replace_boards`],
/// whose act the sync records. Every writer lives here rather than on
/// [`Store`], so a verb's board write with no `wb.*` event beside it is not a
/// thing a caller can spell. Until
/// 2026-09-16 these writers sat on the store itself, logged nothing and moved
/// no `updated_at`, and the store could say what a board row held but never
/// who wrote it or that it had changed since insert.
///
/// **`moved` IS WHAT DECIDES WHETHER ANYTHING HAPPENED.** Each writer adds the
/// rows its statement changed, and a verb that moved none commits nothing and
/// records nothing -- the claim already held, the inbox already clear -- because
/// an event beside a report that nothing moved would contradict it.
///
/// **`updated_at` IS SET AS A VALUE BY EVERY STATEMENT THAT CHANGES A ROW**,
/// read from the clock at the write the way `recorded_at` is, and never left
/// to the column default: that default fires only at an insert, which is the
/// one moment the column already had right.
pub struct WbWrite<'a> {
  tx: rusqlite::Transaction<'a>,
  moved: usize,
}

impl WbWrite<'_> {
  /// Register the node roster: one `wb_node` row per participant, with no
  /// items and no messages.
  ///
  /// **THE CLOCK IS READ BY THE DATABASE AT THE WRITE, AS A VALUE AND NEVER AS
  /// A COLUMN DEFAULT.** Those are different mechanisms with the same spelling
  /// and only one of them is safe here: a default fires again on every
  /// re-insert, and a disk-to-db resync re-inserts every row, so the whole
  /// board would be re-stamped on each sync -- history rewritten silently and
  /// indistinguishably from a correct value. Written as a value it fires once,
  /// here, and [`Store::replace_boards`] carries the result forward verbatim.
  /// No caller supplies a time, which is the other half of the same rule.
  ///
  /// `heartbeat_at` takes the same instant: a registered node has not reported
  /// itself alive yet, and inventing an earlier time for it would be the
  /// fabrication this model exists to make impossible.
  ///
  /// Idempotent by moniker, so registering twice is not two rows -- but an
  /// existing row is LEFT ALONE rather than refreshed, because the roster is
  /// the starting state and everything after it belongs to whoever wrote it.
  ///
  /// **`migrated` SAYS WHETHER THE ROW IS THE BOARD.** A node named from its
  /// arguments has no hand-authored board, so its row is stamped migrated at
  /// the insert; a node read off its header is not, until `wb migrate` carries
  /// the markdown the header sits on.
  pub fn register_nodes(
    &mut self,
    nodes: &[(String, String, String)],
    migrated: bool,
  ) -> Result<usize, StoreError> {
    let mut written = 0;
    for (moniker, name, role) in nodes {
      written += self.tx.execute(
        "INSERT INTO wb_node (moniker, name, role, session_id, heartbeat_at, status, focus, \
         claims, recorded_at, authored_at, updated_at, migrated_at) \
         SELECT ?1, ?2, ?3, NULL, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 'paused', '', '[]', \
         strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), NULL, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
         CASE WHEN ?4 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END \
         WHERE NOT EXISTS (SELECT 1 FROM wb_node WHERE moniker = ?1)",
        params![moniker, name, role, migrated],
      )?;
    }
    self.moved += written;
    Ok(written)
  }

  /// Stamp a node's heartbeat from the clock at the write.
  ///
  /// **NO CALLER SUPPLIES THE TIME, HERE LEAST OF ALL.** A heartbeat is the one
  /// field whose whole meaning is "this node was alive at this moment", so a
  /// caller-supplied value would be the fabricated stamp with the model's
  /// blessing. The database reads the clock as a VALUE, never as a column
  /// default, for the reason the tables record.
  pub fn touch(&mut self, node: &str) -> Result<(), StoreError> {
    self.moved += self.tx.execute(
      "UPDATE wb_node SET heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE moniker = ?1",
      params![node],
    )?;
    Ok(())
  }

  /// A node picking up: its status, its heartbeat, and the session and focus
  /// it names, in one statement.
  ///
  /// **AN UNNAMED SESSION OR FOCUS KEEPS WHAT THE ROW HOLDS.** A pickup that
  /// says nothing about its focus has not said the focus is empty, and writing
  /// it empty would erase the one line a peer reads to know what this node is
  /// on. The clock is read as a value, as [`Self::touch`] reads it.
  pub fn pick_up(
    &mut self,
    node: &str,
    status: &str,
    session_id: Option<&str>,
    focus: Option<&str>,
  ) -> Result<(), StoreError> {
    self.moved += self.tx.execute(
      "UPDATE wb_node SET status = ?2, session_id = coalesce(?3, session_id), \
       focus = coalesce(?4, focus), heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE moniker = ?1",
      params![node, status, session_id, focus],
    )?;
    Ok(())
  }

  /// Set a node's name and role, for `wb register --correct` and nothing else.
  pub fn set_identity(&mut self, node: &str, name: &str, role: &str) -> Result<(), StoreError> {
    self.moved += self.tx.execute(
      "UPDATE wb_node SET name = ?2, role = ?3, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE moniker = ?1",
      params![node, name, role],
    )?;
    Ok(())
  }

  /// Set or remove the remit a project set for a seat, for `wb remit` and
  /// nothing else (ST0092 WP-03). `None` removes it, and the seat then shows
  /// its profile's default.
  pub fn set_remit(&mut self, node: &str, remit: Option<&str>) -> Result<bool, StoreError> {
    let moved = self.tx.execute(
      "UPDATE wb_node SET remit = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE moniker = ?1 AND remit IS NOT ?2",
      params![node, remit],
    )?;
    self.moved += moved;
    Ok(moved > 0)
  }

  /// Retire a node from the roster, or reinstate it with `None` (ST0092 WP-04):
  /// `wb retire`, `wb init --change`, and `wb register` of a retired moniker.
  /// Both columns move together, and an unchanged state moves nothing.
  pub fn set_retired(
    &mut self,
    node: &str,
    retired: Option<&crate::model::WbRetired>,
  ) -> Result<bool, StoreError> {
    let at = retired.map(|r| r.at.as_str());
    let reason = retired.map(|r| r.reason.as_str());
    let moved = self.tx.execute(
      "UPDATE wb_node SET retired_at = ?2, retired_reason = ?3, \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE moniker = ?1 AND (retired_at IS NOT ?2 OR retired_reason IS NOT ?3)",
      params![node, at, reason],
    )?;
    self.moved += moved;
    Ok(moved > 0)
  }

  /// Record the board's team declaration, for `wb init` and the ingest of its
  /// canon file (ST0092 WP-03). A declaration equal to the one held moves no
  /// row.
  pub fn set_declaration(&mut self, d: &crate::model::TeamDeclaration) -> Result<(), StoreError> {
    let layers = serde_json::to_string(&d.layers)?;
    self.moved += self.tx.execute(
      "INSERT INTO wb_declaration (id, base, layers, mediator, human, readme_baseline) \
       VALUES (1, ?1, ?2, ?3, ?4, ?5) \
       ON CONFLICT (id) DO UPDATE SET base = ?1, layers = ?2, mediator = ?3, human = ?4, \
       readme_baseline = ?5, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE base IS NOT ?1 OR layers IS NOT ?2 OR mediator IS NOT ?3 OR human IS NOT ?4 \
       OR readme_baseline IS NOT ?5",
      params![d.base, layers, d.mediator, d.human, d.readme_baseline],
    )?;
    Ok(())
  }

  /// Make the board's team declaration the one given, or none: what a warm and
  /// a restore write of it.
  fn restore_declaration(
    &mut self,
    declaration: Option<&crate::model::TeamDeclaration>,
  ) -> Result<(), StoreError> {
    match declaration {
      Some(d) => self.set_declaration(d)?,
      None => self.moved += self.tx.execute("DELETE FROM wb_declaration", [])?,
    }
    Ok(())
  }

  /// Set a node's status.
  pub fn set_status(&mut self, node: &str, status: &str) -> Result<(), StoreError> {
    self.moved += self.tx.execute(
      "UPDATE wb_node SET status = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE moniker = ?1",
      params![node, status],
    )?;
    Ok(())
  }

  /// Carry one node's HEADER BLOCK off its hand-authored board, for `wb
  /// migrate` and for nothing else.
  ///
  /// **THE SERVICE STAMPS TAKE THE INGEST INSTANT AND THE BOARD'S CLAIM GOES TO
  /// `authored_at`**, which is the ruling that resolves AC-14.4 against AC-14.9:
  /// a migration run through the ordinary API turns every historical stamp into
  /// `now` and loses the claim, and one run around the API puts a hole in the
  /// refusal on its first day. So `heartbeat_at` is re-read from the clock here
  /// -- what a board CLAIMED about its own liveness is the value we know may be
  /// invented -- while that claim survives verbatim beside it.
  ///
  /// `recorded_at` is left exactly as registration wrote it: that is when this
  /// node entered the model, and a migration is not a second birth.
  #[allow(clippy::too_many_arguments)]
  pub fn carry_header(
    &mut self,
    node: &str,
    name: &str,
    role: &str,
    session_id: Option<&str>,
    status: &str,
    focus: &str,
    claims: &[String],
    authored_at: Option<&str>,
  ) -> Result<(), StoreError> {
    self.moved += self.tx.execute(
      "UPDATE wb_node SET name = ?2, role = ?3, session_id = ?4, status = ?5, focus = ?6, \
       claims = ?7, heartbeat_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), authored_at = ?8, \
       migrated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE moniker = ?1",
      params![
        node,
        name,
        role,
        session_id,
        status,
        focus,
        serde_json::to_string(claims)?,
        authored_at
      ],
    )?;
    Ok(())
  }

  /// Move one live item to archived, and say whether it moved.
  ///
  /// **ARCHIVED IS A STATE AND NEVER A DELETION.** The row keeps its `seq` and
  /// its text, so what an item said stays readable after it stops counting
  /// against the bound -- which is what lets the bound be enforced by refusal
  /// without costing anybody their record.
  pub fn archive_item(&mut self, node: &str, kind: &str, seq: u32) -> Result<bool, StoreError> {
    let moved = self.tx.execute(
      "UPDATE wb_item SET state = 'archived', archived_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE node = ?1 AND kind = ?2 AND seq = ?3 AND state = 'live'",
      params![node, kind, seq],
    )?;
    self.moved += moved;
    Ok(moved > 0)
  }

  /// Replace one item's text, live or archived, and say whether it moved
  /// (issue 0523).
  ///
  /// **THE ADDRESS IS THE ONE [`Self::archive_item`] TAKES, AND THE STATE IS
  /// NOT PART OF IT.** An archived row keeps its text and its board still
  /// carries it, so a text that must not be committed is as present in an
  /// archived row as in a live one. The text already held moves nothing, which
  /// is what lets the verb report it unchanged.
  ///
  /// **A TEXT THAT MOVED STAMPS `edited_at`** (issue 0525), from the clock at
  /// the write like every other stamp here, so the item renders `(edited)`
  /// whichever of the edit's two cases carried it.
  pub fn set_item_text(
    &mut self,
    node: &str,
    kind: &str,
    seq: u32,
    text: &str,
  ) -> Result<bool, StoreError> {
    let moved = self.tx.execute(
      "UPDATE wb_item SET text = ?4, edited_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE node = ?1 AND kind = ?2 AND seq = ?3 AND text <> ?4",
      params![node, kind, seq, text],
    )?;
    self.moved += moved;
    Ok(moved > 0)
  }

  /// Replace the body of each of these messages, handled or live, and say how
  /// many moved (issue 0523). One edit of an announce names every copy, and a
  /// body that moved stamps `edited_at`, as [`Self::set_item_text`] does.
  pub fn set_message_body(&mut self, ids: &[i64], body: &str) -> Result<usize, StoreError> {
    let mut moved = 0;
    for id in ids {
      moved += self.tx.execute(
        "UPDATE wb_message SET body = ?2, edited_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ?1 AND body <> ?2",
        params![id, body],
      )?;
    }
    self.moved += moved;
    Ok(moved)
  }

  /// Append one item to a node's board, and say which `seq` it was given.
  ///
  /// **`seq` IS ASSIGNED BY THE SERVICE AND NEVER BY A CALLER.** It is the
  /// board's within-kind ordering, and a caller-chosen one collides the moment
  /// two writes race -- the same reasoning that keeps the clock out of callers'
  /// hands one function down. It counts LIVE and ARCHIVED alike, so archiving an
  /// item never frees its number for reuse and a `seq` refers to one item for
  /// the life of the board.
  ///
  /// **`authored_at` IS A CLAIM THE CALLER CARRIES, NEVER A TIME THE CALLER
  /// CHOOSES, and it is `None` for every write but a migration's.** The service
  /// still reads the clock for `recorded_at` here, in this statement, as a value
  /// and never as a column default -- that half has no parameter and will not
  /// get one. What this takes is the stamp a hand-authored board's markdown
  /// PRINTED, verbatim, for the one door that has such a stamp to carry.
  ///
  /// **ONE INSERT PER TABLE, WHICH IS WHY THE PARAMETER IS HERE RATHER THAN IN A
  /// SECOND WRITER BESIDE IT.** A migration-only insert would be the second
  /// spelling of this row, free to drift on `seq`, on `state`, or on the
  /// clock-as-a-value rule, and the drift would be invisible because each door
  /// would be self-consistent.
  pub fn insert_item(
    &mut self,
    node: &str,
    kind: &str,
    text: &str,
    authored_at: Option<&str>,
  ) -> Result<u32, StoreError> {
    let next: i64 = self.tx.query_row(
      "SELECT coalesce(max(seq), 0) + 1 FROM wb_item WHERE node = ?1 AND kind = ?2",
      params![node, kind],
      |r| r.get(0),
    )?;
    self.moved += self.tx.execute(
      "INSERT INTO wb_item (node, kind, seq, text, state, archived_at, recorded_at, authored_at, \
       updated_at) \
       VALUES (?1, ?2, ?3, ?4, 'live', NULL, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?5, \
       strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
      params![node, kind, next, text, authored_at],
    )?;
    Ok(next as u32)
  }

  /// Replace one node's claims.
  ///
  /// **THE CLAIMS LIST IS REPLACED WHOLE RATHER THAN APPENDED TO**, because the
  /// caller has already read it to decide what it should become: an
  /// append-and-a-remove pair would be two doors holding one invariant, and the
  /// ordering between them would be the thing nobody tested.
  pub fn set_claims(&mut self, node: &str, claims: &[String]) -> Result<(), StoreError> {
    self.moved += self.tx.execute(
      "UPDATE wb_node SET claims = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE moniker = ?1",
      params![node, serde_json::to_string(claims)?],
    )?;
    Ok(())
  }

  /// Append one message to the SENDER's board, and say which id it was given.
  ///
  /// **THE ID IS MINTED HERE, ONE PER ROW, AND NEVER BY A CALLER** (issue
  /// 0612): it is the key a recipient's mark names in every clone, so it comes
  /// from the crate's one minter at the send, as an event's does.
  ///
  /// **NO CALLER SUPPLIES THE SERVICE'S STAMP, AND THERE IS NO PARAMETER FOR
  /// ONE.** The clock is read by the database at the write, as a VALUE and never
  /// as a column default -- a default fires again on every re-insert and a
  /// disk-to-db resync re-inserts every row, so the board would be re-stamped on
  /// each sync, which is history rewritten silently.
  ///
  /// **`authored_at` IS THE OTHER THING AND IS NOT AN EXCEPTION TO IT**: what
  /// the entry's `## (...)` heading CLAIMED, verbatim, `None` for everything
  /// born through this door live and non-null only on a migration's write. It is
  /// the field that deliberately carries the class of value the clock guard
  /// exists to refuse -- stamps measured fabricated, an hour out, and ordered
  /// before the message they answer -- so it is stored as text and never read as
  /// a time. See [`Self::insert_item`] for why the parameter sits on this
  /// writer rather than on a second one beside it.
  pub fn insert_message(
    &mut self,
    sender: &str,
    recipient: &str,
    body: &str,
    re: Option<&str>,
    fyi: bool,
    authored_at: Option<&str>,
  ) -> Result<String, StoreError> {
    let mid = crate::event::next_id()?;
    self.moved += self.tx.execute(
      "INSERT INTO wb_message (mid, sender, recipient, body, re, fyi, recorded_at, authored_at, \
       updated_at) \
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?7, \
       strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
      params![mid, sender, recipient, body, re, fyi, authored_at],
    )?;
    Ok(mid)
  }

  /// Mark every live message from `sender` to `recipient` handled, and say how
  /// many moved.
  ///
  /// **A MARK IS A ROW IN `wb_mark`, THE RECIPIENT'S, AND NOTHING ON THE
  /// MESSAGE MOVES** (issue 0612): the message is the sender's, so the clear
  /// writes only what the recipient's board carries.
  ///
  /// **THE COUNT IS WHAT MOVED, NOT WHAT WAS THERE.** Clearing an inbox that
  /// was already clear moves nothing, and reporting its size either way would
  /// say a write happened when none did -- the same rule `wb register` answers
  /// to.
  pub fn clear_inbox(&mut self, sender: &str, recipient: &str) -> Result<usize, StoreError> {
    let moved = self.tx.execute(
      "INSERT INTO wb_mark (mid, sender, recipient, handled_at, updated_at) \
       SELECT m.mid, m.sender, m.recipient, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       FROM wb_message m WHERE m.sender = ?1 AND m.recipient = ?2 \
       AND NOT EXISTS (SELECT 1 FROM wb_mark k WHERE k.mid = m.mid) ORDER BY m.mid",
      params![sender, recipient],
    )?;
    self.moved += moved;
    Ok(moved)
  }

  /// Archive what `sender` sent that its recipient has handled, and say what
  /// moved, in `mid` order (issue 0627): the one message on row `id` where it
  /// is given, every such message otherwise, to `recipient` alone where one is
  /// named.
  ///
  /// **THE SELECTION, THE HANDLED GATE AND THE WRITE ARE ONE STATEMENT.** A row
  /// moves only while a mark names its `mid` and it is not archived yet, and
  /// `RETURNING` says which rows did, so the event the verb records names
  /// exactly what moved. Archived is a state and never a deletion, as
  /// [`Self::archive_item`]'s is: the row keeps its body and its place.
  ///
  /// **ONE MESSAGE TO A RETIRED NODE MOVES UNHANDLED** (ST0092 WP-04,
  /// AC-04.3): nobody will ever mark it, so the one-message form takes it
  /// as its sender names it. The sweep still moves only what was handled, so
  /// a fold never archives a message its sender has not seen named.
  pub fn archive_messages(
    &mut self,
    sender: &str,
    recipient: Option<&str>,
    id: Option<i64>,
  ) -> Result<Vec<ArchivedMessage>, StoreError> {
    let mut stmt = self.tx.prepare(
      "UPDATE wb_message SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
       WHERE sender = ?1 AND (?2 IS NULL OR recipient = ?2) AND (?3 IS NULL OR id = ?3) \
       AND archived_at IS NULL \
       AND (EXISTS (SELECT 1 FROM wb_mark k WHERE k.mid = wb_message.mid) \
            OR (?3 IS NOT NULL AND EXISTS (SELECT 1 FROM wb_node n \
                WHERE n.moniker = wb_message.recipient AND n.retired_at IS NOT NULL))) \
       RETURNING mid, recipient, recorded_at",
    )?;
    let rows = stmt.query_map(params![sender, recipient, id], |row| {
      Ok(ArchivedMessage {
        mid: row.get(0)?,
        recipient: row.get(1)?,
        recorded_at: row.get(2)?,
      })
    })?;
    let mut moved = rows.collect::<Result<Vec<_>, _>>()?;
    moved.sort_by(|a, b| a.mid.cmp(&b.mid));
    self.moved += moved.len();
    Ok(moved)
  }

  /// Make the whiteboard tables hold `offered`, changing only the rows that
  /// differ (vc decision 22, issue 0414).
  ///
  /// **DELETE-MISSING, UPDATE-CHANGED, INSERT-NEW**, the pattern
  /// [`Store::replace_file_index`] already follows for the reason it gives: a
  /// row has durable identity across restores. It deleted every row and
  /// re-inserted the boards until 2026-09-16, which renumbered every item and
  /// message and restamped `updated_at` on all of them while the sync printed
  /// that nothing was overwritten. [`crate::model::board_changes`] decides what
  /// differs, by natural key, and the sync preview reports the same answer.
  ///
  /// **A CHANGED OR INSERTED ROW TAKES `updated_at` FROM THE CLOCK; EVERY OTHER
  /// STAMP IS CARRIED FROM THE BOARD**, because those are history and a restore
  /// is not the moment they happened. An inserted row takes the next id in the
  /// order the boards hold it; an inbox reads its messages in `mid` order, so
  /// that id orders nothing a reader sees (issue 0612).
  fn restore(&mut self, offered: &[Board]) -> Result<(), StoreError> {
    // **A ROW NO BOARD HYDRATES IS A ROW NO BOARD OFFERS, AND IT GOES FIRST.**
    // A row whose node is not on the roster never reaches `held`, so the diff
    // cannot name it, and the tables must still end holding exactly the
    // boards. Deleted before any insert, because a restore that brings the
    // moniker back would otherwise adopt rows it never offered. The sync
    // preview names these from the same read (vc, on bank 1). **A MESSAGE
    // HYDRATES ON ITS SENDER'S BOARD AND A MARK ON ITS RECIPIENT'S** (0612), so
    // a node off the roster takes its items, the messages it sent and its marks
    // with it, and this stays the only delete of a message.
    for orphan in Store::wb_orphans_on(&self.tx)? {
      self.moved += self
        .tx
        .execute("DELETE FROM wb_item WHERE node = ?1", params![orphan.node])?;
      self.moved += self.tx.execute(
        "DELETE FROM wb_message WHERE sender = ?1",
        params![orphan.node],
      )?;
      self.moved += self.tx.execute(
        "DELETE FROM wb_mark WHERE recipient = ?1",
        params![orphan.node],
      )?;
    }
    let held = Store::hydrate_boards_on(&self.tx)?;
    let item_ids = Store::wb_item_ids(&self.tx)?;
    let changes = crate::model::board_changes(&held, offered);
    let (was, now) = (BoardRows::of(&held), BoardRows::of(offered));
    // **A MESSAGE AND A MARK ARE THEIR `mid`, AND EACH TABLE IS DIFFED AGAINST
    // ITS OWN LIST** (0612): `wb_message` against every board's `sent`,
    // `wb_mark` against every board's `handled`. A mark whose message no board
    // carries is a row like any other, so nothing moves between tables.
    for change in &changes.sent {
      match *change {
        RowChange::Removed(h) => {
          self.moved += self.tx.execute(
            "DELETE FROM wb_message WHERE mid = ?1",
            params![was.sent[h].1.id],
          )?;
        }
        RowChange::Changed { offered, .. } => {
          let (sender, s) = now.sent[offered];
          self.moved += self.tx.execute(
            "UPDATE wb_message SET sender = ?2, recipient = ?3, body = ?4, re = ?5, fyi = ?6, \
             recorded_at = ?7, authored_at = ?8, edited_at = ?9, archived_at = ?10, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE mid = ?1",
            params![
              s.id,
              sender,
              s.recipient,
              s.body,
              s.re,
              i64::from(s.fyi),
              s.recorded_at,
              s.authored_at,
              s.edited_at,
              s.archived_at
            ],
          )?;
        }
        RowChange::Added(_) => {}
      }
    }
    for change in &changes.handled {
      match *change {
        RowChange::Removed(h) => {
          self.moved += self.tx.execute(
            "DELETE FROM wb_mark WHERE mid = ?1",
            params![was.handled[h].1.id],
          )?;
        }
        RowChange::Changed { offered, .. } => {
          let (recipient, k) = now.handled[offered];
          self.moved += self.tx.execute(
            "UPDATE wb_mark SET sender = ?2, recipient = ?3, handled_at = ?4, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE mid = ?1",
            params![k.id, k.sender, recipient, k.handled_at],
          )?;
        }
        RowChange::Added(_) => {}
      }
    }
    for change in &changes.items {
      match *change {
        RowChange::Removed(h) => {
          self.moved += self
            .tx
            .execute("DELETE FROM wb_item WHERE id = ?1", params![item_ids[h]])?;
        }
        RowChange::Changed { held, offered } => {
          let i = now.items[offered];
          self.moved += self.tx.execute(
            "UPDATE wb_item SET text = ?2, state = ?3, archived_at = ?4, recorded_at = ?5, \
             authored_at = ?6, edited_at = ?7, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
             WHERE id = ?1",
            params![
              item_ids[held],
              i.text,
              enum_str(&i.state),
              i.archived_at,
              i.recorded_at,
              i.authored_at,
              i.edited_at
            ],
          )?;
        }
        RowChange::Added(_) => {}
      }
    }
    for change in &changes.nodes {
      match *change {
        RowChange::Removed(h) => {
          self.moved += self.tx.execute(
            "DELETE FROM wb_node WHERE moniker = ?1",
            params![was.nodes[h].moniker],
          )?;
        }
        RowChange::Changed { offered, .. } => {
          let n = now.nodes[offered];
          self.moved += self.tx.execute(
            "UPDATE wb_node SET name = ?2, role = ?3, session_id = ?4, heartbeat_at = ?5, \
             status = ?6, focus = ?7, claims = ?8, recorded_at = ?9, authored_at = ?10, \
             migrated_at = ?11, remit = ?12, retired_at = ?13, retired_reason = ?14, \
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
             WHERE moniker = ?1",
            params![
              n.moniker,
              n.name,
              n.role,
              n.session_id,
              n.heartbeat_at,
              enum_str(&n.status),
              n.focus,
              serde_json::to_string(&n.claims)?,
              n.recorded_at,
              n.authored_at,
              n.migrated_at,
              n.remit,
              n.retired.as_ref().map(|r| r.at.as_str()),
              n.retired.as_ref().map(|r| r.reason.as_str()),
            ],
          )?;
        }
        RowChange::Added(_) => {}
      }
    }
    for change in &changes.nodes {
      if let RowChange::Added(o) = *change {
        let n = now.nodes[o];
        self.moved += self.tx.execute(
          "INSERT INTO wb_node (moniker, name, role, session_id, heartbeat_at, status, focus, \
           claims, recorded_at, authored_at, migrated_at, remit, retired_at, retired_reason, updated_at) \
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, \
           strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
          params![
            n.moniker,
            n.name,
            n.role,
            n.session_id,
            n.heartbeat_at,
            enum_str(&n.status),
            n.focus,
            serde_json::to_string(&n.claims)?,
            n.recorded_at,
            n.authored_at,
            n.migrated_at,
            n.remit,
            n.retired.as_ref().map(|r| r.at.as_str()),
            n.retired.as_ref().map(|r| r.reason.as_str()),
          ],
        )?;
      }
    }
    for change in &changes.items {
      if let RowChange::Added(o) = *change {
        let i = now.items[o];
        self.moved += self.tx.execute(
          "INSERT INTO wb_item (node, kind, seq, text, state, archived_at, recorded_at, \
           authored_at, edited_at, updated_at) \
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
          params![
            i.node,
            enum_str(&i.kind),
            i.seq,
            i.text,
            enum_str(&i.state),
            i.archived_at,
            i.recorded_at,
            i.authored_at,
            i.edited_at,
          ],
        )?;
      }
    }
    for change in &changes.sent {
      if let RowChange::Added(o) = *change {
        let (sender, s) = now.sent[o];
        self.moved += self.tx.execute(
          "INSERT INTO wb_message (mid, sender, recipient, body, re, fyi, recorded_at, \
           authored_at, edited_at, archived_at, updated_at) \
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, \
           strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
          params![
            s.id,
            sender,
            s.recipient,
            s.body,
            s.re,
            i64::from(s.fyi),
            s.recorded_at,
            s.authored_at,
            s.edited_at,
            s.archived_at,
          ],
        )?;
      }
    }
    for change in &changes.handled {
      if let RowChange::Added(o) = *change {
        let (recipient, k) = now.handled[o];
        self.moved += self.tx.execute(
          "INSERT INTO wb_mark (mid, sender, recipient, handled_at, updated_at) \
           VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
          params![k.id, k.sender, recipient, k.handled_at],
        )?;
      }
    }
    Ok(())
  }
}

/// The canon paths that show a store holds another checkout's records, not the
/// canon this checkout carries (issue 0739, cc's meaning of 2026-11-20): the
/// paths this checkout carries that the store holds no record for, and the
/// paths of records the store holds whose canon is gone from this checkout
/// although the file index shows it was on disk once. Empty when they agree.
///
/// **KEYED ON THE SET OF PATHS, NEVER THEIR BYTES**, so a peer's ordinary
/// write cannot trip it: a write commits the store before it projects the
/// disk, so a carried path the store lacks is not a write in flight, and a
/// held path the disk lacks with no file-index row is a peer's create still
/// landing. Bytes that moved are refused per record by the write's own
/// guards. **One write is the exception, and it is a known limit:** a
/// renumber (`st_move`, `issue_move`) moves its canon files BEFORE it lands
/// the store, so a write by another process in that window is refused, and
/// the same command run again passes. **No order of its steps closes the
/// window** (cc, 2026-11-20): landing the store first leaves the OLD canon
/// file on disk, no longer held, until the renumber removes it, and a peer is
/// refused the same way. Only a lock across processes would close it, which a
/// safe refusal that passes on a re-run does not warrant.
///
/// **PURE**: `held` is what [`crate::ingest::canon_paths_of`] gives for the
/// store's record ids, `carried` what it gives for this checkout's ids, and
/// `recorded` the file index's paths, all project-relative, so the layout has
/// one home and this compares only.
pub(crate) fn not_this_checkouts(
  held: &std::collections::BTreeSet<String>,
  carried: &std::collections::BTreeSet<String>,
  recorded: &std::collections::BTreeSet<String>,
) -> Vec<String> {
  carried
    .difference(held)
    .chain(
      held
        .difference(carried)
        .filter(|path| recorded.contains(*path)),
    )
    .cloned()
    .collect()
}

impl Store {
  /// How long a contended write waits before it is refused (issue `0152`).
  ///
  /// **SET EXPLICITLY, AND SETTING IT TO THE NUMBER WE ALREADY HAD IS NOT A
  /// NO-OP.** `rusqlite` 0.40.2 calls `sqlite3_busy_timeout(db, 5000)` on every
  /// open, in `inner_connection.rs:118`. Nothing in this workspace set it,
  /// nothing documented it, and **no reader of this file could see it** -- so
  /// the estate had a five-second block in its write path that nobody chose.
  ///
  /// **IT PRODUCED A CONFIDENT WRONG ANSWER FROM A CORRECT SOURCE READ, WHICH
  /// IS HOW IT WAS FOUND.** Reading this module and observing that no
  /// `busy_timeout` is set anywhere leads to "a second writer fails
  /// immediately" -- wrong by five seconds, and only a constructed contended
  /// write corrected it. **A dependency's default is invisible to source
  /// review by construction**, so this class is found by driving the path or
  /// not at all. Measured 2026-08-30: a second writer waits 5.22s and is then
  /// refused cleanly; readers never block; the store is intact afterwards.
  ///
  /// **THE VALUE IS UNCHANGED DELIBERATELY.** Whether a shorter wait suits an
  /// interactive CLI better is a real question -- five silent seconds looks
  /// like a hang -- and it is a separate judgement `0152` explicitly does not
  /// pre-empt. This constant closes the defect that the number was UNSEEABLE,
  /// which had to come first, because the judgement cannot be made while the
  /// number cannot be read.
  ///
  /// **THERE IS NO TEST FOR THIS LINE AND THE REASON IS STRUCTURAL, NOT
  /// LAZINESS.** Two things make it unwitnessable while the value equals the
  /// inherited default. `busy_timeout` is PER-CONNECTION and is not persisted
  /// in the file, so no second connection can read back what this one set --
  /// a test can only observe the timeout by CONTENDING and timing the wait.
  /// And a timed wait cannot distinguish our 5000 from `rusqlite`'s 5000: the
  /// two implementations are behaviourally identical by construction, so any
  /// test would pass with this line deleted. **A test that passes under the
  /// mutation it exists to catch is the vacuous instrument, and writing one
  /// here would convert an honest gap into a false green.**
  ///
  /// **THE PROPERTY THIS LINE BUYS IS THEREFORE A DOCUMENTARY ONE, AND THAT IS
  /// WORTH SAYING PLAINLY**: a reader of this module can now see the number,
  /// and a `rusqlite` bump that moves the default can no longer move OUR
  /// behaviour silently. The first is what issue `0152` asked for; the second
  /// is the one a test could never have given us anyway.
  const BUSY_TIMEOUT_MS: i32 = 5000;

  /// The most files that one write of the search index carries (issue
  /// I00da1a4).
  ///
  /// **A WRITE THAT HOLDS THE LOCK PAST ANOTHER WRITER'S WAIT REFUSES THAT
  /// WRITER.** Each other process that writes this store waits
  /// `BUSY_TIMEOUT_MS` for the writer lock, and is then refused. A
  /// refresh wrote all the files it changed in three transactions, each over
  /// every file. When `EXTRACTOR_VERSION` 7 made each of Laksa's code files
  /// stale, its first search held the lock for longer than the wait, and the
  /// board writes made meanwhile were refused. So a refresh writes its change
  /// in pieces of at most this many files, each piece in one transaction
  /// ([`Self::write_index_piece`]), and another writer waits for one piece at
  /// most.
  // The literal is not zero, so the `None` arm never runs. It stands in for
  // `expect`, which the library's panic-path lints refuse.
  pub const INDEX_PIECE_FILES: std::num::NonZeroUsize = match std::num::NonZeroUsize::new(256) {
    Some(files) => files,
    None => std::num::NonZeroUsize::MIN,
  };

  /// The most write-ahead log a store keeps on disk once its log has been
  /// checkpointed and restarted.
  ///
  /// **SQLITE NEVER SHRINKS A WAL ON ITS OWN, SO WITHOUT THIS THE FILE IS THE
  /// HIGH-WATER MARK OF EVERY BURST THE STORE HAS EVER TAKEN.** A checkpointed
  /// log is restarted from its first frame and the file is kept at whatever
  /// size it once reached; SQLite cuts it back only to a connection's
  /// `journal_size_limit`, at the first commit after the restart, and deletes it
  /// only when the last connection closes cleanly, which seldom comes while a
  /// long-lived daemon and other processes hold the store open. Measured on
  /// rhadamanth on 2026-11-17: a 296 MB `intent.db-wal` (71,959 frames of 4 KiB)
  /// whose index header held 220 live frames, its log restarted 12,026 times
  /// and no reader pinned behind the end. The log was working, and the size was
  /// a mark left by some past burst (issue 0701).
  ///
  /// **FOUR TIMES WHAT AN AUTOCHECKPOINT LETS GATHER** (SQLite's default of
  /// 1000 pages, 4 MB at this store's 4 KiB pages), so an ordinary write never
  /// pays to truncate and regrow the file, and a burst such as an index
  /// rebuild leaves no more than this behind once the next write restarts the
  /// log. Per connection and not persisted, so every open sets it.
  const WAL_KEEP_BYTES: i64 = 16 * 1024 * 1024;

  /// Open (creating if absent) the DB at `path`, set WAL + foreign keys, and
  /// **check the schema stamp before handing back a usable store**.
  pub fn open(path: &std::path::Path) -> Result<Self, StoreError> {
    // SQLite creates the FILE but not its directory, and `intent/.cache/` is
    // gitignored (D21) so it is absent on every fresh clone and every fresh
    // project. Without this, the first command in a new project fails with
    // "unable to open database file" -- a confusing message for a directory
    // the tool owns and can simply make.
    //
    // **AND THE BIRTH IS WHERE A DROPBOX FOLDER IS TOLD TO IGNORE IT** (ST0083
    // WP-07), before SQLite creates the file, so the client never sees a store
    // it was not told to ignore. What happened is kept for the caller to say
    // once: see [`Store::take_cache_marking`].
    let marking = match path.parent() {
      Some(parent) => crate::dropbox::make_cache_dir(parent).map_err(StoreError::Cache)?,
      None => None,
    };
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "journal_size_limit", Self::WAL_KEEP_BYTES)?;
    Self::wait_for_contention(&conn)?;
    let mut store = Self::init(conn, Some(path))?;
    store.cache_marking = marking;
    Ok(store)
  }

  /// What this open's birth of `intent/.cache` did about Dropbox, taken so
  /// it is said once; `None` when the directory already existed or Dropbox
  /// has no claim on it.
  pub fn take_cache_marking(&mut self) -> Option<crate::dropbox::Marking> {
    self.cache_marking.take()
  }

  /// Apply the contention wait -- **the ONE place the constant is read**.
  ///
  /// Both connections take it and neither names the value, so the wait cannot
  /// acquire a second home (issue 0152, held by
  /// `contention_wait_is_chosen.rs`).
  fn wait_for_contention(conn: &Connection) -> Result<(), StoreError> {
    conn.pragma_update(None, "busy_timeout", Self::BUSY_TIMEOUT_MS)?;
    Ok(())
  }

  /// Open a write transaction -- **the ONE door every transaction in this
  /// module opens through, and it takes the writer lock before the first
  /// statement** (issue 0420).
  ///
  /// **rusqlite's default transaction is DEFERRED, and a deferred transaction
  /// that reads before it writes is refused without waiting.** SQLite runs the
  /// busy handler only for a transaction starting from none; a read
  /// transaction asking to upgrade gets `database is locked` at once whenever
  /// another connection holds the writer lock or has committed since the read.
  /// `commit_mutation` reads first by design (the 0206 compare-and-swap), so
  /// every edit of an existing record could be refused in milliseconds with no
  /// holder left to find, while a create waited its five seconds and landed.
  /// Taken up front, the lock is waited for under the contention wait above,
  /// and the compare-and-swap reads under it.
  ///
  /// Every transaction this store opens writes, so there is no read door
  /// beside this one; `a_write_waits_for_the_lock_rather_than_refusing.rs`
  /// holds the module to the one spelling.
  fn write_tx(conn: &mut Connection) -> Result<rusqlite::Transaction<'_>, rusqlite::Error> {
    conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
  }

  /// A SECOND connection to this same database, opened read-only.
  ///
  /// **THE DOOR `intent search --sql` READS THROUGH** (AC-17.1). It is a
  /// separate connection rather than the live one because the guarantee has to
  /// be structural: the live connection carries the estate's writes, and a
  /// `query_only` pragma toggled around a statement on it is a guarantee that
  /// lasts exactly as long as nobody returns early.
  ///
  /// **`query_only` IS SET ANYWAY, ON TOP OF THE READ-ONLY OPEN FLAG.** The
  /// flag refuses the write at the file layer and the pragma refuses it at the
  /// statement layer, and the door's contract is the statement layer -- an
  /// operator reading the refusal should meet the rule that was broken rather
  /// than an errno about a file.
  ///
  /// **AN IN-MEMORY STORE HAS NO SECOND DOOR AND SAYS SO.** There is no path to
  /// open, and a fresh in-memory database opened alongside would be an EMPTY
  /// one -- which would answer every query with zero rows and look exactly like
  /// a true miss.
  pub fn read_only_connection(&self) -> Result<Connection, StoreError> {
    let Some(path) = self.path.as_ref() else {
      return Err(StoreError::NoReadOnlyDoor);
    };
    Self::read_only_at(path)
  }

  /// A read-only connection to the database at `path`: the one way this module
  /// opens a store it must not write, for [`Store::read_only_connection`] and
  /// [`Store::opening_at`].
  fn read_only_at(path: &std::path::Path) -> Result<Connection, StoreError> {
    let conn = Connection::open_with_flags(
      path,
      rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )?;
    // The same wait the live connection takes, through the same applier: naming
    // the constant a second time here is the second home
    // `contention_wait_is_chosen.rs` exists to refuse, and it counts the name
    // rather than the reads -- so this comment must not spell it either.
    Self::wait_for_contention(&conn)?;
    conn.pragma_update(None, "query_only", true)?;
    Ok(conn)
  }

  /// What opening the store at `path` would do to it, answered without opening
  /// it for write (issue 0717): [`Opening::Create`] where there is no file.
  ///
  /// **THE STAMP IS READ THROUGH SQLITE, NOT FROM THE FILE'S HEADER.** A
  /// read-only connection reads the write-ahead log, so a stamp the last writer
  /// committed and has not yet checkpointed is seen here, where a header read
  /// still shows the one before it.
  pub fn opening_at(path: &std::path::Path) -> Result<Opening, StoreError> {
    if !Self::exists_at(path)? {
      return Ok(Opening::Create);
    }
    Opening::of(&Self::read_only_at(path)?)
  }

  /// Whether a store file is at `path` (issue 0717): the one probe a door that
  /// must not make a store asks before opening one.
  ///
  /// **AN I/O ERROR IS NOT AN ANSWER.** `Path::exists` reads a refused probe,
  /// eg a directory this user cannot search, as "absent", and the caller then
  /// judges, or makes, a second store beside the one that is there.
  pub fn exists_at(path: &std::path::Path) -> Result<bool, StoreError> {
    path.try_exists().map_err(|source| StoreError::Unprobed {
      store: path.display().to_string(),
      source,
    })
  }

  /// An in-memory store, for tests.
  pub fn open_in_memory() -> Result<Self, StoreError> {
    Self::init(Connection::open_in_memory()?, None)
  }

  /// Apply the schema and refuse a store whose shape this binary does not
  /// speak.
  ///
  /// **The stamp is written BEFORE the DDL, inside one transaction, and the
  /// order is not arbitrary.** A crash between the two must leave a state the
  /// next open can repair rather than one it must refuse. Stamp-then-DDL leaves
  /// `version = N` with tables missing, and the next open re-applies the
  /// (idempotent) DDL and completes the job. DDL-then-stamp would leave tables
  /// at `version = 0` -- indistinguishable from the unstamped past, and refused
  /// forever for a crash that cost nothing.
  fn init(mut conn: Connection, at: Option<&std::path::Path>) -> Result<Self, StoreError> {
    // **THE NAME OF THE THING BEING REFUSED, RESOLVED ONCE AT THE ONLY PLACE
    // THAT KNOWS IT.** Both schema refusals travel out of a process that has
    // long since forgotten which project it was in -- an operator with two
    // checkouts open reads "the runtime store" and has to guess.
    //
    // The in-memory rendering is currently UNREACHABLE and is written honestly
    // rather than omitted: an in-memory database is always fresh, so it takes
    // the create arm below and can reach neither refusal. That may stop being
    // true, and a `None` that panicked or lied would be worse than a sentence.
    let store = at.map_or_else(
      || "an in-memory store".to_string(),
      |p| p.display().to_string(),
    );
    conn.pragma_update(None, "foreign_keys", "ON")?;

    match Opening::of(&conn)? {
      Opening::Create => {
        let tx = Self::write_tx(&mut conn)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.execute_batch(DDL)?;
        tx.execute_batch(FTS_SECURE_DELETE)?;
        tx.commit()?;
      }
      Opening::Open => {
        // Same shape. The apply is a genuine no-op here, and it is what
        // finishes an interrupted create -- see the ordering note above.
        conn.execute_batch(DDL)?;
      }
      Opening::Migrate { from } => {
        Self::migrate(&mut conn, from)?;
        conn.execute_batch(DDL)?;
      }
      Opening::Refuse(refusal) => return Err(refusal.error(store)),
    }
    Ok(Self::over(conn, at))
  }

  /// A store over `conn`, which [`Store::init`] has brought to this build's
  /// schema or [`Store::open_read_only`] found at it: the one place a `Store`
  /// is assembled.
  fn over(conn: Connection, at: Option<&std::path::Path>) -> Self {
    Self {
      conn,
      path: at.map(std::path::Path::to_path_buf),
      ingest_depth: 0,
      ingest_attempt: None,
      landed_events: std::cell::RefCell::default(),
      cache_marking: None,
    }
  }

  /// The store at `path` opened only as it stands (issue 0717): a read-only
  /// connection, with no schema replay and none of what [`Store::open`] does
  /// besides reading (the cache directory, the journal mode, the log's size).
  ///
  /// It opens only a store at this build's schema. One that opening would make
  /// or migrate is refused with [`StoreError::WouldWrite`], and a newer or an
  /// unstamped one with the refusal [`Store::open`] gives it, through the one
  /// [`Refusal::error`]. Every statement on it is a read; a write is refused by
  /// SQLite at the statement layer.
  pub fn open_read_only(path: &std::path::Path) -> Result<Self, StoreError> {
    let store = path.display().to_string();
    match Self::opening_at(path)? {
      Opening::Open => Ok(Self::over(Self::read_only_at(path)?, Some(path))),
      Opening::Refuse(refusal) => Err(refusal.error(store)),
      opening @ (Opening::Create | Opening::Migrate { .. }) => {
        Err(StoreError::WouldWrite { store, opening })
      }
    }
  }

  /// Every table this database actually has, including FTS shadow tables.
  ///
  /// A read the store owns rather than a `Connection` handed out: intentsvcs is
  /// the sole owner of the DB (D06), and "what tables are there" is a question
  /// about the store, not a reason to lend out the connection that would let a
  /// caller answer any other question too.
  pub fn table_names(&self) -> Result<Vec<String>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<String>, _>>()?)
  }

  /// Whether this database holds anything at all.
  ///
  /// `sqlite_master` rather than a probe for a known table name: the question
  /// is "has anyone written here", and asking after a specific table would
  /// answer "no" for every past shape that did not happen to contain it.
  /// Walk the ladder from `from` up to [`SCHEMA_VERSION`].
  ///
  /// Each rung runs with its version bump in ONE transaction. A crash between
  /// rungs leaves a store that is validly at some intermediate version, which
  /// the next open resumes from -- never a store stamped with a shape it does
  /// not have.
  /// **A rung may REBUILD a table, so foreign keys come off around the ladder**
  /// -- SQLite's own documented recipe for a schema change it cannot express as
  /// an `ALTER`. Three pragmas, and each is load-bearing:
  ///
  /// - `foreign_keys = OFF`, because a rebuild drops the parent while children
  ///   still reference it. **It has to be set OUTSIDE a transaction** -- inside
  ///   one it is silently a no-op, which would leave the guard looking applied
  ///   and doing nothing.
  /// - `legacy_alter_table = ON`, because modern `RENAME TO` re-parses every
  ///   table that references the one being renamed, and mid-rebuild those
  ///   references point at a table that momentarily does not exist.
  /// - `foreign_key_check` inside each rung's own transaction, so turning the
  ///   enforcement off cannot quietly leave a violation behind it. Off for the
  ///   rebuild is not off for the result.
  fn migrate(conn: &mut Connection, from: i32) -> Result<(), StoreError> {
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    conn.pragma_update(None, "legacy_alter_table", "ON")?;
    let walked = Self::walk_ladder(conn, from);
    conn.pragma_update(None, "legacy_alter_table", "OFF")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    walked
  }

  fn walk_ladder(conn: &mut Connection, from: i32) -> Result<(), StoreError> {
    for (to, sql) in MIGRATIONS {
      if *to <= from {
        continue;
      }
      let tx = Self::write_tx(conn)?;
      if let Some(step) = Self::rung_step(*to) {
        step(&tx)?;
      }
      tx.execute_batch(sql)?;
      // **CHECKED INSIDE THE RUNG'S TRANSACTION, BEFORE THE VERSION MOVES.** A
      // migration that left dangling children is a corrupt store that opens
      // cleanly -- the failure class the schema stamp exists to stop. Checking
      // after the commit would report damage that had already landed; checking
      // here means the rung rolls back and the store stays validly at its
      // previous version and previous shape.
      let violations: i64 =
        tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
          r.get(0)
        })?;
      if violations > 0 {
        return Err(StoreError::MigrationLeftDanglingRows { violations });
      }
      tx.pragma_update(None, "user_version", to)?;
      tx.commit()?;
    }
    Ok(())
  }

  /// The Rust a rung runs inside its transaction, ahead of its SQL, where the
  /// rung needs a value SQLite cannot compute.
  ///
  /// **A STEP BELONGS TO ITS RUNG, NOT TO A SECOND LADDER**: it runs in the
  /// rung's own transaction, so a failure rolls the rung back whole and the
  /// store stays validly at the version before it.
  fn rung_step(to: i32) -> Option<RungStep> {
    match to {
      32 => Some(Self::message_ids_for_rung_32),
      36 => Some(Self::columns_for_rung_36),
      37 => Some(Self::columns_for_rung_37),
      38 => Some(Self::columns_for_rung_38),
      39 => Some(Self::columns_for_rung_39),
      40 => Some(Self::columns_for_rung_40),
      _ => None,
    }
  }

  /// Rung 40's added column (issue Ie56432d), `index_file.error_lines`, added
  /// only where the table lacks it.
  fn columns_for_rung_40(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    let present: i64 = tx.query_row(
      "SELECT count(*) FROM pragma_table_info('index_file') WHERE name = 'error_lines'",
      [],
      |row| row.get(0),
    )?;
    if present == 0 {
      tx.execute_batch("ALTER TABLE index_file ADD COLUMN error_lines TEXT")?;
    }
    Ok(())
  }

  /// Rung 39's two added columns (issue I4cd6f0a), `symbols.name_line` and
  /// `symbols.name_col`, each added only where the table lacks it.
  fn columns_for_rung_39(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    for column in ["name_line", "name_col"] {
      let present: i64 = tx.query_row(
        "SELECT count(*) FROM pragma_table_info('symbols') WHERE name = ?1",
        params![column],
        |row| row.get(0),
      )?;
      if present == 0 {
        tx.execute_batch(&format!("ALTER TABLE symbols ADD COLUMN {column} INTEGER"))?;
      }
    }
    Ok(())
  }

  /// Rung 38's two added columns (ST4ef9a52), `index_state.built_at` and
  /// `index_file.unindexed_reason`, each added only where its table lacks it.
  fn columns_for_rung_38(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    for (table, column) in [
      ("index_state", "built_at"),
      ("index_file", "unindexed_reason"),
    ] {
      let present: i64 = tx.query_row(
        "SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2",
        params![table, column],
        |row| row.get(0),
      )?;
      if present == 0 {
        tx.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} TEXT"))?;
      }
    }
    Ok(())
  }

  /// Rung 36's two added columns (ST0095 WP-06), `threads.origin` and
  /// `project.canon_schema`, each added only where its table lacks it: a store
  /// written before the rung does, and one the current DDL laid down already
  /// has both.
  fn columns_for_rung_36(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    for (table, column) in [("threads", "origin"), ("project", "canon_schema")] {
      let present: i64 = tx.query_row(
        "SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2",
        params![table, column],
        |row| row.get(0),
      )?;
      if present == 0 {
        tx.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} TEXT"))?;
      }
    }
    Ok(())
  }

  /// Rung 37's two added columns (ST0096 WP-01), `threads.realised` and
  /// `issues.realised`, each added only where its table lacks it.
  fn columns_for_rung_37(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    for table in ["threads", "issues"] {
      let present: i64 = tx.query_row(
        "SELECT count(*) FROM pragma_table_info(?1) WHERE name = 'realised'",
        params![table],
        |row| row.get(0),
      )?;
      if present == 0 {
        tx.execute_batch(&format!(
          "ALTER TABLE {table} ADD COLUMN realised INTEGER NOT NULL DEFAULT 0"
        ))?;
      }
    }
    Ok(())
  }

  /// Rung 32's step: give every message the id its old row derives (0612).
  ///
  /// **IN THE OLD BOARD'S ORDER**, recipient by recipient and by row within one,
  /// because that is the order a `board.json` in the old shape carried them,
  /// and [`crate::model::derived_message_ids`] counts its ordinals in it. So
  /// this store's ids are the ones a fresh store derives from those files.
  fn message_ids_for_rung_32(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch("ALTER TABLE wb_message ADD COLUMN mid TEXT")?;
    let rows: Vec<(i64, String, String, String)> = {
      let mut stmt = tx.prepare(
        "SELECT id, sender, recipient, recorded_at FROM wb_message ORDER BY recipient, id",
      )?;
      let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
      rows.collect::<Result<_, _>>()?
    };
    let ids = crate::model::derived_message_ids(
      rows
        .iter()
        .map(|(_, sender, recipient, at)| (sender.as_str(), recipient.as_str(), at.as_str())),
    );
    for ((id, ..), mid) in rows.iter().zip(&ids) {
      tx.execute(
        "UPDATE wb_message SET mid = ?2 WHERE id = ?1",
        params![id, mid],
      )?;
    }
    Ok(())
  }

  fn has_tables(conn: &Connection) -> Result<bool, rusqlite::Error> {
    conn
      .query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        [],
        |row| row.get::<_, i64>(0),
      )
      .map(|n| n > 0)
  }

  /// Rebuild every derived table from canon: wipe and reload in one
  /// transaction. The event log is untouched (not derived, D15).
  /// Write ONE thread and its child rows inside an open transaction.
  ///
  /// THE ONLY PLACE A THREAD BECOMES ROWS. `rebuild` (disk -> db sync) and
  /// `commit_mutation` (the mutation write path) both go through it, so the two
  /// cannot drift into disagreeing about what a thread looks like in the
  /// store -- which is the divergent-copy failure with a transaction wrapped
  /// round it.
  /// **The two doors, on the thread's DOMAIN dates** (D42) -- the same split
  /// `write_event` already makes, for the same reason.
  ///
  /// [`Stamp::ByTheDatabase`] is the CREATE door: an empty `created` means
  /// "this is happening now, and the database says when", so SQLite fills it
  /// inside the INSERT and the caller never holds a time. `completed` follows
  /// the same rule with a third state -- `None` stays null, `Some("")` is
  /// stamped, `Some(date)` is carried.
  ///
  /// [`Stamp::CarriedFromTheExtract`] is the RESTORE door: whatever the extract
  /// recorded is written verbatim. **Re-stamping here would move every thread's
  /// creation date to the moment someone cloned the repository, and every date
  /// would still look valid.**
  ///
  /// Both forms `RETURNING` what was actually stored, so the caller learns the
  /// value from the write rather than predicting it. `'now'` is constant within
  /// one SQL statement in SQLite, so `created` and `created_at` here are the
  /// same instant by construction rather than by luck.
  fn write_thread(
    tx: &rusqlite::Transaction<'_>,
    t: &Thread,
    stamp: Stamp,
    door: Door,
  ) -> Result<(String, Option<String>), StoreError> {
    tx.execute("DELETE FROM tests WHERE thread_id = ?1", params![t.id])?;
    tx.execute("DELETE FROM criteria WHERE thread_id = ?1", params![t.id])?;
    tx.execute("DELETE FROM related WHERE thread_id = ?1", params![t.id])?;
    tx.execute(
      "DELETE FROM attachments WHERE thread_id = ?1",
      params![t.id],
    )?;
    tx.execute("DELETE FROM wps WHERE thread_id = ?1", params![t.id])?;
    // **UPSERT, not delete-and-reinsert, and the record timestamps are the
    // whole reason** (AC-02.8). A thread has durable identity, so destroying
    // the row and building a new one would re-fire `created_at` on every
    // mutation -- a column recording the LATEST write while carrying the name
    // of the FIRST. The child rows above have no identity across writes (a
    // removed WP must vanish), which is why they keep the delete and take
    // `written_at` instead.
    //
    // `updated_at` moves DB-side in the conflict clause. It is not a trigger:
    // nothing in this store issues a bare UPDATE, so an `ON UPDATE` trigger
    // would never fire and would pass vacuously forever.
    // The only difference between the doors is how `created` and `completed`
    // reach the row: filled by SQLite when the caller has nothing, or carried
    // verbatim from the extract.
    let dates = match stamp {
      Stamp::ByTheDatabase => {
        "COALESCE(NULLIF(?6, ''), strftime('%Y-%m-%d', 'now')),
         CASE WHEN ?7 IS NULL THEN NULL
              WHEN ?7 = '' THEN strftime('%Y-%m-%d', 'now')
              ELSE ?7 END"
      }
      Stamp::CarriedFromTheExtract => "?6, ?7",
    };
    // **THE CONFLICT CLAUSE IS THE WHOLE OF THE DOOR** (issue 0131, hv ruled
    // 2026-08-28). `Change` upserts, because every ordinary verb clones canon,
    // edits a field and writes the whole row back. `Create` omits the clause,
    // so an id that already exists raises the UNIQUE constraint and the
    // transaction is refused rather than quietly overwriting every column of a
    // thread somebody else is holding. (That sentence said "all twelve columns"
    // until ST0066 added a thirteenth -- a count in prose beside the list that
    // holds it.)
    let on_conflict = match door {
      Door::Change => {
        "ON CONFLICT (id) DO UPDATE SET
           title = excluded.title,
           slug = excluded.slug,
           status = excluded.status,
           status_reason = excluded.status_reason,
           created = excluded.created,
           completed = excluded.completed,
           acceptance = excluded.acceptance,
           objective = excluded.objective,
           context = excluded.context,
           body = excluded.body,
           preamble = excluded.preamble,
           fiat = excluded.fiat,
           origin = excluded.origin,
           realised = excluded.realised,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
           revision = threads.revision + 1"
      }
      Door::Create => "",
    };
    let stored = tx.query_row(
      &format!(
        "INSERT INTO threads (id, title, slug, status, status_reason, created, completed, acceptance, objective, context, body, preamble, fiat, origin, realised) VALUES (?1, ?2, ?3, ?4, ?5, {dates}, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
         {on_conflict}
         RETURNING created, completed"
      ),
      params![
        t.id,
        t.title,
        t.slug,
        enum_str(&t.status),
        t.status_reason,
        t.created,
        t.completed,
        t.acceptance.as_ref().map(enum_str),
        t.objective,
        t.context,
        t.body,
        t.preamble,
        t.fiat.as_ref().map(serde_json::to_string).transpose()?,
        t.origin,
        t.realised,
      ],
      |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
    );
    // Translated here rather than left to surface as `sqlite: UNIQUE constraint
    // failed: threads.id`, which names a table and a column to somebody who
    // typed `intent st new`. Surfacing a failure the caller cannot act on is
    // IN-AG-NO-SILENT half-done.
    let stored = stored.map_err(|e| match &e {
      rusqlite::Error::SqliteFailure(f, _)
        if f.code == rusqlite::ErrorCode::ConstraintViolation && door == Door::Create =>
      {
        StoreError::CreateHitAnExistingKey {
          kind: crate::id::IdKind::Thread,
          key: t.id.stored(),
        }
      }
      _ => StoreError::from(e),
    })?;
    for (seq, r) in t.related.iter().enumerate() {
      tx.execute(
        "INSERT INTO related (thread_id, seq, id, note) VALUES (?1, ?2, ?3, ?4)",
        params![t.id, seq as i64, r.id, r.note],
      )?;
    }
    for (seq, a) in t.attachments.iter().enumerate() {
      tx.execute(
        "INSERT INTO attachments (thread_id, seq, path, text, blob, bytes, sha256) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![t.id, seq as i64, a.path, a.text, a.blob, a.bytes, a.sha256],
      )?;
    }
    for wp in &t.wps {
      tx.execute(
        "INSERT INTO wps (thread_id, seq, title, scope, scope_legacy, status, status_reason, objective, body, preamble, fiat, status_legacy, origin) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
          t.id,
          wp.seq,
          wp.title,
          wp.scope.as_ref().map(enum_str),
          wp.scope_legacy.as_ref().map(|l| l.raw.clone()),
          enum_str(&wp.status),
          wp.status_reason,
          wp.objective,
          wp.body,
          wp.preamble,
          wp.fiat.as_ref().map(serde_json::to_string).transpose()?,
          wp.status_legacy.as_ref().map(|l| l.raw.clone()),
          wp.origin,
        ],
      )?;
    }
    for c in &t.criteria {
      tx.execute(
        "INSERT INTO criteria (thread_id, id, text, kind, state) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
          t.id,
          c.id,
          c.text,
          enum_str(&c.kind),
          serde_json::to_string(&c.state)?,
        ],
      )?;
    }
    for at in &t.tests {
      tx.execute(
        "INSERT INTO tests (thread_id, id, kind, file, prose, covers, status, note, legacy, fiat) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
          t.id,
          at.id,
          enum_str(&at.kind),
          at.file,
          at.prose,
          serde_json::to_string(&at.covers)?,
          enum_str(&at.status),
          at.note,
          at.legacy.as_ref().map(|l| l.raw.clone()),
          at.fiat.as_ref().map(serde_json::to_string).transpose()?,
        ],
      )?;
    }
    Ok(stored)
  }

  /// Write ONE issue inside an open transaction. Same Highlander reason as
  /// [`Store::write_thread`].
  ///
  /// **THE TWO DOORS, and this function had neither until `issues add` existed
  /// to need them** (D42). `issues.created` and `issues.closed` are DOMAIN
  /// dates -- the DDL comment above the table says so, in the same breath as
  /// `threads.created` -- and a domain date is either being SET by this write or
  /// REINSTATED by it. Carrying the caller's value unconditionally was correct
  /// only while every caller was `rebuild`, ie while the only act was restore.
  ///
  /// So the doors are exactly [`Store::write_thread`]'s, for exactly its reason:
  /// [`Stamp::ByTheDatabase`] reads the empty string as "I have no date, you
  /// have the clock", and [`Stamp::CarriedFromTheExtract`] takes what it is
  /// given. Returns what landed, because the caller cannot otherwise know.
  ///
  /// The empty-string sentinel is only ever produced by the CREATE verb: every
  /// other mutation clones canon and edits one field, so `created` arrives
  /// already filled and `COALESCE` carries it through untouched. A `closed` of
  /// `Some("")` is `issues close` asking for today; `None` is open.
  fn write_issue(
    tx: &rusqlite::Transaction<'_>,
    i: &Issue,
    stamp: Stamp,
    door: Door,
  ) -> Result<(String, Option<String>), StoreError> {
    let dates = match stamp {
      Stamp::ByTheDatabase => {
        "COALESCE(NULLIF(?6, ''), strftime('%Y-%m-%d', 'now')),
         CASE WHEN ?7 IS NULL THEN NULL
              WHEN ?7 = '' THEN strftime('%Y-%m-%d', 'now')
              ELSE ?7 END"
      }
      Stamp::CarriedFromTheExtract => "?6, ?7",
    };
    // Upserted for the same reason as a thread: durable identity, so
    // `created_at` must fire once rather than on every write.
    //
    // **A new column APPENDS to this statement rather than slotting in beside
    // the field it belongs next to**, because `{dates}` above interpolates
    // `?6` / `?7` by number: inserting a placeholder ahead of them silently
    // renumbers what those two fragments bind to, and the result is a store
    // whose dates are somebody else's column with no error anywhere.
    // **THE CONFLICT CLAUSE IS THE WHOLE OF THE DOOR** (issue 0131). `Change`
    // keeps the upsert; `Create` omits it, so an existing number raises the
    // UNIQUE constraint and this transaction is refused rather than silently
    // rewriting every field of somebody else s issue.
    //
    // Built by `format!` alongside `{dates}` rather than as two statements: one
    // column list, one params list, one home. Two spellings of this insert is
    // how the columns come to disagree.
    let on_conflict = match door {
      Door::Change => {
        "ON CONFLICT (number) DO UPDATE SET
         slug = excluded.slug,
         title = excluded.title,
         status = excluded.status,
         severity = excluded.severity,
         created = excluded.created,
         closed = excluded.closed,
         reporter = excluded.reporter,
         body = excluded.body,
         origin = excluded.origin,
         realised = excluded.realised,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')"
      }
      Door::Create => "",
    };
    let stored = tx.query_row(
      &format!(
        "INSERT INTO issues (number, slug, title, status, severity, created, closed, reporter, body, origin, realised) VALUES (?1, ?2, ?3, ?4, ?5, {dates}, ?8, ?9, ?10, ?11)
       {on_conflict}
       RETURNING created, closed"
      ),
      params![i.number, i.slug, i.title, enum_str(&i.status), i.severity, i.created, i.closed, i.reporter, i.body, i.origin, i.realised],
      |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
    );
    // **The constraint is translated HERE, not left to surface as `sqlite:
    // UNIQUE constraint failed: issues.number`.** That string names a table and
    // a column to somebody who typed `intent issues add`, and IN-AG-NO-SILENT
    // is about surfacing failures in terms the caller can act on -- a raw
    // driver error is surfaced and still unactionable.
    let stored = stored.map_err(|e| match &e {
      rusqlite::Error::SqliteFailure(f, _)
        if f.code == rusqlite::ErrorCode::ConstraintViolation && door == Door::Create =>
      {
        StoreError::CreateHitAnExistingKey {
          kind: crate::id::IdKind::Issue,
          key: i.number.stored(),
        }
      }
      _ => StoreError::from(e),
    })?;
    Ok(stored)
  }

  /// THE MUTATION WRITE PATH (D01 as reversed 2026-08-15): apply exactly the
  /// entities a mutation changed, transactionally.
  ///
  /// `rebuild` is deliberately NOT used here any more. It DELETEs the whole
  /// estate and re-inserts it, which was defensible while the DB was a
  /// rebuildable index of the files and is not defensible now that the DB is
  /// the truth: reloading truth from a derived artefact inverts the model, and
  /// it made every keystroke O(estate). `rebuild` survives unchanged as the
  /// disk -> db sync direction, which is the one place a wholesale reload is
  /// the correct operation.
  ///
  /// **Returns what the database actually stored for the domain dates of BOTH
  /// entity kinds** (D42). A mutation that creates a thread or raises an issue
  /// hands in an empty `created`; SQLite fills it as part of the INSERT and the
  /// value comes back here, so the caller learns the date from the write instead
  /// of reading a clock and predicting it.
  /// Fill every empty [`crate::model::FiatRecord::at`] on this thread with the
  /// stamp the database just wrote, returning `None` when there is nothing to
  /// fill.
  ///
  /// **EMPTY IS THE SELECTOR, which is what makes this safe to run over every
  /// entity on every mutation.** A fiat close arriving with a stamp is either a
  /// row this mutation did not touch or one ingested from canon, and re-stamping
  /// either would rewrite when it happened to the moment of an unrelated write.
  /// Same distinction `Stamp::CarriedFromTheExtract` draws for entity dates.
  ///
  /// **ALL FOUR KINDS, and two of them had never been reached at all.** The
  /// caller-side loop this replaces walked criteria and tests only, so a thread
  /// or work package closed on human authority carried no record of WHEN on any
  /// surface, ever -- and those are the two kinds a cascade starts from.
  fn stamp_fiat(t: &crate::model::Thread, event_ts: &str) -> Option<crate::model::Thread> {
    let empty = |r: &Option<crate::model::FiatRecord>| r.as_ref().is_some_and(|r| r.at.is_empty());
    let wants = empty(&t.fiat)
      || t.wps.iter().any(|w| empty(&w.fiat))
      || t.tests.iter().any(|x| empty(&x.fiat))
      || t
        .criteria
        .iter()
        .any(|c| matches!(&c.state, crate::model::AcState::Fiat(r) if r.at.is_empty()));
    if !wants {
      return None;
    }
    let mut t = t.clone();
    let fill = |r: &mut Option<crate::model::FiatRecord>| {
      if let Some(r) = r.as_mut()
        && r.at.is_empty()
      {
        r.at = event_ts.to_string();
      }
    };
    fill(&mut t.fiat);
    for w in &mut t.wps {
      fill(&mut w.fiat);
    }
    for x in &mut t.tests {
      fill(&mut x.fiat);
    }
    for c in &mut t.criteria {
      if let crate::model::AcState::Fiat(r) = &mut c.state
        && r.at.is_empty()
      {
        r.at = event_ts.to_string();
      }
    }
    Some(t)
  }

  pub fn commit_mutation(&mut self, change: Mutation<'_>) -> Result<StoredDates, StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    // **THE COMPARE-AND-SWAP, AND ITS BEING INSIDE THIS TRANSACTION IS THE
    // WHOLE DIFFERENCE BETWEEN A CAS AND A CHECK** (issue 0206, vc ruled
    // 2026-09-01). The same comparison in `apply_envelopes` would narrow the
    // window and leave it open, and shipping that as a compare-and-swap would
    // overclaim. Here there is no window: the read and the write are one
    // serialised transaction.
    Self::refuse_if_the_record_moved(&tx, &change)?;
    for id in change.removed_threads {
      tx.execute("DELETE FROM tests WHERE thread_id = ?1", params![id])?;
      tx.execute("DELETE FROM criteria WHERE thread_id = ?1", params![id])?;
      tx.execute("DELETE FROM related WHERE thread_id = ?1", params![id])?;
      tx.execute("DELETE FROM attachments WHERE thread_id = ?1", params![id])?;
      tx.execute("DELETE FROM wps WHERE thread_id = ?1", params![id])?;
      tx.execute("DELETE FROM threads WHERE id = ?1", params![id])?;
    }
    for number in change.removed_issues {
      tx.execute("DELETE FROM issues WHERE number = ?1", params![number])?;
    }
    // The mutation's own event: the DB stamps it inside the same
    // transaction as the rows it describes (D42).
    // **THE FIRST ENVELOPE'S STAMP IS THE MUTATION'S, and the rest share the
    // transaction rather than a separate reading.** `StoredDates.event_ts` is
    // what the caller reports for the act it invoked, which is the first one;
    // a cascade's children are the same act reaching further, so a second clock
    // read for them would be a different time for one decision.
    //
    // **WRITTEN BEFORE THE ROWS RATHER THAN AFTER, AND THE ORDER IS NOW
    // LOAD-BEARING.** `FiatRecord.at` is nested inside a criterion's state
    // rather than sitting in a column, so no `DEFAULT` can fill it and the only
    // way the row can carry the database's stamp is for the stamp to EXIST
    // before the row is serialised. It did not: the event was written last, the
    // caller patched its in-memory copy afterwards, and the store kept the empty
    // string the writer handed in -- so the extract carried the time and durable
    // truth carried a blank, until the next `sync --to-disk` put the blank back
    // over the extract. Issue 0159.
    //
    // Ordering INSIDE a transaction is invisible outside it, so nothing about
    // D42 or "the same transaction as the rows it describes" changes here.
    // `event_log` carries no foreign key to `threads`, so an event may precede
    // the row it names.
    let mut event_ts = String::new();
    let mut written = Vec::with_capacity(change.envelopes.len());
    for (i, envelope) in change.envelopes.iter().enumerate() {
      let landed = Self::write_landed(&tx, envelope, Stamp::ByTheDatabase)?;
      if i == 0 {
        event_ts = landed.ts.clone();
      }
      written.push(landed);
    }
    let mut dates = StoredDates::default();
    for t in change.threads {
      // **THE STAMP GOES IN BEFORE THE BYTES DO.** Only a thread actually
      // carrying an unstamped fiat close is cloned, so the ordinary mutation
      // pays nothing for this.
      let stamped = Self::stamp_fiat(t, &event_ts);
      let t = stamped.as_ref().unwrap_or(t);
      // The CREATE door: this write is the thing happening, so the database
      // stamps it.
      // An id the caller DIFFED as new goes through the create door, where an
      // existing key refuses. Everything else is a change and upserts.
      let door = if change.created_threads.contains(&t.id) {
        Door::Create
      } else {
        Door::Change
      };
      let (created, completed) = Self::write_thread(&tx, t, Stamp::ByTheDatabase, door)?;
      dates.threads.push(ThreadDates {
        id: t.id.clone(),
        created,
        completed,
      });
    }
    for i in change.issues {
      // The same door, for the same reason. `issues add` hands in an empty
      // `created` and `issues close` an empty `closed`; both come back filled.
      // A number the caller DECLARED new goes through the create door, where an
      // existing key refuses. Everything else -- `issues close`, a migration
      // top-up -- is a change and upserts as it always did.
      let door = if change.created_issues.contains(&i.number) {
        Door::Create
      } else {
        Door::Change
      };
      let (created, closed) = Self::write_issue(&tx, i, Stamp::ByTheDatabase, door)?;
      dates.issues.push(IssueDates {
        number: i.number,
        created,
        closed,
      });
    }
    // The prose of the records this mutation changed. A record a peer changed
    // after this one's caller opened keeps the sections the peer's write gave it.
    Self::write_prose_change(&tx, change.prose)?;
    // **AND THE PROJECT STATE, IN THIS TRANSACTION, WHICH IS THE WHOLE OF
    // AC-14.7.** The clock is the database's, read inside the statement, so
    // this keeps D42 for the same reason the envelope does: a time read in Rust
    // and then written is a value held across a gap the write can be retried
    // inside.
    if change.project_state == ProjectStateEdit::SetTodoWatermark {
      tx.execute(
        "INSERT INTO project (id, todo_watermark)
           VALUES (1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
         ON CONFLICT (id) DO UPDATE SET
           todo_watermark = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        [],
      )?;
    }
    tx.commit()?;
    self.landed_events.borrow_mut().extend(written);
    Ok(StoredDates { event_ts, ..dates })
  }

  /// **DID THE RECORD MOVE UNDER THE WRITE?** (issue 0206.)
  ///
  /// # It compares CONTENT, and `threads.revision` is not the test
  ///
  /// `revision` shipped at `544a83d3` described as the compare-and-swap token,
  /// and **driving the rest of the path showed it cannot be one.**
  ///
  /// The first version of this argument said a sync BUMPS every revision in the
  /// estate, which would have made a counter-based CAS merely noisy. **The
  /// test's own non-vacuity control said `0 -> 0`, and the real mechanism is
  /// worse.** `rebuild` DELETEs every row before re-inserting it, so the upsert
  /// never hits a conflict and [`Door::Change`]'s `revision + 1` never fires:
  /// **the counter RESETS to its default on every sync.**
  ///
  /// A CAS on it would then fail OPEN on the case it exists for -- a facade
  /// loaded at 0, a peer write taking the record to 1, a sync putting it back
  /// to 0, and the stale facade seeing `0 == 0` and writing over the peer.
  /// `a_write_refuses_a_record_that_moved_under_it.rs` drives that reset. That
  /// commit's framing is corrected here rather than rewritten; the column stays
  /// as what it honestly is, a per-record write counter.
  ///
  /// # Comparing content DOMINATES comparing a counter -- it is not a trade
  ///
  /// It does not fire when nothing was lost: a rebuild that rewrites identical
  /// bytes leaves the comparison equal and the write proceeds. It fires
  /// whenever something would be lost: any real divergence between the stored
  /// record and the snapshot this write derives from means the write is about
  /// to carry a stale field back over a newer one. And it is right about ABA,
  /// where a counter is wrong -- a record edited and then restored is, at the
  /// moment of this write, exactly what the writer assumed, so there is nothing
  /// to refuse.
  ///
  /// # Why the comparison cannot rot
  ///
  /// [`Thread`] and [`Issue`] derive `PartialEq`, so this compares the whole
  /// model rather than a list somebody maintains. A field added tomorrow is
  /// compared tomorrow, with nobody remembering to add it -- which matters
  /// because the drift direction here is the dangerous one: a comparison
  /// blind to a column calls the record unchanged and lets the write through.
  ///
  /// # What it does NOT cover, said rather than implied
  ///
  /// **Deletions.** `removed_threads` and `removed_issues` are not checked, so
  /// deleting a record somebody else has just edited still succeeds. That is a
  /// scope line, not an oversight: 0206 is about a read-modify-write silently
  /// carrying a stale field, and an operator who asked to delete a record is
  /// not surprised that it is gone. Refusing a delete on a concurrent edit is
  /// a different ruling and nobody has made it.
  fn refuse_if_the_record_moved(
    tx: &rusqlite::Transaction<'_>,
    change: &Mutation<'_>,
  ) -> Result<(), StoreError> {
    for expected in change.expected_threads {
      // ABSENT IS NOT MOVED. A record that is gone is either being removed by
      // this same mutation or was removed by somebody else, and inventing a
      // refusal from a missing row would refuse the ordinary path -- which is
      // how a guard gets disabled rather than fixed.
      let Some(stored) = Self::hydrate_threads(tx, Some(expected.id.as_str()))?.pop() else {
        continue;
      };
      if &stored != *expected {
        return Err(StoreError::RecordMovedUnderTheWrite {
          kind: crate::id::IdKind::Thread,
          key: expected.id.stored(),
        });
      }
    }
    for expected in change.expected_issues {
      let Some(stored) = Self::hydrate_issues(tx, Some(expected.number))?.pop() else {
        continue;
      };
      if &stored != *expected {
        return Err(StoreError::RecordMovedUnderTheWrite {
          kind: crate::id::IdKind::Issue,
          key: expected.number.stored(),
        });
      }
    }
    Ok(())
  }

  /// Rebuild the whole store from canon -- the DISK -> DB sync direction.
  ///
  /// Wholesale by design: this is the operation that makes the DB agree with
  /// the tree, so replacing everything is what it means. It is no longer on
  /// the mutation path (see [`Store::commit_mutation`]).
  pub fn rebuild(&mut self, threads: &[Thread], issues: &[Issue]) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    Self::replace_estate(&tx, threads, issues)?;
    tx.commit()?;
    Ok(())
  }

  /// **Warm an EMPTY store from canon, and do nothing to one that is not**
  /// (0131). Returns the prose it indexed, or `None` where it did nothing.
  ///
  /// The cold path used to decide "empty" in `load_fresh` and rebuild much
  /// later, inside `resync`. Between the two a peer could commit its first
  /// write -- and the rebuild, which deletes every row before re-inserting from
  /// a disk the peer has not reached yet, took that row with it. The number was
  /// free again, the next create landed on it, and both writers were told
  /// `created`. Measured on a fresh project: 3 of 3 runs of ten paired `issues
  /// add` rounds lost one filing, always `0001`; 0 of 3 on a store warmed first.
  ///
  /// So the check and the rebuild are one step, under the write lock
  /// (`IMMEDIATE`): a store that holds anything by the time the lock is held
  /// was warmed or written by someone else, and is left exactly as it is.
  ///
  /// **THE BOARDS ARE WARMED IN THE SAME TRANSACTION** (issue 0535). Before
  /// this, only an unscoped `sync --to-store` carried `board.json` into a store,
  /// so every fresh clone opened holding every thread and issue and no
  /// whiteboard, and the remedies it printed ended in an empty board written
  /// over each file. The Ingest arm's reason for carrying no board is that
  /// intentd's pass must not outvote a store holding a board write whose
  /// extract has not landed. That reason cannot apply here, because this store
  /// holds nothing.
  ///
  /// **AND A NODE ROW MAKES A STORE WARM, AS A THREAD OR AN ISSUE DOES.** An
  /// estate with boards and no thread or issue would otherwise read cold at
  /// every open. Each of those warms would restore the disk's boards over the
  /// store's, reverting a board write whose file had not landed: 0216's shape,
  /// on the one table this warm now writes.
  ///
  /// **THE DECLARATION AND THE PROSE INDEX LAND IN THIS TRANSACTION TOO** (issue
  /// Ic29ed93). A later open reads this store as warm and writes neither, and a
  /// write indexes its own records alone, so a warm that ended between its
  /// records and its index would leave `intent search` finding nothing.
  pub fn warm_if_cold(
    &mut self,
    threads: &[Thread],
    issues: &[Issue],
    boards: &[Board],
    declaration: Option<&crate::model::TeamDeclaration>,
    emit: ProseEmitter<'_>,
  ) -> Result<Option<Vec<DocSection>>, StoreError> {
    let mut w = WbWrite {
      tx: Self::write_tx(&mut self.conn)?,
      moved: 0,
    };
    let held: i64 = w.tx.query_row(
      "SELECT (SELECT count(*) FROM threads) + (SELECT count(*) FROM issues) + (SELECT count(*) FROM wb_node)",
      [],
      |row| row.get(0),
    )?;
    if held > 0 {
      return Ok(None);
    }
    Self::replace_estate(&w.tx, threads, issues)?;
    w.restore(boards)?;
    w.restore_declaration(declaration)?;
    let sections = Self::rederive_on(&w.tx, emit)?;
    w.tx.commit()?;
    Ok(Some(sections))
  }

  /// Rebuild the store from canon CHOSEN UNDER THE WRITE LOCK (issue `0216`).
  ///
  /// **`decide` is handed the store's current estate and its file index and
  /// returns the estate to write, and all of it happens inside ONE IMMEDIATE
  /// TRANSACTION.** A disk ingest that read the store, decided, and then called
  /// [`Store::rebuild`] would leave a window in which another writer commits
  /// -- and that commit would be replaced by an estate that never saw it,
  /// which is 0216 exactly. Taking the write lock before the read closes the
  /// window: a writer arriving meanwhile waits, or is refused (0226), and is
  /// never silently lost.
  ///
  /// The decision itself is not the store's to make, so it arrives as a
  /// closure; the store only guarantees that what `decide` saw is still true
  /// when its answer is written.
  pub fn rebuild_deciding(
    &mut self,
    decide: impl FnOnce(Vec<Thread>, Vec<Issue>, Vec<FileEntry>) -> (Vec<Thread>, Vec<Issue>),
  ) -> Result<(Vec<Thread>, Vec<Issue>), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let held_threads = Self::hydrate_threads(&tx, None)?;
    let held_issues = Self::hydrate_issues(&tx, None)?;
    let index = Self::read_file_index(&tx)?;
    let (threads, issues) = decide(held_threads, held_issues, index);
    Self::replace_estate(&tx, &threads, &issues)?;
    tx.commit()?;
    Ok((threads, issues))
  }

  /// The body both [`Store::rebuild`] and [`Store::warm_if_cold`] run inside
  /// their own transaction: every modelled row out, the given estate in.
  fn replace_estate(
    tx: &rusqlite::Transaction<'_>,
    threads: &[Thread],
    issues: &[Issue],
  ) -> Result<(), StoreError> {
    tx.execute_batch("DELETE FROM tests; DELETE FROM criteria; DELETE FROM related; DELETE FROM attachments; DELETE FROM wps; DELETE FROM threads; DELETE FROM issues;")?;
    for t in threads {
      // The RESTORE door: these dates were recorded before, and rebuilding a
      // store is not the project happening again.
      // `rebuild` REPLACES the estate wholesale, so every row here is a change
      // by construction -- see the issues arm below for why the create door
      // would refuse every re-sync there is.
      Self::write_thread(tx, t, Stamp::CarriedFromTheExtract, Door::Change)?;
    }
    for i in issues {
      // The RESTORE door, same as the threads above. **v2 users AUTHOR an
      // issue's `date` by hand in frontmatter**, so re-stamping it here would
      // overwrite a fact about the world with a fact about this rebuild -- and
      // `rm intent.db` is not an operation (D36) precisely because a rebuild
      // must not change what the estate says.
      // `rebuild` is the disk -> db reload and REPLACES the estate wholesale, so
      // every row here is a change by construction. Sending these through the
      // create door would refuse every re-sync of an issue that already exists,
      // which is every re-sync there is.
      Self::write_issue(tx, i, Stamp::CarriedFromTheExtract, Door::Change)?;
    }
    Ok(())
  }

  /// Reconstruct the whole model FROM the store -- the read half of
  /// [`Store::rebuild`].
  ///
  /// **This is what makes the DB the daily driver** (hv, 2026-08-14: "all cli
  /// commands are going to go to the intentsvcs -- db route, not to/from the
  /// file versions"). Without it the store could only be written to, so every
  /// command had to re-parse every `thread.json` before it could answer
  /// anything, and the DB was a scratch index rather than the thing being
  /// queried.
  ///
  /// **Under D01 as reversed this is the ordinary read of truth, not a cache
  /// warmed from the files.** The paragraph that stood here said "committed
  /// canon is still the durable truth and the store is still rebuildable from
  /// it" -- true while the DB was an index, backwards now. Nothing is rebuilt
  /// on a read: `load_canon` returns what the DB holds, and the committed
  /// extract is written FROM it (D34).
  ///
  /// **The correctness property survives the reversal and gains a name.**
  /// Round-trip identity -- `rebuild` then `load_canon` returns exactly what
  /// went in -- is what makes the extract LOSSLESS, which is AC-02.6's openness
  /// requirement measured at one table instead of across the schema. Anything
  /// this drops is a fact that leaves the machine (D34) and does not come back.
  /// `store_round_trip` asserts it against the markup-bearing fixture rather
  /// than a tame one.
  pub fn load_canon(&self) -> Result<(Vec<Thread>, Vec<Issue>), StoreError> {
    Ok((
      self.load_threads()?,
      Self::hydrate_issues(&self.conn, None)?,
    ))
  }

  /// Every thread the store holds, read now: the thread half of
  /// [`Store::load_canon`], for a render that is of the threads alone.
  pub fn load_threads(&self) -> Result<Vec<Thread>, StoreError> {
    Self::hydrate_threads(&self.conn, None)
  }

  /// The ids of every thread and issue the store holds, read now and nothing
  /// else (issue 0739): what the store holds at the moment a write asks, not
  /// what a long-lived facade loaded when it opened.
  pub fn record_ids(
    &self,
  ) -> Result<(Vec<crate::id::ThreadId>, Vec<crate::id::IssueId>), StoreError> {
    let threads = self
      .conn
      .prepare("SELECT id FROM threads ORDER BY id")?
      .query_map([], |row| row.get::<_, crate::id::ThreadId>(0))?
      .collect::<Result<Vec<_>, _>>()?;
    let issues = self
      .conn
      .prepare("SELECT number FROM issues ORDER BY number")?
      .query_map([], |row| row.get::<_, crate::id::IssueId>(0))?
      .collect::<Result<Vec<_>, _>>()?;
    Ok((threads, issues))
  }

  /// Hydrate threads out of the store -- the whole estate, or exactly one.
  ///
  /// **ONE HYDRATION PATH SCOPED BY ARGUMENT, AND THE COLUMN LIST IS THE WHOLE
  /// REASON.** [`Store::commit_mutation`]'s compare-and-swap reads one stored
  /// thread and compares it against the snapshot the write was derived from. A
  /// second SELECT written beside this one would agree with it on the day it
  /// was written and then **FAIL OPEN for every column added afterwards** --
  /// the comparison would not see the new field, would call the record
  /// unchanged, and would wave through the exact write it exists to refuse.
  /// **That is the failing direction, so it does not get a second home.** A
  /// scope argument cannot drift from itself.
  fn hydrate_threads(
    conn: &rusqlite::Connection,
    only: Option<&str>,
  ) -> Result<Vec<Thread>, StoreError> {
    let mut threads = Vec::new();
    // `?1 IS NULL OR id = ?1` rather than two statements, for the reason in
    // the doc above: two statements is two column lists.
    let mut stmt = conn.prepare(
      "SELECT id, title, slug, status, status_reason, created, completed, acceptance, objective, context, body, preamble, fiat, origin, realised FROM threads WHERE (?1 IS NULL OR id = ?1) ORDER BY id",
    )?;
    let rows = stmt.query_map(params![only], |row| {
      Ok((
        row.get::<_, crate::id::ThreadId>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, Option<String>>(2)?,
        row.get::<_, String>(3)?,
        row.get::<_, Option<String>>(4)?,
        row.get::<_, String>(5)?,
        row.get::<_, Option<String>>(6)?,
        row.get::<_, Option<String>>(7)?,
        row.get::<_, String>(8)?,
        row.get::<_, String>(9)?,
        row.get::<_, String>(10)?,
        row.get::<_, String>(11)?,
        row.get::<_, Option<String>>(12)?,
        row.get::<_, Option<String>>(13)?,
        row.get::<_, bool>(14)?,
      ))
    })?;

    let mut shells = Vec::new();
    for row in rows {
      shells.push(row?);
    }

    for (
      id,
      title,
      slug,
      status,
      status_reason,
      created,
      completed,
      acceptance,
      objective,
      context,
      body,
      preamble,
      fiat,
      origin,
      realised,
    ) in shells
    {
      threads.push(Thread {
        schema: THREAD_SCHEMA.to_string(),
        body,
        preamble,
        related: Self::related_of(conn, &id)?,
        attachments: Self::attachments_of(conn, &id)?,
        wps: Self::wps_of(conn, &id)?,
        criteria: Self::criteria_of(conn, &id)?,
        tests: Self::tests_of(conn, &id)?,
        id,
        origin,
        realised,
        title,
        slug,
        status: enum_from(&status)?,
        status_reason,
        fiat: fiat.map(|raw| serde_json::from_str(&raw)).transpose()?,
        created,
        completed,
        acceptance: acceptance.as_deref().map(enum_from).transpose()?,
        // A row written before issue 0402 may hold the other form.
        objective: crate::model::authored_section(&objective),
        context: crate::model::authored_section(&context),
      });
    }
    // **IN THE ONE ORDER, NOT SQL'S** (ST0095 WP-08): `ORDER BY id` keeps the
    // read deterministic and `id::record_order` orders it, ordinals by number
    // and hashed records by creation.
    threads.sort_by(crate::id::record_order);
    Ok(threads)
  }

  /// Hydrate issues out of the store -- the whole estate, or exactly one.
  ///
  /// The sibling of [`Store::hydrate_threads`], scoped the same way and for the
  /// same reason.
  fn hydrate_issues(
    conn: &rusqlite::Connection,
    only: Option<crate::id::IssueId>,
  ) -> Result<Vec<Issue>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT number, slug, title, status, severity, created, closed, reporter, body, origin, realised FROM issues WHERE (?1 IS NULL OR number = ?1) ORDER BY number",
    )?;
    let issues = stmt
      .query_map(params![only], |row| {
        Ok((
          row.get::<_, crate::id::IssueId>(0)?,
          row.get::<_, String>(1)?,
          row.get::<_, String>(2)?,
          row.get::<_, String>(3)?,
          row.get::<_, Option<String>>(4)?,
          row.get::<_, String>(5)?,
          row.get::<_, Option<String>>(6)?,
          row.get::<_, Option<String>>(7)?,
          row.get::<_, String>(8)?,
          row.get::<_, Option<String>>(9)?,
          row.get::<_, bool>(10)?,
        ))
      })?
      .collect::<Result<Vec<_>, _>>()?;

    issues
      .into_iter()
      .map(
        |(
          number,
          slug,
          title,
          status,
          severity,
          created,
          closed,
          reporter,
          body,
          origin,
          realised,
        )| {
          Ok(Issue {
            schema: ISSUE_SCHEMA.to_string(),
            number,
            origin,
            realised,
            slug,
            title,
            status: enum_from(&status)?,
            severity,
            created,
            closed,
            reporter,
            body,
          })
        },
      )
      .collect::<Result<Vec<_>, StoreError>>()
      // **IN THE ONE ORDER, NOT SQL'S** (ST0095 WP-08), as threads are.
      .map(|mut issues| {
        issues.sort_by(crate::id::record_order);
        issues
      })
  }
  /// One thread's attachments, in the order they were written.
  ///
  /// `bytes` and `sha256` are read back rather than recomputed from `text`.
  /// Recomputing would make the round trip agree with itself by construction
  /// and pin nothing -- the point of storing them is that a later read can
  /// disagree with the content and say so.
  fn attachments_of(
    conn: &rusqlite::Connection,
    thread: &str,
  ) -> Result<Vec<crate::model::Attachment>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT path, text, bytes, sha256, blob FROM attachments WHERE thread_id = ?1 ORDER BY seq",
    )?;
    let rows = stmt.query_map(params![thread], |row| {
      Ok(crate::model::Attachment {
        path: row.get(0)?,
        text: row.get(1)?,
        bytes: row.get(2)?,
        sha256: row.get(3)?,
        // Read back as stored, never re-derived from `text`, for the reason
        // the doc above already gives about `bytes` and `sha256`: a value the
        // reader reconstructs agrees with the reader by construction and can
        // never disagree with what was written.
        blob: row.get(4)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  fn related_of(conn: &rusqlite::Connection, thread: &str) -> Result<Vec<Related>, StoreError> {
    let mut stmt =
      conn.prepare("SELECT id, note FROM related WHERE thread_id = ?1 ORDER BY seq")?;
    let rows = stmt.query_map(params![thread], |row| {
      Ok(Related {
        id: row.get(0)?,
        note: row.get(1)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  fn wps_of(conn: &rusqlite::Connection, thread: &str) -> Result<Vec<WorkPackage>, StoreError> {
    let mut stmt = conn
      .prepare("SELECT seq, title, scope, scope_legacy, status, status_reason, objective, body, preamble, fiat, status_legacy, origin FROM wps WHERE thread_id = ?1 ORDER BY seq")?;
    let raw = stmt
      .query_map(params![thread], |row| {
        Ok((
          row.get::<_, crate::id::WpId>(0)?,
          row.get::<_, String>(1)?,
          row.get::<_, Option<String>>(2)?,
          row.get::<_, Option<String>>(3)?,
          row.get::<_, String>(4)?,
          row.get::<_, Option<String>>(5)?,
          row.get::<_, String>(6)?,
          row.get::<_, String>(7)?,
          row.get::<_, String>(8)?,
          row.get::<_, Option<String>>(9)?,
          row.get::<_, Option<String>>(10)?,
          row.get::<_, Option<String>>(11)?,
        ))
      })?
      .collect::<Result<Vec<_>, _>>()?;
    raw
      .into_iter()
      .map(
        |(
          seq,
          title,
          scope,
          scope_legacy,
          status,
          status_reason,
          objective,
          body,
          preamble,
          fiat,
          status_legacy,
          origin,
        )| {
          Ok(WorkPackage {
            seq,
            origin,
            title,
            scope: scope.as_deref().map(enum_from).transpose()?,
            scope_legacy: scope_legacy.map(|raw| crate::model::Legacy { raw }),
            status: enum_from(&status)?,
            status_legacy: status_legacy.map(|raw| crate::model::Legacy { raw }),
            status_reason,
            fiat: fiat.map(|raw| serde_json::from_str(&raw)).transpose()?,
            // A row written before issue 0402 may hold the other form.
            objective: crate::model::authored_section(&objective),
            body,
            preamble,
          })
        },
      )
      .collect::<Result<Vec<WorkPackage>, StoreError>>()
      // **IN THE WAIST'S ORDER, NOT SQL'S** (ST0095 WP-06). `ORDER BY seq`
      // compares the stored text, which for a git-style id is not the order
      // [`crate::id::WpId`] gives, and a thread read back in another order than
      // the one its writer holds is a record that moved under the write.
      // WP-08 orders hashed packages by creation, their `origin`, through
      // `id::record_order`, the one order every listing asks.
      .map(|mut wps| {
        wps.sort_by(crate::id::record_order);
        wps
      })
  }

  fn criteria_of(conn: &rusqlite::Connection, thread: &str) -> Result<Vec<Criterion>, StoreError> {
    let mut stmt = conn
      .prepare("SELECT id, text, kind, state FROM criteria WHERE thread_id = ?1 ORDER BY rowid")?;
    let raw = stmt
      .query_map(params![thread], |row| {
        Ok((
          row.get::<_, String>(0)?,
          row.get::<_, String>(1)?,
          row.get::<_, String>(2)?,
          row.get::<_, String>(3)?,
        ))
      })?
      .collect::<Result<Vec<_>, _>>()?;
    raw
      .into_iter()
      .map(|(id, text, kind, state)| {
        Ok(Criterion {
          id,
          text,
          kind: enum_from(&kind)?,
          state: serde_json::from_str(&state)?,
        })
      })
      .collect()
  }

  fn tests_of(
    conn: &rusqlite::Connection,
    thread: &str,
  ) -> Result<Vec<AcceptanceTest>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT id, kind, file, prose, covers, status, note, legacy, fiat FROM tests WHERE thread_id = ?1 ORDER BY rowid",
    )?;
    let raw = stmt
      .query_map(params![thread], |row| {
        Ok((
          row.get::<_, String>(0)?,
          row.get::<_, String>(1)?,
          row.get::<_, Option<String>>(2)?,
          row.get::<_, Option<String>>(3)?,
          row.get::<_, String>(4)?,
          row.get::<_, String>(5)?,
          row.get::<_, Option<String>>(6)?,
          row.get::<_, Option<String>>(7)?,
          row.get::<_, Option<String>>(8)?,
        ))
      })?
      .collect::<Result<Vec<_>, _>>()?;
    raw
      .into_iter()
      .map(
        |(id, kind, file, prose, covers, status, note, legacy, fiat)| {
          Ok(AcceptanceTest {
            id,
            kind: enum_from(&kind)?,
            file,
            prose,
            covers: serde_json::from_str(&covers)?,
            status: enum_from(&status)?,
            fiat: fiat.map(|raw| serde_json::from_str(&raw)).transpose()?,
            note,
            legacy: legacy.map(|raw| Legacy { raw }),
          })
        },
      )
      .collect()
  }

  /// The two search-index tables, the only tables [`Store::recreate_index_tables`]
  /// drops.
  pub const INDEX_TABLES: [&'static str; 2] = ["doc_sections", "src_sections"];

  /// Drop and recreate the two search-index tables from this store's own DDL,
  /// leaving them empty and readable (issue 0453).
  ///
  /// **THE DOOR `intent index rebuild` NEEDS, BECAUSE EVERY OTHER DOOR READS
  /// THE TABLE IT WOULD REPAIR.** A store whose `doc_sections` cannot be read
  /// refuses at open (issue 0447), so a rebuild that opened the ordinary way
  /// sat behind the wall it was meant to take down. Both tables are DERIVED:
  /// every row is recomputed from the model and from the files on disk, so
  /// dropping them loses nothing the caller cannot put back, and the caller is
  /// the one that puts it back.
  ///
  /// **EVERY OTHER TABLE IS READ FIRST AND NONE IS EVER DROPPED.** A table the
  /// store owns that cannot be read is not this verb's to repair, so it is
  /// named and the run stops before the first write. The fts5 shadow tables
  /// belong to the index tables and are not probed on their own.
  ///
  /// **AN fts5 TABLE WHOSE OWN SHADOW IS GONE CANNOT ALWAYS BE DROPPED** --
  /// SQLite answers `vtable constructor failed` -- and that is refused with
  /// SQLite's error rather than forced through `writable_schema`. The
  /// transaction rolls back, so the store is left as it was found.
  pub fn recreate_index_tables(&mut self) -> Result<(), StoreError> {
    let owned: Vec<String> = {
      let mut stmt = self.conn.prepare(
        "SELECT name FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name",
      )?;
      let names = stmt.query_map([], |row| row.get::<_, String>(0))?;
      let mut out = Vec::new();
      for name in names {
        let name = name?;
        let ours = Self::INDEX_TABLES
          .iter()
          .any(|t| name == *t || name.starts_with(&format!("{t}_")));
        if !ours {
          out.push(name);
        }
      }
      out
    };
    for table in &owned {
      // Names come from `sqlite_master`, never from input, and are quoted.
      let sql = format!("SELECT * FROM \"{}\" LIMIT 1", table.replace('"', "\"\""));
      let probe = self
        .conn
        .prepare(&sql)
        .and_then(|mut stmt| stmt.query([]).and_then(|mut rows| rows.next().map(|_| ())));
      probe.map_err(|cause| {
        repair_fault(cause, |cause| StoreError::IndexRepairBlocked {
          table: table.clone(),
          cause,
        })
      })?;
    }

    let tx = Self::write_tx(&mut self.conn)?;
    for table in Self::INDEX_TABLES {
      let failed = |cause| {
        repair_fault(cause, |cause| StoreError::IndexRepairFailed {
          table,
          cause,
        })
      };
      tx.execute_batch(&format!("DROP TABLE IF EXISTS {table}"))
        .map_err(failed)?;
      // A plain table put where the index was, or an index dropped without
      // its shadows, leaves shadow names behind that the recreate would
      // collide with.
      for shadow in ["data", "idx", "content", "docsize", "config"] {
        tx.execute_batch(&format!("DROP TABLE IF EXISTS {table}_{shadow}"))
          .map_err(failed)?;
      }
    }
    // The whole DDL rather than two extracted statements: every other
    // statement in it is `IF NOT EXISTS` and a no-op here, and a copy of the
    // two would be a second home for their shape.
    let recreate = |cause| {
      repair_fault(cause, |cause| StoreError::IndexRepairFailed {
        table: Self::INDEX_TABLES[0],
        cause,
      })
    };
    tx.execute_batch(DDL).map_err(recreate)?;
    tx.execute_batch(FTS_SECURE_DELETE).map_err(recreate)?;
    tx.commit()?;

    // **READ BACK THROUGH THE SAME READ THE OPEN USES**, so a table that
    // recreated and still cannot be read is reported here rather than at the
    // next command.
    let doc = self
      .conn
      .prepare(
        "SELECT owner_type, owner_id, file, seq, heading, level, body FROM doc_sections LIMIT 1",
      )
      .and_then(|mut stmt| stmt.query([]).and_then(|mut rows| rows.next().map(|_| ())));
    doc.map_err(|cause| {
      repair_fault(cause, |cause| StoreError::IndexRepairFailed {
        table: "doc_sections",
        cause,
      })
    })?;
    let src = self
      .conn
      .prepare("SELECT path, seq, start_line, end_line, kind, name, name_parts, body FROM src_sections LIMIT 1")
      .and_then(|mut stmt| stmt.query([]).and_then(|mut rows| rows.next().map(|_| ())));
    src.map_err(|cause| {
      repair_fault(cause, |cause| StoreError::IndexRepairFailed {
        table: "src_sections",
        cause,
      })
    })?;
    Ok(())
  }

  /// Every prose section in the index, in a total order.
  pub fn doc_sections(&self) -> Result<Vec<DocSection>, StoreError> {
    self.doc_sections_query(
      "SELECT owner_type, owner_id, file, seq, heading, level, body FROM doc_sections ORDER BY file, seq",
      [],
    )
  }

  /// Every file holding a section of one owner type, in no order.
  ///
  /// **NO BODY AND NO `ORDER BY`, AND THAT IS THE WHOLE OF WHY IT EXISTS.**
  /// [`Store::doc_sections`] reads every body and sorts the table by file,
  /// which SQLite does on a real store as an external merge sort spilling to
  /// temporary files. The table is FTS5, so no index can sit under this; not
  /// asking for the bodies is what keeps it cheap.
  // Issue 0354: `carried_paths` paid that sort on every index refresh.
  pub fn section_files(&self, owner_type: &str) -> Result<Vec<String>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT DISTINCT file FROM doc_sections WHERE owner_type = ?1")?;
    let rows = stmt.query_map(params![owner_type], |row| row.get::<_, String>(0))?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  /// **D35's SNAPSHOT: a byte-image of the store, taken through SQLite.**
  ///
  /// `VACUUM INTO`, and the choice is the whole arm rather than a preference
  /// (AC-03.10a). The store opens in WAL mode, so a committed transaction
  /// lives in `intent.db-wal` until something checkpoints it -- and a file
  /// copy of `intent.db` alone silently omits every such transaction. Measured
  /// on this shape: a live store with 50 rows yields 50 through `VACUUM INTO`
  /// and **0** through a naive copy, and the bad copy OPENS CLEANLY and
  /// reports no error. `fs::copy`, `cp` and a directory tar are all defects
  /// here, not slower alternatives.
  ///
  /// SQLite writes the destination itself and REFUSES a path that already
  /// exists, which is the behaviour we want: a snapshot that silently replaced
  /// an earlier one would make retention a lie. The caller creates the parent
  /// directory; nothing else about the destination is this method's business,
  /// because the layout under `.backup/` belongs to whoever owns that
  /// namespace.
  ///
  /// **What it is NOT for.** A snapshot is restorable only into a binary that
  /// speaks its schema. It is same-schema rollback, never the recovery path
  /// for a store an upgraded binary refuses -- restoring a snapshot from
  /// before a schema change reinstates the schema you were escaping. The
  /// recovery path for that is the committed extract (D35, as vc sharpened it).
  pub fn snapshot_into(&self, dest: &std::path::Path) -> Result<(), StoreError> {
    self
      .conn
      .execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])?;
    Ok(())
  }

  /// How many prose sections the index holds.
  ///
  /// **A COUNT rather than `doc_sections().len()`**, because the only caller
  /// runs it on the empty-result path of a search: loading every section's body
  /// to discover there are none would make the answer most expensive exactly
  /// when it is least informative.
  ///
  /// It exists so that "no hits" can be told apart from "nothing to hit". An
  /// unpopulated index answers every query the same way a genuine miss does,
  /// and a caller cannot tell those apart without asking this question
  /// (AC-06.4).
  /// Open a load-from-canon and record that it started (AC-03.13).
  ///
  /// **Committed on its own, before the rebuild transaction opens, and that
  /// ordering is the whole correctness of the table.** The refusal this exists
  /// to record is a SQLite failure INSIDE `Store::rebuild`'s transaction, so
  /// anything written there rolls back with it -- a store that recorded the
  /// attempt in the same transaction would forget it had ever been asked, and
  /// report the stale contents as though nothing had happened. Which is the
  /// original defect, reproduced by the fix for it.
  ///
  /// Re-entrant: an inner load joins the outer one and does not open a second
  /// row. See `Store::ingest_depth`'s note for why the outermost caller has
  /// to be the one that owns the outcome.
  pub fn begin_ingest(&mut self) -> Result<(), StoreError> {
    if self.ingest_depth == 0 {
      self
        .conn
        .execute("INSERT INTO ingests (outcome) VALUES ('attempted')", [])?;
      self.ingest_attempt = Some(self.conn.last_insert_rowid());
    }
    self.ingest_depth += 1;
    Ok(())
  }

  /// Close the load opened by [`Store::begin_ingest`], recording how it ended.
  ///
  /// Only the OUTERMOST close writes; an inner one just unwinds the depth. A
  /// close with nothing open is a no-op rather than an error, because the
  /// caller that would see that error is the error path of an ingest, and
  /// failing there would replace the operator's real refusal with a
  /// book-keeping one.
  pub fn finish_ingest(&mut self, outcome: IngestOutcome, detail: &str) -> Result<(), StoreError> {
    self.ingest_depth = self.ingest_depth.saturating_sub(1);
    if self.ingest_depth > 0 {
      return Ok(());
    }
    let Some(id) = self.ingest_attempt.take() else {
      return Ok(());
    };
    self.conn.execute(
      "UPDATE ingests
          SET outcome = ?1,
              detail = ?2,
              updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        WHERE id = ?3",
      rusqlite::params![outcome.as_str(), detail, id],
    )?;
    Ok(())
  }

  /// The most recent load of canon into this store, or `None` if none has been
  /// recorded.
  ///
  /// **`None` means no evidence, and readers must not read it as failure.** A
  /// store written before this table shipped has no rows, and so does a store
  /// warmed by a path that predates the recording; treating either as a refusal
  /// would block the egest on every upgraded project at once, for something
  /// nobody observed.
  pub fn last_ingest(&self) -> Result<Option<IngestRecord>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT id, outcome, detail, started_at, updated_at
         FROM ingests ORDER BY id DESC LIMIT 1",
    )?;
    let mut rows = stmt.query([])?;
    let Some(row) = rows.next()? else {
      return Ok(None);
    };
    Ok(Some(IngestRecord {
      id: row.get(0)?,
      outcome: row.get(1)?,
      detail: row.get(2)?,
      started_at: row.get(3)?,
      updated_at: row.get(4)?,
    }))
  }

  /// Open a backup attempt and return its id and the stamp the DATABASE gave
  /// it.
  ///
  /// **The row is written BEFORE the copy is attempted**, which is what lets a
  /// failure be distinguishable from a backup that was never due. It also
  /// solves the naming problem without a clock: the snapshot file is named from
  /// the stamp this returns, so the filename is a value the database produced
  /// rather than one the application asked for.
  pub fn begin_snapshot(&self) -> Result<(i64, String), StoreError> {
    Ok(self.conn.query_row(
      "INSERT INTO snapshots DEFAULT VALUES RETURNING id, taken_at",
      [],
      |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
  }

  /// Close a backup attempt, succeeded or failed.
  ///
  /// One method for both outcomes on purpose: two would make "forgot to record
  /// the failure" reachable, and an attempt left open forever is exactly the
  /// silent state this table exists to remove.
  pub fn finish_snapshot(
    &self,
    id: i64,
    outcome: SnapshotOutcome,
    path: Option<&str>,
    bytes: Option<u64>,
    detail: Option<&str>,
  ) -> Result<(), StoreError> {
    self.conn.execute(
      "UPDATE snapshots SET outcome = ?2, path = ?3, bytes = ?4, detail = ?5,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
      params![
        id,
        match outcome {
          SnapshotOutcome::Ok => "ok",
          SnapshotOutcome::Failed => "failed",
        },
        path,
        bytes.map(|b| b as i64),
        detail
      ],
    )?;
    Ok(())
  }

  /// Every recorded backup attempt, newest first.
  pub fn snapshots(&self) -> Result<Vec<SnapshotRecord>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT id, path, bytes, outcome, detail, taken_at FROM snapshots ORDER BY taken_at DESC, id DESC",
    )?;
    let rows = stmt.query_map([], |row| {
      Ok(SnapshotRecord {
        id: row.get(0)?,
        path: row.get(1)?,
        bytes: row.get::<_, Option<i64>>(2)?.map(|b| b as u64),
        outcome: row.get(3)?,
        detail: row.get(4)?,
        taken_at: row.get(5)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// **How many hours have passed since the newest SUCCESSFUL backup, computed
  /// entirely inside SQLite.** `None` when none has ever succeeded.
  ///
  /// The comparison is the database's, not the application's, and that is the
  /// design rather than a flourish. hv permits reading a clock to make a
  /// decision, but the cheapest way to keep that permission from eroding is to
  /// not need it: SQLite compares its own stamp against its own `now` and
  /// returns an INTERVAL. **An interval is not a time** -- it cannot be written
  /// into a record, it cannot be mistaken for one, and there is no moment at
  /// which this process knows what the time is.
  ///
  /// Only `ok` rows count. A failed attempt is not a backup, and letting one
  /// reset the staleness clock would make a schedule that runs and fails every
  /// hour look healthier than one that has never run.
  pub fn hours_since_last_good_snapshot(&self) -> Result<Option<f64>, StoreError> {
    Ok(self.conn.query_row(
      "SELECT (julianday('now') - julianday(max(taken_at))) * 24.0
         FROM snapshots WHERE outcome = 'ok'",
      [],
      |row| row.get::<_, Option<f64>>(0),
    )?)
  }

  /// Read both FTS5 search tables with the three probes `doctor` reports
  /// (issue 0442): what each one saw, and no verdict --
  /// [`crate::doctor::SearchIndexReading`] is where the readings are judged.
  ///
  /// **THE INDEX'S OWN DOCIDS, NOT A SHADOW TABLE'S.** The orphan probe reads
  /// every docid the index holds through `fts5vocab` in `instance` mode and
  /// keeps the ones with no row in `%_content`. The obvious independent probe,
  /// `%_docsize` against `%_content`, was MEASURED BLIND to 0442 on the damaged
  /// store: `sqlite3Fts5StorageDelete` removes the index records, then the
  /// docsize row, then the content row, each gated on the one before, so in
  /// that shape both shadow tables lose the row together and agree perfectly.
  /// It is still read, as the third probe, for the fault it can see: the two
  /// shadow tables disagreeing with each other.
  ///
  /// **ON THIS CONNECTION, NOT [`Store::read_only_connection`], AND THAT WAS
  /// DRIVEN.** `fts5vocab` exists only as a table somebody creates, and the
  /// read-only door's `query_only` refuses a `temp` table as firmly as a real
  /// one -- the create fails and the next statement reports "no such table".
  /// So the one write here is a `temp` object on this connection, which never
  /// touches the store's file and is dropped before this returns. Every probe
  /// reads `main` and nothing else.
  ///
  /// fts5's own check is the per-table `PRAGMA integrity_check(<table>)`,
  /// which since SQLite 3.44 calls the table's integrity method and is a read,
  /// where the `'integrity-check'` command is an `INSERT`.
  /// How many (owner_type, owner_id, file, seq) keys the prose index holds
  /// more than one row for (issue 0605): 0 on a store no writer has doubled.
  pub fn duplicated_section_keys(&self) -> Result<i64, StoreError> {
    Ok(self.conn.query_row(
      "SELECT count(*) FROM (SELECT 1 FROM doc_sections
         GROUP BY owner_type, owner_id, file, seq HAVING count(*) > 1)",
      [],
      |row| row.get(0),
    )?)
  }

  pub fn read_search_index(&self) -> Result<Vec<crate::doctor::SearchIndexReading>, StoreError> {
    // **ONE READ TRANSACTION, SO EVERY PROBE READS ONE SNAPSHOT** (issue 0450).
    // Each probe was its own statement and so its own snapshot, and a write
    // landing between them could make the orphan probe and fts5's check
    // disagree about one index. Deferred, so it takes no writer lock; the temp
    // table is created inside it and never touches the store's file.
    let tx = self.conn.unchecked_transaction()?;
    let readings = ["src_sections", "doc_sections"]
      .into_iter()
      .map(|table| read_one_search_table(&tx, table))
      .collect::<Result<Vec<_>, _>>()?;
    tx.commit()?;
    Ok(readings)
  }

  /// Backup attempts that FAILED since the newest good snapshot.
  ///
  /// **THE COMPANION TO [`Store::hours_since_last_good_snapshot`], AND IT
  /// EXISTS BECAUSE THAT ONE ANSWERS THE SYMPTOM AND THIS ONE ANSWERS THE
  /// CAUSE.** Staleness says *your newest restorable snapshot is 168h old*,
  /// which is true of a store nothing has tried to back up and equally true of
  /// one that has tried and failed every hour for a week -- **and those call
  /// for opposite actions.** The first says the mechanism is not running; the
  /// second says it is running and something is stopping it, and only the
  /// second has a `detail` naming what.
  ///
  /// **SINCE THE NEWEST GOOD ONE, NOT EVER, BECAUSE FAILURES THAT WERE
  /// FOLLOWED BY A SUCCESS ARE HISTORY.** A store backed up successfully an
  /// hour ago is healthy whatever happened last March, and a lifetime count
  /// would make every estate that ever had a bad day permanently report one.
  ///
  /// **A STORE THAT HAS NEVER SUCCEEDED COUNTS ALL OF THEM.** `coalesce(..,
  /// '')` sorts before every real stamp, so *since the last good snapshot* and
  /// *since the beginning* are one expression rather than a branch -- which is
  /// what keeps the never-succeeded case, the one that most needs reporting,
  /// off a path of its own.
  ///
  /// **`attempted` ROWS ARE NOT COUNTED AND THAT IS A STATED LIMIT.** A row
  /// left open is a process that died between [`Store::begin_snapshot`] and
  /// [`Store::finish_snapshot`] -- **or a backup running right now**, and
  /// telling those apart needs to know how long it has been open, which is a
  /// clock read this estate does not make (D42). Counting them would report a
  /// healthy in-flight backup as a failure.
  pub fn failures_since_last_good_snapshot(&self) -> Result<FailedAttempts, StoreError> {
    Ok(self.conn.query_row(
      "WITH last_good(at) AS (
         SELECT coalesce(max(taken_at), '') FROM snapshots WHERE outcome = 'ok'
       )
       SELECT
         (SELECT count(*) FROM snapshots, last_good
            WHERE outcome = 'failed' AND taken_at > last_good.at),
         (SELECT detail FROM snapshots, last_good
            WHERE outcome = 'failed' AND taken_at > last_good.at
            ORDER BY taken_at DESC, id DESC LIMIT 1)",
      [],
      |row| {
        Ok(FailedAttempts {
          attempts: row.get::<_, i64>(0)? as u32,
          newest_detail: row.get::<_, Option<String>>(1)?,
        })
      },
    )?)
  }

  /// Snapshots outside the retention window, as `(id, path)`.
  ///
  /// **The bucketing is SQL, so the retention decision is made where the
  /// stamps are.** Rust never learns a date, a week number or the current
  /// time; it receives a list of rows to forget.
  ///
  /// The rule is "keep the newest snapshot in each of the most recent N day
  /// buckets, M week buckets and K month buckets". A snapshot can be kept by
  /// any of the three, which is what makes the window roll: today's newest is
  /// held by the day rule, and as it ages out of that it is still the newest
  /// of its week, then of its month.
  ///
  /// **Only successful snapshots with a file are candidates.** A failed
  /// attempt has nothing to delete and is the audit trail this table exists
  /// for, so pruning is not allowed to quietly consume the evidence that
  /// backups have been failing.
  pub fn expired_snapshots(
    &self,
    daily: u32,
    weekly: u32,
    monthly: u32,
  ) -> Result<Vec<(i64, String)>, StoreError> {
    let mut stmt = self.conn.prepare(
      "WITH good AS (
         SELECT id, path, taken_at,
                date(taken_at) AS d,
                strftime('%Y-%W', taken_at) AS w,
                strftime('%Y-%m', taken_at) AS m
           FROM snapshots
          WHERE outcome = 'ok' AND path IS NOT NULL
       ),
       keep_day AS (
         SELECT max(taken_at) AS t FROM good GROUP BY d ORDER BY d DESC LIMIT ?1
       ),
       keep_week AS (
         SELECT max(taken_at) AS t FROM good GROUP BY w ORDER BY w DESC LIMIT ?2
       ),
       keep_month AS (
         SELECT max(taken_at) AS t FROM good GROUP BY m ORDER BY m DESC LIMIT ?3
       ),
       keep AS (
         SELECT t FROM keep_day
         UNION SELECT t FROM keep_week
         UNION SELECT t FROM keep_month
       )
       SELECT id, path FROM good
        WHERE taken_at NOT IN (SELECT t FROM keep)
        ORDER BY taken_at",
    )?;
    let rows = stmt.query_map(params![daily, weekly, monthly], |row| {
      Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Every good snapshot but the newest `keep`, oldest first -- `backup.keep`'s
  /// rule. Failed attempts are never returned: they have no file, and they are
  /// the record `doctor` reads.
  pub fn snapshots_beyond_newest(&self, keep: u32) -> Result<Vec<(i64, String)>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT id, path FROM snapshots
        WHERE outcome = 'ok' AND path IS NOT NULL
          AND id NOT IN (
            SELECT id FROM snapshots
             WHERE outcome = 'ok' AND path IS NOT NULL
             ORDER BY taken_at DESC, id DESC LIMIT ?1
          )
        ORDER BY taken_at, id",
    )?;
    let rows = stmt.query_map(params![keep], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Drop a snapshot's row, once its file is gone.
  ///
  /// Deleted rather than marked, because this row's whole subject is a file
  /// that exists; once it does not, a retained row would make `backup --list`
  /// report snapshots nobody can restore from. The failure rows are what stay.
  pub fn forget_snapshot(&self, id: i64) -> Result<(), StoreError> {
    self
      .conn
      .execute("DELETE FROM snapshots WHERE id = ?1", params![id])?;
    Ok(())
  }

  /// How many distinct FILES of CANON the prose index holds.
  ///
  /// **SCOPED TO CANON'S HALF, because the table now holds two.** The
  /// repository's own prose lives here too, under `owner_type = file`, and
  /// counting it as canon would make the freshness block report one corpus's
  /// size as another's.
  ///
  /// Sections are what the index stores and files are what an operator counts,
  /// so the freshness block reports files: "3 sections" says nothing about
  /// whether the tree was read, and one file split six ways is one file.
  pub fn canon_doc_file_count(&self) -> Result<usize, StoreError> {
    let count: i64 = self.conn.query_row(
      "SELECT count(DISTINCT file) FROM doc_sections WHERE owner_type <> ?1",
      params![crate::prose::FILE_OWNER],
      |row| row.get(0),
    )?;
    Ok(count as usize)
  }

  pub fn doc_section_count(&self) -> Result<usize, StoreError> {
    let n: i64 = self
      .conn
      .query_row("SELECT count(*) FROM doc_sections", [], |row| row.get(0))?;
    Ok(n as usize)
  }

  /// Append one envelope to the event log.
  /// Record that something just happened. **The DB assigns the time** (D42);
  /// the stamp it assigned is returned, because the caller has no other way to
  /// learn it and must never compute it.
  pub fn append_event(&self, e: &Envelope) -> Result<String, StoreError> {
    let landed = Self::write_landed(&self.conn, e, Stamp::ByTheDatabase)?;
    let ts = landed.ts.clone();
    self.landed_events.borrow_mut().push(landed);
    Ok(ts)
  }

  /// The events written since the last call, oldest first, each carrying the
  /// stamp the database gave it -- and the list is emptied, so each event is
  /// handed out once. The `landed_events` field says why this lives on the
  /// store.
  pub fn take_landed_events(&self) -> Vec<Envelope> {
    self.landed_events.take()
  }

  /// Insert every committed event file's envelope whose id the log does not
  /// hold, and skip the rest (ST0078 P1). Returns the ids it inserted, in the
  /// order given.
  ///
  /// **ADDITIVE, AND THAT IS THE WHOLE CONTRACT.** A file whose id is already a
  /// row changes nothing, even if its bytes differ -- an event is written once,
  /// and the row is the record this machine holds. And nothing is DELETED
  /// because its file is absent: a local act that was never committed is still
  /// a fact. The stamp is the file's own (`Stamp::CarriedFromTheExtract`),
  /// because re-stamping would rewrite when it happened to the moment of the
  /// pull. One transaction, so a pull's events land together. The ingest pass
  /// that already holds the writer lock takes them through
  /// [`Held::ingest_events`] instead; both are `insert_absent_events`.
  pub fn ingest_events(&mut self, events: &[Envelope]) -> Result<Vec<String>, StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let taken = insert_absent_events(&tx, events)?;
    tx.commit()?;
    Ok(taken)
  }

  /// Every event id the log holds, for doctor's store-stale reading of the
  /// committed event files.
  pub fn event_ids(&self) -> Result<std::collections::HashSet<String>, StoreError> {
    let mut stmt = self.conn.prepare("SELECT id FROM event_log")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut out = std::collections::HashSet::new();
    for row in rows {
      out.insert(row?);
    }
    Ok(out)
  }

  /// Take an envelope back from the committed extract, carrying the time it
  /// was originally written with.
  ///
  /// **A different act from [`Store::append_event`], and the difference is the
  /// whole of D42.** Recording that something happens NOW is the database's
  /// job. Reinstating a record of something that happened THEN is transport,
  /// and re-stamping it would rewrite history to the moment of the restore --
  /// turning a clone of yesterday's extract into a log that claims everything
  /// happened today.
  pub fn restore_event(&self, e: &Envelope) -> Result<String, StoreError> {
    Self::write_event(&self.conn, e, Stamp::CarriedFromTheExtract)
  }

  /// [`Store::write_event`], handing back the envelope as the database wrote
  /// it: the same record, carrying the stamp the INSERT returned. The stamp is
  /// read here and never passed in, so no signature accepts a time (D42); this
  /// is what the committed event file of a landed act is written from.
  fn write_landed(
    conn: &rusqlite::Connection,
    e: &Envelope,
    stamp: Stamp,
  ) -> Result<Envelope, StoreError> {
    let ts = Self::write_event(conn, e, stamp)?;
    Ok(Envelope { ts, ..e.clone() })
  }

  /// THE ONLY PLACE AN ENVELOPE BECOMES A ROW. Takes anything that derefs to a
  /// `Connection`, so the standalone append and the one inside a mutation's
  /// transaction are the same code.
  fn write_event(
    conn: &rusqlite::Connection,
    e: &Envelope,
    stamp: Stamp,
  ) -> Result<String, StoreError> {
    let payload = serde_json::to_string(&e.payload)?;
    // ONE insert in two forms, and the only difference is whether `ts` is
    // named. Omitting the column is what lets the DEFAULT fire, which is the
    // mechanism D42 asks for -- there is no application-side expression to
    // get wrong, and `RETURNING` reads back what the database actually wrote
    // rather than what we hoped it would.
    let ts = match stamp {
      Stamp::ByTheDatabase => conn.query_row(
        "INSERT INTO event_log (id, principal, project_id, op, subject_type, subject_id, payload) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) RETURNING ts",
        params![e.id, e.principal, e.project_id, e.op, e.subject.kind, e.subject.id, payload],
        |row| row.get(0),
      )?,
      Stamp::CarriedFromTheExtract => conn.query_row(
        "INSERT INTO event_log (id, ts, principal, project_id, op, subject_type, subject_id, payload) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) RETURNING ts",
        params![e.id, e.ts, e.principal, e.project_id, e.op, e.subject.kind, e.subject.id, payload],
        |row| row.get(0),
      )?,
    };
    Ok(ts)
  }

  /// The DONE cutoff, or `None` when the project has never flushed.
  ///
  /// **THE ONE HOME FOR THIS VALUE.** It used to be derived from the maximum
  /// `todo.flush` stamp in the log, which made it history -- and D53 took
  /// history out of the working tree, so it could not cross a clone. Every
  /// flushed thread came back on a fresh clone and `doctor` reported the
  /// committed `todo.md` as hand-edited, permanently.
  ///
  /// `None` covers both an absent singleton and a NULL column, deliberately:
  /// they are the same fact, and distinguishing them would make a caller reason
  /// about whether the row had been created yet.
  pub fn todo_watermark(&self) -> Result<Option<String>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT todo_watermark FROM project WHERE id = 1")?;
    let mut rows = stmt.query([])?;
    match rows.next()? {
      Some(row) => Ok(row.get::<_, Option<String>>(0)?),
      None => Ok(None),
    }
  }

  /// Record a project state as its `project.json` carries it: the DONE cutoff,
  /// and the canon's format as the file's schema. One write for one file, so
  /// the two values never come from different reads of it.
  ///
  /// An UPSERT rather than an UPDATE, so the singleton does not have to exist
  /// first. A store created by [`DDL`] has the table and no row; a store that
  /// came up the migration ladder has the row already. **Two creation paths and
  /// one write** -- an UPDATE would silently affect zero rows on the first of
  /// them, which is a flush that reports success and changes nothing.
  pub fn set_project_state(&self, state: &crate::model::ProjectState) -> Result<(), StoreError> {
    self.conn.execute(
      "INSERT INTO project (id, todo_watermark, canon_schema) VALUES (1, ?1, ?2)
       ON CONFLICT (id) DO UPDATE SET
         todo_watermark = excluded.todo_watermark,
         canon_schema = excluded.canon_schema,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
      params![state.todo_watermark, state.schema],
    )?;
    Ok(())
  }

  /// The canon's format, spelled as the schema the project's `project.json`
  /// carries, for [`crate::canon_format::CanonFormat::of_project`] to read.
  /// `None` covers an absent singleton and a NULL column, as
  /// [`Store::todo_watermark`] does: both are 3.4.0's format, as an absent file
  /// is.
  pub fn canon_schema(&self) -> Result<Option<String>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT canon_schema FROM project WHERE id = 1")?;
    let mut rows = stmt.query([])?;
    match rows.next()? {
      Some(row) => Ok(row.get::<_, Option<String>>(0)?),
      None => Ok(None),
    }
  }

  /// Every envelope, oldest first.
  ///
  /// Ordered by id rather than by `ts`: a ULID is lexically sortable by its
  /// own timestamp prefix, so it gives a total order even for two events
  /// minted inside the same millisecond -- which `ts` alone does not.
  /// Every distinct `op` the log holds, with how many rows carry it.
  ///
  /// **A `GROUP BY` RATHER THAN [`Self::events`] AND A FOLD, BECAUSE THE CALLER
  /// IS `doctor`.** Doctor has to be the command that still works when the
  /// others have stopped, and reading every envelope to learn 21 strings makes
  /// its cost grow with history for an answer whose size does not. The count
  /// rides along because a report naming an op nobody recognises is asked "how
  /// much of it is there" immediately, and the answer separates one stray row
  /// from a decade of them.
  pub fn op_census(&self) -> Result<Vec<(String, usize)>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT op, COUNT(*) FROM event_log GROUP BY op ORDER BY op")?;
    let rows = stmt.query_map([], |row| {
      Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as usize))
    })?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  pub fn events(&self) -> Result<Vec<Envelope>, StoreError> {
    self.envelopes("ORDER BY id", [])
  }

  /// The stamp the log holds for the event `id`, or `None` where it holds no
  /// such event: one keyed read, so a record's created day costs one row and
  /// never the whole log (ST0095 WP-10, issue 0732).
  pub fn event_stamp(
    &self,
    id: &str,
  ) -> Result<Option<crate::event::LoggedStamp<'static>>, StoreError> {
    use rusqlite::OptionalExtension;
    Ok(
      self
        .conn
        .query_row("SELECT ts FROM event_log WHERE id = ?1", [id], |row| {
          crate::event::LoggedStamp::of_log_row(row, 0)
        })
        .optional()?,
    )
  }

  /// The log's rows as envelopes, narrowed and ordered by `clause`: the one
  /// place a row becomes an [`Envelope`] again, for [`Self::events`] and
  /// [`Self::wb_text_events`].
  fn envelopes(
    &self,
    clause: &str,
    params: impl rusqlite::Params,
  ) -> Result<Vec<Envelope>, StoreError> {
    let mut stmt = self.conn.prepare(&format!(
      "SELECT id, ts, principal, project_id, op, subject_type, subject_id, payload FROM event_log {clause}"
    ))?;
    let rows = stmt.query_map(params, |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, String>(2)?,
        row.get::<_, String>(3)?,
        row.get::<_, String>(4)?,
        row.get::<_, String>(5)?,
        row.get::<_, String>(6)?,
        row.get::<_, String>(7)?,
      ))
    })?;
    let mut out = Vec::new();
    for row in rows {
      let (id, ts, principal, project_id, op, subject_type, subject_id, payload) = row?;
      out.push(Envelope {
        id,
        ts,
        principal,
        project_id,
        op,
        subject: crate::event::Subject {
          kind: subject_type,
          id: subject_id,
        },
        payload: serde_json::from_str(&payload)?,
      });
    }
    Ok(out)
  }

  /// A deterministic, ordered dump of the DERIVED tables, for equality
  /// checks (the D01 rebuild-identity invariant). Excludes the event log,
  /// which is not derived.
  ///
  /// **It was called `snapshot` and the name is now spoken for.** D35 gives
  /// "snapshot" a precise meaning -- a byte-image of the store at a schema,
  /// good for same-schema rollback and nothing else -- and this is a LOGICAL
  /// dump of six tables in JSON, which is a different object with different
  /// properties: it survives a schema change, it cannot be restored from, and
  /// it deliberately omits data. Two referents for one word on one type is how
  /// a reader connects a ratified decision to the wrong method.
  /// Hydrate every node's board out of the store, one [`Board`] per node.
  ///
  /// **Items and messages are ordered by their ROWID, not by a stamp**, because
  /// every row a migration inserts in one pass shares one `recorded_at` and a
  /// stamp cannot order them. Insertion order is the board's only cross-node
  /// ordering for migrated content, so it is what the read preserves and what
  /// every view then renders.
  ///
  /// **A MESSAGE BELONGS TO ITS SENDER'S BOARD AND A MARK TO ITS RECIPIENT'S**
  /// (issue 0612), so every field of a board is its own node's to write, and
  /// a node that commits its own `board.json` commits every row it changed.
  /// Both lists read in `mid` order, which is send order in every clone.
  pub fn hydrate_boards(&self) -> Result<Vec<Board>, StoreError> {
    Self::hydrate_boards_on(&self.conn)
  }

  /// [`Store::hydrate_boards`] on any connection, so a restore reads the boards
  /// it is about to change inside its own transaction.
  fn hydrate_boards_on(conn: &rusqlite::Connection) -> Result<Vec<Board>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT moniker, name, role, session_id, heartbeat_at, status, focus, claims, recorded_at, \
       authored_at, migrated_at, remit, retired_at, retired_reason FROM wb_node ORDER BY moniker",
    )?;
    let nodes = stmt
      .query_map([], |row| {
        Ok((
          row.get::<_, String>(0)?,
          row.get::<_, String>(1)?,
          row.get::<_, String>(2)?,
          row.get::<_, Option<String>>(3)?,
          row.get::<_, String>(4)?,
          row.get::<_, String>(5)?,
          row.get::<_, String>(6)?,
          row.get::<_, String>(7)?,
          row.get::<_, String>(8)?,
          row.get::<_, Option<String>>(9)?,
          row.get::<_, Option<String>>(10)?,
          row.get::<_, Option<String>>(11)?,
          row.get::<_, Option<String>>(12)?,
          row.get::<_, Option<String>>(13)?,
        ))
      })?
      .collect::<Result<Vec<_>, _>>()?;

    let mut boards = Vec::new();
    for (
      moniker,
      name,
      role,
      session_id,
      heartbeat_at,
      status,
      focus,
      claims,
      recorded_at,
      authored_at,
      migrated_at,
      remit,
      retired_at,
      retired_reason,
    ) in nodes
    {
      let node = WbNode {
        moniker: moniker.clone(),
        name,
        role,
        session_id,
        heartbeat_at,
        status: enum_from(&status)?,
        focus,
        claims: serde_json::from_str(&claims)?,
        recorded_at,
        authored_at,
        migrated_at,
        remit,
        retired: match (retired_at, retired_reason) {
          (Some(at), Some(reason)) => Some(crate::model::WbRetired { at, reason }),
          _ => None,
        },
      };
      boards.push(Board {
        schema: BOARD_SCHEMA.to_string(),
        items: Self::hydrate_items(conn, &moniker)?,
        sent: Self::hydrate_sent(conn, &moniker)?,
        handled: Self::hydrate_handled(conn, &moniker)?,
        node,
      });
    }
    Ok(boards)
  }

  /// Every moniker that holds items or messages and is not on the roster.
  pub fn wb_orphans(&self) -> Result<Vec<WbOrphans>, StoreError> {
    Self::wb_orphans_on(&self.conn)
  }

  /// [`Store::wb_orphans`] on any connection: the ONE read both the restore's
  /// delete and the sync preview's warning take, so they name the same rows.
  fn wb_orphans_on(conn: &rusqlite::Connection) -> Result<Vec<WbOrphans>, StoreError> {
    // A message is its SENDER's row and a mark its RECIPIENT's (issue 0612).
    let mut stmt = conn.prepare(
      "SELECT node, sum(items), sum(messages), sum(marks) FROM ( \
         SELECT node, 1 AS items, 0 AS messages, 0 AS marks FROM wb_item \
         UNION ALL SELECT sender, 0, 1, 0 FROM wb_message \
         UNION ALL SELECT recipient, 0, 0, 1 FROM wb_mark \
       ) WHERE node NOT IN (SELECT moniker FROM wb_node) GROUP BY node ORDER BY node",
    )?;
    let rows = stmt.query_map([], |r| {
      Ok(WbOrphans {
        node: r.get(0)?,
        items: r.get::<_, i64>(1)? as usize,
        messages: r.get::<_, i64>(2)? as usize,
        marks: r.get::<_, i64>(3)? as usize,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// The ids of every item, in exactly the order [`Store::hydrate_boards`]
  /// reads them -- node by moniker, then id -- so an index into its flattened
  /// boards is an index here. A message and a mark are addressed by their
  /// `mid` and need no such map (issue 0612).
  fn wb_item_ids(conn: &rusqlite::Connection) -> Result<Vec<i64>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT i.id FROM wb_item i JOIN wb_node n ON n.moniker = i.node ORDER BY n.moniker, i.id",
    )?;
    let ids = stmt.query_map([], |r| r.get(0))?;
    Ok(ids.collect::<Result<Vec<_>, _>>()?)
  }

  fn hydrate_items(conn: &rusqlite::Connection, node: &str) -> Result<Vec<WbItem>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT node, kind, seq, text, state, archived_at, recorded_at, authored_at, edited_at \
       FROM wb_item WHERE node = ?1 ORDER BY id",
    )?;
    let rows = stmt
      .query_map(params![node], |row| {
        Ok((
          row.get::<_, String>(0)?,
          row.get::<_, String>(1)?,
          row.get::<_, u32>(2)?,
          row.get::<_, String>(3)?,
          row.get::<_, String>(4)?,
          row.get::<_, Option<String>>(5)?,
          row.get::<_, String>(6)?,
          row.get::<_, Option<String>>(7)?,
          row.get::<_, Option<String>>(8)?,
        ))
      })?
      .collect::<Result<Vec<_>, _>>()?;
    rows
      .into_iter()
      .map(
        |(node, kind, seq, text, state, archived_at, recorded_at, authored_at, edited_at)| {
          Ok(WbItem {
            node,
            kind: enum_from(&kind)?,
            seq,
            text,
            state: enum_from(&state)?,
            archived_at,
            recorded_at,
            authored_at,
            edited_at,
          })
        },
      )
      .collect()
  }

  /// The messages `sender` sent, as its board carries them, in `mid` order.
  fn hydrate_sent(conn: &rusqlite::Connection, sender: &str) -> Result<Vec<WbSent>, StoreError> {
    let mut stmt = conn.prepare(
      "SELECT mid, recipient, body, re, fyi, recorded_at, authored_at, edited_at, archived_at \
       FROM wb_message WHERE sender = ?1 ORDER BY mid",
    )?;
    let rows = stmt.query_map(params![sender], |row| {
      Ok(WbSent {
        id: row.get(0)?,
        recipient: row.get(1)?,
        body: row.get(2)?,
        re: row.get(3)?,
        fyi: row.get::<_, i64>(4)? != 0,
        recorded_at: row.get(5)?,
        authored_at: row.get(6)?,
        edited_at: row.get(7)?,
        archived_at: row.get(8)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// The marks `recipient` holds, as its board carries them, in `mid` order.
  fn hydrate_handled(
    conn: &rusqlite::Connection,
    recipient: &str,
  ) -> Result<Vec<WbHandled>, StoreError> {
    let mut stmt = conn
      .prepare("SELECT mid, sender, handled_at FROM wb_mark WHERE recipient = ?1 ORDER BY mid")?;
    let rows = stmt.query_map(params![recipient], |row| {
      Ok(WbHandled {
        id: row.get(0)?,
        sender: row.get(1)?,
        handled_at: row.get(2)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Every message addressed to `recipient`, joined with the recipient's mark:
  /// what its inbox holds, live and handled, in `mid` order (issue 0612).
  ///
  /// **THE JOIN IS THE ONE PLACE A MESSAGE AND ITS MARK MEET**, so every reader
  /// that asks whether a message is handled -- `wb pickup`, `wb show`, `wb
  /// status`, the bound -- asks the same two tables the same way.
  pub fn wb_inbox(&self, recipient: &str) -> Result<Vec<WbMessage>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT m.mid, m.sender, m.recipient, m.body, m.re, m.fyi, k.handled_at, m.recorded_at, \
       m.authored_at, m.edited_at, m.archived_at \
       FROM wb_message m LEFT JOIN wb_mark k ON k.mid = m.mid \
       WHERE m.recipient = ?1 ORDER BY m.mid",
    )?;
    let rows = stmt.query_map(params![recipient], |row| {
      let handled_at: Option<String> = row.get(6)?;
      Ok(WbMessage {
        id: row.get(0)?,
        sender: row.get(1)?,
        recipient: row.get(2)?,
        body: row.get(3)?,
        re: row.get(4)?,
        fyi: row.get::<_, i64>(5)? != 0,
        state: match handled_at {
          Some(_) => WbMessageState::Handled,
          None => WbMessageState::Live,
        },
        handled_at,
        recorded_at: row.get(7)?,
        authored_at: row.get(8)?,
        edited_at: row.get(9)?,
        archived_at: row.get(10)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// The marks `recipient` holds on messages no board in this store carries
  /// yet (issue 0612): a clone can take the recipient's commit before the
  /// sender's. Kept, counted by nothing, and listed by `wb show --all`.
  pub fn wb_marks_awaiting(&self, recipient: &str) -> Result<Vec<WbHandled>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT k.mid, k.sender, k.handled_at FROM wb_mark k WHERE k.recipient = ?1 \
       AND NOT EXISTS (SELECT 1 FROM wb_message m WHERE m.mid = k.mid) ORDER BY k.mid",
    )?;
    let rows = stmt.query_map(params![recipient], |row| {
      Ok(WbHandled {
        id: row.get(0)?,
        sender: row.get(1)?,
        handled_at: row.get(2)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Run one whiteboard verb's writes, and record the verb.
  ///
  /// **THE ROWS AND THE EVENT SHARE ONE TRANSACTION** (D42, issue 0411), which
  /// is the shape a thread mutation already has: the log cannot hold an act
  /// the board does not, or a board row no act explains. The database stamps
  /// the event, and the writers stamp `updated_at`, from the clock at the
  /// write.
  ///
  /// **A VERB THAT MOVED NO ROW COMMITS NOTHING AND RECORDS NOTHING** -- see
  /// [`WbWrite`] -- and still returns what `write` answered, because "nothing
  /// moved" is an answer the caller reports.
  pub fn wb_write<T>(
    &mut self,
    event: &Envelope,
    write: impl FnOnce(&mut WbWrite<'_>) -> Result<T, StoreError>,
  ) -> Result<T, StoreError> {
    self.wb_write_then_record(write, |_| event.clone())
  }

  /// [`Self::wb_write`], for a verb whose event names what its write moved
  /// (issue 0627): `event` is built from the write's answer, inside the same
  /// transaction, so the log names exactly the rows that moved and never a row
  /// a concurrent write took out of the selection.
  pub fn wb_write_then_record<T>(
    &mut self,
    write: impl FnOnce(&mut WbWrite<'_>) -> Result<T, StoreError>,
    event: impl FnOnce(&T) -> Envelope,
  ) -> Result<T, StoreError> {
    let mut w = WbWrite {
      tx: Self::write_tx(&mut self.conn)?,
      moved: 0,
    };
    let out = write(&mut w)?;
    if w.moved > 0 {
      let landed = Self::write_landed(&w.tx, &event(&out), Stamp::ByTheDatabase)?;
      w.tx.commit()?;
      self.landed_events.borrow_mut().push(landed);
    }
    Ok(out)
  }

  /// Run one whiteboard verb's writes and record them by AMENDING the event
  /// that already carries what they replace, rather than appending one (issue
  /// 0523, case 1).
  ///
  /// **THE ONE ACT THAT REWRITES A RECORD, AND ITS LICENCE IS THE CALLER'S.**
  /// An event file is written once and never rewritten because a COMMITTED
  /// event is history. One no commit holds yet has published nothing: it is a
  /// local draft of history, and appending a correction beside it would carry
  /// the text being withdrawn into the very commit that must not hold it. So
  /// the caller establishes that no commit holds `amended`'s file, and this
  /// keeps the event's id and stamp and replaces its payload.
  ///
  /// **THE ROWS AND THE AMENDED EVENT SHARE ONE TRANSACTION**, as
  /// [`Self::wb_write`]'s rows and event do, and a write that moved no row
  /// amends nothing. The amended envelope joins the landed events carrying the
  /// stamp the log holds, so the act's file is rewritten in the write set that
  /// lands its views.
  pub fn wb_amend<T>(
    &mut self,
    amended: &Envelope,
    write: impl FnOnce(&mut WbWrite<'_>) -> Result<T, StoreError>,
  ) -> Result<T, StoreError> {
    let mut w = WbWrite {
      tx: Self::write_tx(&mut self.conn)?,
      moved: 0,
    };
    let out = write(&mut w)?;
    if w.moved > 0 {
      // `RETURNING` through `query_row`, so an id the log does not hold is an
      // error rather than a silent no-op amendment.
      let ts: String = w.tx.query_row(
        "UPDATE event_log SET payload = ?2 WHERE id = ?1 RETURNING ts",
        params![amended.id, serde_json::to_string(&amended.payload)?],
        |row| row.get(0),
      )?;
      w.tx.commit()?;
      self.landed_events.borrow_mut().push(Envelope {
        ts,
        ..amended.clone()
      });
    }
    Ok(out)
  }

  /// One item's text and its `recorded_at`, by its board address, live or
  /// archived; `None` when no item has that address.
  pub fn wb_item_text(
    &self,
    node: &str,
    kind: &str,
    seq: u32,
  ) -> Result<Option<(String, String)>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT text, recorded_at FROM wb_item WHERE node = ?1 AND kind = ?2 AND seq = ?3",
    )?;
    let mut rows = stmt.query(params![node, kind, seq])?;
    match rows.next()? {
      Some(row) => Ok(Some((row.get(0)?, row.get(1)?))),
      None => Ok(None),
    }
  }

  /// The events that can carry the text a node wrote -- its `wb.add`,
  /// `wb.decide`, `wb.ask`, `wb.announce` and `wb.edit` -- oldest first (issue
  /// 0523).
  pub fn wb_text_events(&self, node: &str) -> Result<Vec<Envelope>, StoreError> {
    self.envelopes(
      "WHERE subject_type = 'node' AND subject_id = ?1 \
       AND op IN ('wb.add', 'wb.decide', 'wb.ask', 'wb.announce', 'wb.edit') ORDER BY id",
      params![node],
    )
  }

  /// The stamp of the item written next after `seq` among one node's items of
  /// `kind`, live or archived, or `None` when none has been (issue 0523).
  /// Items of one kind are numbered in the order they are written, so this is
  /// the next write of that kind on that board.
  pub fn wb_next_item_stamp(
    &self,
    node: &str,
    kind: &str,
    seq: u32,
  ) -> Result<Option<String>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT recorded_at FROM wb_item WHERE node = ?1 AND kind = ?2 AND seq > ?3 \
       ORDER BY seq LIMIT 1",
    )?;
    let mut rows = stmt.query(params![node, kind, seq])?;
    match rows.next()? {
      Some(row) => Ok(Some(row.get(0)?)),
      None => Ok(None),
    }
  }

  /// Every message `sender` sent `recipient`, handled or live, in the order
  /// they were sent (issue 0523). The order is the inbox's own, `mid` order
  /// (issue 0612), so a message's position among those headed with one minute
  /// never changes, in this clone or any other.
  pub fn wb_messages_between(
    &self,
    sender: &str,
    recipient: &str,
  ) -> Result<Vec<MessageRow>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT id, body, recorded_at, archived_at FROM wb_message \
       WHERE sender = ?1 AND recipient = ?2 ORDER BY mid",
    )?;
    let rows = stmt.query_map(params![sender, recipient], |row| {
      Ok(MessageRow {
        id: row.get(0)?,
        body: row.get(1)?,
        recorded_at: row.get(2)?,
        archived_at: row.get(3)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Whether the message on row `id` is archived, and whether a mark names it
  /// (issue 0627): what an archive that moved nothing tells its caller.
  pub fn wb_message_archived_and_handled(&self, id: i64) -> Result<(bool, bool), StoreError> {
    Ok(self.conn.query_row(
      "SELECT m.archived_at IS NOT NULL, \
       EXISTS (SELECT 1 FROM wb_mark k WHERE k.mid = m.mid) \
       FROM wb_message m WHERE m.id = ?1",
      params![id],
      |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
  }

  /// The messages `sender` sent that their recipients still hold live, as
  /// (recipient, send instant), to `recipient` alone where one is named, in
  /// `mid` order (issue 0627): what an archive of the handled ones leaves.
  pub fn wb_sent_live(
    &self,
    sender: &str,
    recipient: Option<&str>,
  ) -> Result<Vec<(String, String)>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT m.recipient, m.recorded_at FROM wb_message m \
       WHERE m.sender = ?1 AND (?2 IS NULL OR m.recipient = ?2) \
       AND NOT EXISTS (SELECT 1 FROM wb_mark k WHERE k.mid = m.mid) ORDER BY m.mid",
    )?;
    let rows = stmt.query_map(params![sender, recipient], |row| {
      Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Is this node's board the model's, rather than its markdown on disk?
  /// The board's team declaration, or `None` for a board that declares no
  /// profile (ST0092 WP-03).
  pub fn wb_declaration(&self) -> Result<Option<crate::model::TeamDeclaration>, StoreError> {
    Self::wb_declaration_on(&self.conn)
  }

  /// [`Store::wb_declaration`] on any connection, for a write that derives from
  /// the declaration inside its own transaction.
  fn wb_declaration_on(
    conn: &rusqlite::Connection,
  ) -> Result<Option<crate::model::TeamDeclaration>, StoreError> {
    use rusqlite::OptionalExtension;
    let row = conn
      .query_row(
        "SELECT base, layers, mediator, human, readme_baseline FROM wb_declaration WHERE id = 1",
        [],
        |row| {
          Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
          ))
        },
      )
      .optional()?;
    let Some((base, layers, mediator, human, readme_baseline)) = row else {
      return Ok(None);
    };
    Ok(Some(crate::model::TeamDeclaration {
      schema: crate::model::DECLARATION_SCHEMA.to_string(),
      base,
      layers: serde_json::from_str(&layers)?,
      mediator,
      human,
      readme_baseline,
    }))
  }

  pub fn wb_node_migrated(&self, moniker: &str) -> Result<bool, StoreError> {
    let migrated: i64 = self.conn.query_row(
      "SELECT count(*) FROM wb_node WHERE moniker = ?1 AND migrated_at IS NOT NULL",
      params![moniker],
      |row| row.get(0),
    )?;
    Ok(migrated > 0)
  }

  /// A node's two liveness stamps: the `heartbeat_at` the store holds and the
  /// `authored_at` its hand-authored header claimed, `None` where it claimed
  /// none.
  ///
  /// **READ FROM THE ROW, SO NO CALLER HOLDS A TIME.** `wb migrate` reports
  /// both after its carry (issue 0497), and both are the values the carry's own
  /// write left, never a clock read on the side.
  pub fn wb_node_heartbeats(&self, moniker: &str) -> Result<(String, Option<String>), StoreError> {
    Ok(self.conn.query_row(
      "SELECT heartbeat_at, authored_at FROM wb_node WHERE moniker = ?1",
      params![moniker],
      |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
  }

  /// Is this moniker on the roster?
  pub fn wb_node_exists(&self, moniker: &str) -> Result<bool, StoreError> {
    let n: i64 = self.conn.query_row(
      "SELECT count(*) FROM wb_node WHERE moniker = ?1",
      params![moniker],
      |r| r.get(0),
    )?;
    Ok(n > 0)
  }

  /// Every registered moniker, in roster order.
  pub fn wb_monikers(&self) -> Result<Vec<String>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT moniker FROM wb_node ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// How many LIVE messages one inbox holds against its bound -- an inbox being
  /// one ordered (sender, recipient) pair, which is the shape the file form
  /// already has.
  ///
  /// **A CARRIED ENTRY DOES NOT COUNT** (vc, ruled 2026-09-14). The bound is
  /// backpressure on a live conversation, and a migration is not one: only a
  /// carried row holds an `authored_at`, and it stays out of the count until the
  /// recipient's first `wb clear`, which marks it handled with the rest.
  pub fn wb_live_message_count(&self, sender: &str, recipient: &str) -> Result<usize, StoreError> {
    // Issue 0374: carried rows counted, so an inbox migrated over the bound refused its sender's next ask.
    // A live message is one no mark names (issue 0612).
    let n: i64 = self.conn.query_row(
      "SELECT count(*) FROM wb_message m WHERE m.sender = ?1 AND m.recipient = ?2 \
       AND m.authored_at IS NULL AND NOT EXISTS (SELECT 1 FROM wb_mark k WHERE k.mid = m.mid)",
      params![sender, recipient],
      |r| r.get(0),
    )?;
    Ok(n as usize)
  }

  /// How many messages addressed to each node no mark names, by recipient
  /// (issue 0612): `wb status`'s count, carried entries included, as it has
  /// always counted them.
  pub fn wb_live_counts(&self) -> Result<std::collections::BTreeMap<String, usize>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT m.recipient, count(*) FROM wb_message m \
       WHERE NOT EXISTS (SELECT 1 FROM wb_mark k WHERE k.mid = m.mid) GROUP BY m.recipient",
    )?;
    let rows = stmt.query_map([], |r| {
      Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
  }

  /// Each node's last pickup on this machine, by moniker: the stamp of its
  /// newest `wb.pickup` event (issue 0675). Those events are machine-scoped and
  /// never reach canon, so a store ingested fresh from canon holds none, and a
  /// node absent here has no pickup recorded on this machine.
  pub fn wb_last_pickups(&self) -> Result<std::collections::BTreeMap<String, String>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT subject_id, max(ts) FROM event_log \
       WHERE op = 'wb.pickup' AND subject_type = 'node' GROUP BY subject_id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
  }

  /// How many LIVE items one node holds of one kind.
  pub fn wb_live_item_count(&self, node: &str, kind: &str) -> Result<usize, StoreError> {
    let n: i64 = self.conn.query_row(
      "SELECT count(*) FROM wb_item WHERE node = ?1 AND kind = ?2 AND state = 'live'",
      params![node, kind],
      |r| r.get(0),
    )?;
    Ok(n as usize)
  }

  /// Read one node's claims.
  pub fn wb_claims(&self, node: &str) -> Result<Vec<String>, StoreError> {
    let raw: String = self.conn.query_row(
      "SELECT claims FROM wb_node WHERE moniker = ?1",
      params![node],
      |r| r.get(0),
    )?;
    Ok(serde_json::from_str(&raw)?)
  }

  /// Make the whiteboard tables hold a set of boards, moving only the rows
  /// that differ -- see [`WbWrite`]'s restore for how.
  ///
  /// **`recorded_at` MUST NOT BE A COLUMN DEFAULT, AND A RESTORE IS WHY.** A
  /// restore inserts rows, so a `DEFAULT CURRENT_TIMESTAMP` would stamp a
  /// carried row with the moment of the sync -- rewriting history silently and
  /// indistinguishably from a correct value. The value is carried from the
  /// board being written, which is what makes the round trip lossless in both
  /// directions.
  ///
  /// **THE OTHER DOOR TO [`WbWrite`], AND IT WRITES NO `wb.*` EVENT.** A
  /// restore is not a board verb: its act is the sync that called it, which
  /// the sync records, and a board event here would claim a node did what the
  /// disk did.
  pub fn replace_boards(&mut self, boards: &[Board]) -> Result<(), StoreError> {
    let mut w = WbWrite {
      tx: Self::write_tx(&mut self.conn)?,
      moved: 0,
    };
    w.restore(boards)?;
    w.tx.commit()?;
    Ok(())
  }

  /// Make the store hold the declaration the canon file carries, or none, for
  /// the doors that carry boards from disk (ST0092 WP-03). Like
  /// [`Self::replace_boards`] it writes no event: its act is the sync.
  pub fn replace_declaration(
    &mut self,
    declaration: Option<&crate::model::TeamDeclaration>,
  ) -> Result<(), StoreError> {
    let mut w = WbWrite {
      tx: Self::write_tx(&mut self.conn)?,
      moved: 0,
    };
    w.restore_declaration(declaration)?;
    w.tx.commit()?;
    Ok(())
  }

  pub fn derived_dump(&self) -> Result<serde_json::Value, StoreError> {
    let mut out = serde_json::Map::new();
    for table in ["threads", "related", "wps", "criteria", "tests", "issues"] {
      out.insert(table.to_string(), self.dump_table(table)?);
    }
    Ok(serde_json::Value::Object(out))
  }

  // -------------------------------------------------------------------------
  // The file index (sync) and doc sections (prose ingest)
  //
  // Both are DB-only and derived from the WORKING TREE rather than from canon,
  // so `rebuild` leaves them alone and `snapshot` excludes them: they answer
  // "what is on disk right now", which is a different question from "what does
  // the committed canon say", and conflating the two is how a stale index gets
  // mistaken for truth.
  // -------------------------------------------------------------------------

  /// Replace the whole file index in one transaction.
  ///
  /// **Delete-missing then upsert-present, rather than wipe-and-reload**
  /// (AC-02.8). A path has durable identity across scans, so wiping the table
  /// would re-fire `created_at` on every sync and the column would silently
  /// mean `updated_at`. The observable content is identical either way -- what
  /// changes is whether "when did this store first index this path" survives
  /// the next scan.
  pub fn replace_file_index(&mut self, entries: &[FileEntry]) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let keep = serde_json::to_string(&entries.iter().map(|e| &e.path).collect::<Vec<_>>())?;
    tx.execute(
      "DELETE FROM file_index WHERE path NOT IN (SELECT value FROM json_each(?1))",
      params![keep],
    )?;
    upsert_file_entries(&tx, entries)?;
    tx.commit()?;
    Ok(())
  }

  /// Replace the whole index scope table in one transaction.
  ///
  /// **DELETE-MISSING THEN UPSERT-PRESENT**, for the reason
  /// [`Store::replace_file_index`] gives about its own table: a path has
  /// durable identity across reconciles, so wiping would re-fire `created_at`
  /// every time and the column would silently mean `updated_at`.
  ///
  /// **AND THE DELETE IS UNCONDITIONAL HERE BECAUSE THIS TABLE HAS ONE
  /// WRITER.** That is the whole of rung 20: the index and the change detector
  /// each own a table, so neither has to know the other's population to know
  /// which rows are stale. A row this survey did not produce is a path that has
  /// left the index's scope, full stop.
  pub fn replace_index_files(&mut self, rows: &[crate::index::Row]) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let keep = serde_json::to_string(&rows.iter().map(|r| &r.path).collect::<Vec<_>>())?;
    tx.execute(
      "DELETE FROM index_file WHERE path NOT IN (SELECT value FROM json_each(?1))",
      params![keep],
    )?;
    for r in rows {
      upsert_index_row(&tx, r)?;
    }
    tx.commit()?;
    Ok(())
  }

  /// Write one piece of a refresh: the index rows of the files it moved and of
  /// the files that have gone, and the sections and symbols of every path it
  /// names, all in ONE transaction (issue I00da1a4).
  ///
  /// **ONE TRANSACTION, BECAUSE THE INDEX ROW SAYS WHAT THE ROWS BESIDE IT WERE
  /// READ FROM.** The index rows, the sections and the symbols were three
  /// transactions. When a later one failed, the files stayed marked as read at
  /// their hash and extractor version with no symbols behind them, so the next
  /// reconcile found nothing to read again and the symbols stayed lost. Now a
  /// piece lands whole or not at all, and a piece that did not land is read
  /// again.
  ///
  /// **NOT [`Store::replace_index_files`], AND THE DIFFERENCE IS THE WHOLE
  /// POINT OF AN INCREMENTAL PASS.** That one is told the entire scope and
  /// deletes what it was not told about; this one is told about a subtree, so
  /// deleting the rest would unindex the project every time one file changed.
  /// The removals are named by the caller rather than inferred here, because
  /// only the caller knows which subtree it asked about. An upserted row is
  /// never deleted first, so its `created_at` keeps its meaning.
  ///
  /// **THE PATHS ARE NAMED APART FROM THE CONTENT, and that is what makes a
  /// removal expressible.** A file that has gone, or one the parser found
  /// nothing in, contributes no rows, so a write that took its scope from the
  /// content it was given could never empty anything.
  ///
  /// **NO FTS5 `rebuild` HERE, WHERE THE WHOLESALE WRITERS KEEP ONE.** A
  /// rebuild re-derives the index from the whole content table, which after a
  /// scoped delete is the whole corpus, so every refresh re-read every section
  /// in the project. Both tables carry FTS5 `secure-delete` (schema 26), so the
  /// scoped delete writes none of the tombstones the rebuild cleared.
  ///
  /// **AND EACH PIECE CHECKS `src_sections` AFTER A DELETE, AND REBUILDS IT IN
  /// THE SAME WRITE WHEN FTS5 OBJECTS** (hv, 3.2.2) -- see `repair_if_damaged`
  /// for why a secure delete can leave the index damaged. In its own write, a
  /// reader never sees the damage. The repair is returned, never swallowed, so
  /// every door that refreshes can say it ran.
  // Issue 0355: as built 2026-09-14, a one-file refresh spent 717 ms rebuilding
  // both tables.
  pub fn write_index_piece(
    &mut self,
    upserts: &[crate::index::Row],
    removed: &[String],
    content: &crate::index::reconcile::Content,
  ) -> Result<Option<crate::index::IndexRepair>, StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    stage_gone(&tx, removed)?;
    tx.execute(
      "DELETE FROM index_file WHERE path IN (SELECT path FROM temp.gone)",
      [],
    )?;
    for r in upserts {
      upsert_index_row(&tx, r)?;
    }
    let named: Vec<String> = upserts
      .iter()
      .map(|r| r.path.clone())
      .chain(removed.iter().cloned())
      .collect();
    stage_gone(&tx, &named)?;
    tx.execute(
      "DELETE FROM doc_sections WHERE owner_type = ?1 AND file IN (SELECT path FROM temp.gone)",
      params![crate::prose::FILE_OWNER],
    )?;
    let deleted = tx.execute(
      "DELETE FROM src_sections WHERE path IN (SELECT path FROM temp.gone)",
      [],
    )?;
    tx.execute(
      "DELETE FROM symbols WHERE path IN (SELECT path FROM temp.gone)",
      [],
    )?;
    for s in &content.prose {
      insert_doc_section(&tx, s)?;
    }
    for s in &content.source {
      insert_src_section(&tx, s)?;
    }
    insert_symbols(&tx, &content.symbols)?;
    let repaired = match deleted {
      0 => None,
      _ => repair_if_damaged(&tx, "src_sections")?,
    };
    tx.commit()?;
    Ok(repaired)
  }

  /// Check one search table and rebuild it when fts5's check objects, in one
  /// write: `repair_if_damaged` on its own, for the door that runs it outside
  /// a refresh -- intentd's scheduled sweep, for `doc_sections`, whose check is
  /// too dear for every watcher refresh.
  pub fn repair_search_table(
    &mut self,
    table: &str,
  ) -> Result<Option<crate::index::IndexRepair>, StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let repaired = repair_if_damaged(&tx, table)?;
    tx.commit()?;
    Ok(repaired)
  }

  /// Every row the index holds, in path order.
  pub fn index_files(&self) -> Result<Vec<crate::index::Row>, StoreError> {
    let mut stmt = self.conn.prepare(&format!(
      "SELECT {INDEX_FILE_COLUMNS} FROM index_file ORDER BY path"
    ))?;
    let rows = stmt.query_map([], index_row_of)?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  /// The row the index holds for one path, or `None` when it holds none: a
  /// search may name a file the index has never read (ST4ef9a52, for an
  /// outline's verdict).
  pub fn index_row(&self, path: &str) -> Result<Option<crate::index::Row>, StoreError> {
    use rusqlite::OptionalExtension;
    Ok(
      self
        .conn
        .query_row(
          &format!("SELECT {INDEX_FILE_COLUMNS} FROM index_file WHERE path = ?1"),
          params![path],
          index_row_of,
        )
        .optional()?,
    )
  }

  /// Record the files a projection just LANDED, leaving every other row alone
  /// (0260).
  ///
  /// The index answered "what did the store last read"; with this it answers
  /// "what did the store last read OR WRITE", which is the provenance a canon
  /// file needs before an egest may overwrite it. Without it a file the store
  /// wrote after its last ingest looks moved, and store-ahead -- the state
  /// `sync --to-disk` exists to repair -- would be refused.
  ///
  /// Not [`Store::replace_file_index`]: a projection writes a handful of files,
  /// so deleting the rest would unindex files nobody touched.
  pub fn record_file_entries(&mut self, entries: &[FileEntry]) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    upsert_file_entries(&tx, entries)?;
    tx.commit()?;
    Ok(())
  }

  /// Forget the files a verb just REMOVED from disk, leaving every other row
  /// alone (issue 0638), as [`Store::record_file_entries`] records the files a
  /// verb landed.
  ///
  /// The file index is what the store believes is on disk, so a row that
  /// outlives the file a verb took away is a false belief whether or not a
  /// reader trips on it. Not [`Store::replace_file_index`], which is the sync
  /// scan's whole-set writer: a verb removes a handful of files and knows
  /// nothing of the rest.
  ///
  /// **NO FILE IS NO WRITE** (issue I6a03b0f): most verbs remove nothing, and
  /// an empty delete took the writer lock all the same, so it could wait for
  /// it, and fail on it, with nothing to say.
  pub fn forget_file_entries(&mut self, paths: &[String]) -> Result<(), StoreError> {
    if paths.is_empty() {
      return Ok(());
    }
    let tx = Self::write_tx(&mut self.conn)?;
    tx.execute(
      "DELETE FROM file_index WHERE path IN (SELECT value FROM json_each(?1))",
      params![serde_json::to_string(paths)?],
    )?;
    tx.commit()?;
    Ok(())
  }

  /// This connection's `PRAGMA data_version` (issue `0441`).
  ///
  /// **IT MOVES WHEN ANOTHER CONNECTION COMMITS AND NEVER FOR THIS ONE'S OWN
  /// WRITES**, which is SQLite's definition and exactly the question a render
  /// has to ask of the store it was taken from. It needs nothing from the
  /// writers: a counter every writer had to bump in its own transaction would
  /// be a discipline, and this is a property of the file.
  pub fn data_version(&self) -> Result<i64, StoreError> {
    Ok(
      self
        .conn
        .pragma_query_value(None, "data_version", |row| row.get(0))?,
    )
  }

  /// Take the writer lock and keep it only if no other connection has
  /// committed since `baseline` was read on this one (issue `0441`).
  ///
  /// **`None` HAS ALREADY LET THE LOCK GO AND WRITTEN NOTHING**: the unused
  /// transaction is dropped. **`Some` HOLDS IT UNTIL [`Held::release`]**, so
  /// whatever the caller does in between -- files on disk, and the file index
  /// recording them -- happens while no writer can commit a row those files
  /// would then contradict. The version is read inside the transaction, after
  /// the lock is taken, so a commit that landed while this waited for it moves
  /// the version too.
  pub fn hold_unless_moved(&mut self, baseline: i64) -> Result<Option<Held<'_>>, StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let now: i64 = tx.pragma_query_value(None, "data_version", |row| row.get(0))?;
    if now != baseline {
      return Ok(None);
    }
    Ok(Some(Held { tx }))
  }

  /// Every indexed file, ordered by path.
  pub fn file_index(&self) -> Result<Vec<FileEntry>, StoreError> {
    Self::read_file_index(&self.conn)
  }

  /// What the file index records, read now, as the store's last render of each
  /// path: project-relative path to sha256, `clean` rows only (issue 0630).
  /// Doctor's skew check asks it, to tell a view a write is still landing from
  /// a hand edit, and so does a write, of a view it is about to render over
  /// (issue I6a03b0f).
  ///
  /// **A VIEW'S ROW IS ITS RENDERER'S, BECAUSE NOTHING ELSE WRITES IT.** The
  /// renderers record the bytes they landed as `clean`, and a scan carries a
  /// view's row forward without ever writing one (`ingest::index_rows`). `clean`
  /// is still asked, so a row a scan wrote before that held, and left `changed`,
  /// excuses nothing.
  pub fn last_renders(&self) -> Result<std::collections::BTreeMap<String, String>, StoreError> {
    Ok(
      self
        .file_index()?
        .into_iter()
        .filter(|row| row.state == crate::sync::FileState::Clean)
        .map(|row| (row.path, row.sha256))
        .collect(),
    )
  }

  /// The one reader of the file index, on whatever connection or transaction
  /// the caller holds -- [`Store::rebuild_deciding`] reads it under its lock.
  fn read_file_index(conn: &rusqlite::Connection) -> Result<Vec<FileEntry>, StoreError> {
    let mut stmt = conn
      .prepare("SELECT path, size, mtime, sha256, state, findings FROM file_index ORDER BY path")?;
    let rows = stmt.query_map([], |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, i64>(1)?,
        row.get::<_, String>(2)?,
        row.get::<_, String>(3)?,
        row.get::<_, String>(4)?,
        row.get::<_, String>(5)?,
      ))
    })?;
    let mut out = Vec::new();
    for row in rows {
      let (path, size, mtime, sha256, state, findings) = row?;
      out.push(FileEntry {
        path,
        size: size as u64,
        mtime,
        sha256,
        state: serde_json::from_value(serde_json::Value::String(state))?,
        findings: serde_json::from_str(&findings)?,
      });
    }
    Ok(out)
  }

  /// Replace the CANON half of the prose index with what `emit` derives from
  /// the records this store holds, and return it.
  ///
  /// **THE RECORDS ARE READ UNDER THE WRITER LOCK THE REPLACEMENT HOLDS** (issue
  /// Ic29ed93). Derived from records read before it, the whole half went back
  /// to what they said: a record a peer committed meanwhile lost its newer
  /// words, and one the peer filed left the index.
  ///
  /// **FOR THE DOORS THAT REPLACE THE ESTATE**: an ingest, a restore, an
  /// upgrade and the index's own rebuild. A write to one record takes
  /// [`Store::commit_mutation`], and a board's takes
  /// [`Store::refresh_board_sections`].
  ///
  /// **THE PROSE TABLE HAS TWO WRITERS AND THEY DELETE ONLY THEIR OWN ROWS.**
  /// The canon ingest owns every section that belongs to an entity; the search
  /// index owns the sections that belong to a FILE on disk
  /// ([`Store::replace_file_sections`]). Both write here on purpose -- one
  /// table means one query answers over canon prose and repository prose alike,
  /// which is the point of widening the corpus at all.
  ///
  /// **THAT IS NOT THE ARRANGEMENT `file_index` AND `index_file` REFUSED, and
  /// the difference is what makes it safe.** There, neither corpus was a subset
  /// of the other and no row said which writer had produced it, so a
  /// delete-missing could not be scoped and the writer that ran last deleted
  /// the other's rows. Here the row carries its own answer in `owner_type`, so
  /// each writer names its own half in SQL and knows nothing about the other's.
  pub fn rederive_doc_sections(
    &mut self,
    emit: ProseEmitter<'_>,
  ) -> Result<Vec<DocSection>, StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let sections = Self::rederive_on(&tx, emit)?;
    tx.commit()?;
    Ok(sections)
  }

  /// The body [`Store::rederive_doc_sections`] and [`Store::warm_if_cold`] run
  /// inside their own transaction.
  fn rederive_on(
    conn: &rusqlite::Connection,
    emit: ProseEmitter<'_>,
  ) -> Result<Vec<DocSection>, StoreError> {
    let sections = emit(
      &Self::hydrate_threads(conn, None)?,
      &Self::hydrate_issues(conn, None)?,
      &Self::hydrate_boards_on(conn)?,
      Self::wb_declaration_on(conn)?.as_ref(),
    );
    Self::write_doc_sections(conn, &sections, ProseHalf::Canon)?;
    Ok(sections)
  }

  /// Bring the boards' sections up to the boards this store holds, and return
  /// the boards and the declaration they were derived from.
  ///
  /// `before` is the sections of the boards the caller held, so the write names
  /// the owners its board write moved and no others (issue Ic29ed93). The
  /// boards are read under the writer lock the write holds, so a peer's board
  /// write lands wholly before or wholly after both.
  pub fn refresh_board_sections(
    &mut self,
    before: &[DocSection],
    emit: impl FnOnce(&[Board], Option<&crate::model::TeamDeclaration>) -> Vec<DocSection>,
  ) -> Result<(Vec<Board>, Option<crate::model::TeamDeclaration>), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let boards = Self::hydrate_boards_on(&tx)?;
    let declaration = Self::wb_declaration_on(&tx)?;
    let after = emit(&boards, declaration.as_ref());
    Self::write_prose_change(&tx, &ProseChange::between(before, after))?;
    tx.commit()?;
    Ok((boards, declaration))
  }

  /// Write what one act did to the prose index: the sections of the owners it
  /// changed, and no others (issue Ic29ed93).
  ///
  /// **NO `rebuild`, SO THE WRITER LOCK IS HELD FOR THE ACT'S OWN SECTIONS AND
  /// ONE SCAN OF THE TABLE.** A `rebuild` reads every row the delete left, which
  /// is every section the act did not change. `secure-delete` is on (schema
  /// 26), so the delete writes none of the tombstones a `rebuild` clears, as in
  /// [`Store::write_index_piece`].
  ///
  /// **AND NO CHECK OF THE TABLE, FOR THE SAME REASON.** A secure delete can
  /// leave the index damaged (see `repair_if_damaged`), and a write of this
  /// kind neither finds that nor heals it. Doctor reports it, and intentd's
  /// sweep ([`Store::repair_search_table`]) or `intent index rebuild` heals it.
  fn write_prose_change(
    conn: &rusqlite::Connection,
    change: &ProseChange,
  ) -> Result<(), StoreError> {
    if change.is_empty() {
      return Ok(());
    }
    conn.execute(
      "DELETE FROM doc_sections WHERE (owner_type, owner_id) IN \
       (SELECT value ->> 0, value ->> 1 FROM json_each(?1))",
      params![serde_json::to_string(change.owners())?],
    )?;
    for s in change.sections() {
      insert_doc_section(conn, s)?;
    }
    Ok(())
  }

  /// Replace ONE NODE's whiteboard prose: the `.history/` snapshots its folds
  /// left behind, carried as documents by `wb migrate`.
  ///
  /// **SCOPED TO THE NODE, so migrating one board cannot empty another's
  /// history**, and re-running the verb over the same node replaces what it
  /// wrote rather than doubling it -- which is the one part of a migration that
  /// is safe to repeat, because the source file is still the authority for it.
  pub fn replace_wb_sections_for(
    &mut self,
    node: &str,
    sections: &[DocSection],
  ) -> Result<(), StoreError> {
    for s in sections {
      debug_assert_eq!(
        s.owner_type,
        crate::prose::WB_OWNER,
        "a whiteboard section's owner_type is what tells the writers apart"
      );
      debug_assert_eq!(
        s.owner_id, node,
        "a section written under this node's scope belongs to this node"
      );
    }
    let tx = Self::write_tx(&mut self.conn)?;
    Self::write_doc_sections(&tx, sections, ProseHalf::Whiteboard(node))?;
    tx.commit()?;
    Ok(())
  }

  /// Replace the FILE half of the prose index: the repository's own prose,
  /// which the search index owns. See [`Store::rederive_doc_sections`].
  pub fn replace_file_sections(&mut self, sections: &[DocSection]) -> Result<(), StoreError> {
    for s in sections {
      debug_assert_eq!(
        s.owner_type,
        crate::prose::FILE_OWNER,
        "a file section's owner_type is what tells the two writers apart"
      );
    }
    let tx = Self::write_tx(&mut self.conn)?;
    Self::write_doc_sections(&tx, sections, ProseHalf::Files)?;
    tx.commit()?;
    Ok(())
  }

  /// THE ONLY PLACE ONE HALF IS REPLACED WHOLE, for the same Highlander reason
  /// as [`Store::write_thread`].
  fn write_doc_sections(
    conn: &rusqlite::Connection,
    sections: &[DocSection],
    half: ProseHalf,
  ) -> Result<(), StoreError> {
    Self::secure_delete(conn, "doc_sections", false)?;
    match half {
      ProseHalf::Canon => conn.execute(
        "DELETE FROM doc_sections WHERE owner_type NOT IN (?1, ?2)",
        params![crate::prose::FILE_OWNER, crate::prose::WB_OWNER],
      ),
      ProseHalf::Files => conn.execute(
        "DELETE FROM doc_sections WHERE owner_type = ?1",
        params![crate::prose::FILE_OWNER],
      ),
      ProseHalf::Whiteboard(node) => conn.execute(
        "DELETE FROM doc_sections WHERE owner_type = ?1 AND owner_id = ?2",
        params![crate::prose::WB_OWNER, node],
      ),
    }?;
    // **THE `DELETE` EMPTIES THE ROWS AND LEAVES THE INDEX BEHIND** (issue
    // 0234, second mechanism). Deleting from an FTS5 table does not remove a
    // row's terms from the inverted index; with `secure-delete` off, as here,
    // it writes a DELETE MARKER for each one into `doc_sections_data`. Those
    // markers would accumulate with every replacement for the life of the
    // store, and nothing reports it: the row count is correct, the content
    // table is the right size, `VACUUM` reclaims nothing because tombstones are
    // live data rather than free pages, and searches keep answering correctly
    // the whole time.
    //
    // Measured on the worst project in the estate: 859 sections holding 5 MB
    // of content, against 589 MB of `doc_sections_data`. After the rebuild
    // below the same store is 14.8 MB, down from 2.3 GB, with search intact.
    //
    // **`'rebuild'` RATHER THAN `'delete-all'`, AND THIS WAS DRIVEN, NOT
    // ASSUMED.** `delete-all` is the idiom that first suggests itself and
    // SQLite refuses it here -- *"'delete-all' may only be used with a
    // contentless or external content fts5 table"* -- so it would have failed
    // at runtime on a path with no test. `rebuild` re-derives the index from
    // the content table, and truncates what it replaces.
    //
    // **IT READS THE OTHER HALVES, WHICH THE DELETE LEFT, SO IT COSTS WHAT THEY
    // HOLD** (issue Ic29ed93): on this repository's store it was the dearest
    // step of a replacement. So a write to one record does not come here; it
    // takes `Store::write_prose_change`.
    conn.execute(
      "INSERT INTO doc_sections(doc_sections) VALUES('rebuild')",
      [],
    )?;
    Self::secure_delete(conn, "doc_sections", true)?;
    // **THE CANON HALF INSERTS ONLY WHAT ITS DELETE REMOVED** (issue 0605). Its
    // delete spares the file and whiteboard halves, so a file or whiteboard
    // section handed to it is a row that is already there: inserting it was
    // one more copy per write, and a scoped ingest that read the store's
    // sections back doubled both halves every time it ran.
    let owned = |s: &&DocSection| match half {
      ProseHalf::Canon => crate::prose::is_canon_owned(&s.owner_type),
      ProseHalf::Files | ProseHalf::Whiteboard(_) => true,
    };
    for s in sections.iter().filter(owned) {
      insert_doc_section(conn, s)?;
    }
    Ok(())
  }

  /// Set FTS5 `secure-delete` on one search table, inside the caller's
  /// transaction (issue 0420).
  ///
  /// **OFF ACROSS A WHOLESALE DELETE AND ITS `rebuild`, AND ON AGAIN BEFORE THE
  /// TRANSACTION ENDS.** Under `secure-delete` each deleted row rewrites the
  /// index pages holding its terms, and the `rebuild` that follows re-derives
  /// the whole index and discards that work, so the index ends identical either
  /// way and only the time the writer lock is held differs -- and that
  /// transaction is the writer lock every ingest holds (the measurement is in
  /// issue 0420's landing commit). It is restored inside the same transaction,
  /// so a rollback cannot leave it off: issue 0355's scoped refresh door and
  /// `Store::write_prose_change` delete with no `rebuild` after it and rely on
  /// it being on.
  fn secure_delete(conn: &rusqlite::Connection, table: &str, on: bool) -> Result<(), StoreError> {
    conn.execute(
      &format!("INSERT INTO {table}({table}, rank) VALUES('secure-delete', ?1)"),
      params![i32::from(on)],
    )?;
    Ok(())
  }

  /// Replace the source half of the search index in one transaction.
  ///
  /// **ONE WRITER, SO THE DELETE IS UNCONDITIONAL**, unlike the prose table it
  /// sits beside: nothing else writes code rows, so a row this pass did not
  /// produce is a file that has left the corpus.
  ///
  /// The `rebuild` is `Store::write_doc_sections`'s, for the reason recorded
  /// there: a `DELETE` from an FTS5 table leaves a tombstone per row in the
  /// inverted index, and wholesale replacement is this table's only write
  /// pattern, so without this they accumulate for the life of the store with
  /// nothing reporting it.
  pub fn replace_src_sections(
    &mut self,
    sections: &[crate::index::source::Section],
  ) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    Self::secure_delete(&tx, "src_sections", false)?;
    tx.execute("DELETE FROM src_sections", [])?;
    tx.execute(
      "INSERT INTO src_sections(src_sections) VALUES('rebuild')",
      [],
    )?;
    Self::secure_delete(&tx, "src_sections", true)?;
    for s in sections {
      insert_src_section(&tx, s)?;
    }
    tx.commit()?;
    Ok(())
  }

  /// Replace the symbols of NAMED PATHS, in one transaction.
  ///
  /// The paths are passed separately from the symbols for
  /// [`Store::write_index_piece`]'s reason: a file the parser found nothing
  /// in, or one that has gone, contributes no rows, so a call deriving its
  /// scope from its input could never empty anything.
  pub fn replace_symbols_for(
    &mut self,
    paths: &[String],
    symbols: &[crate::index::symbols::Symbol],
  ) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    stage_gone(&tx, paths)?;
    tx.execute(
      "DELETE FROM symbols WHERE path IN (SELECT path FROM temp.gone)",
      [],
    )?;
    insert_symbols(&tx, symbols)?;
    tx.commit()?;
    Ok(())
  }

  /// Record that the search index was reconciled, by the database clock
  /// (issue 0369, D42). A reconcile that found nothing still ran, so it stamps.
  pub fn stamp_reconciled(&mut self) -> Result<(), StoreError> {
    self.conn.execute(
      "INSERT INTO index_state (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET \
       reconciled_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), \
       updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
      [],
    )?;
    Ok(())
  }

  /// Record a reconcile of the WHOLE tree, by the database clock (ST4ef9a52,
  /// WP 6baaa180): it is a reconcile, so it stamps `reconciled_at` as
  /// [`Store::stamp_reconciled`] does, and it stamps `built_at` with the same
  /// read of the clock. **ONLY A WHOLE-TREE RECONCILE CALLS THIS.** A refresh
  /// of changed paths does not, so an index that a watcher filled one change
  /// at a time never reads as built.
  pub fn stamp_built(&mut self) -> Result<(), StoreError> {
    self.conn.execute(
      "INSERT INTO index_state (id, built_at) VALUES (1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) \
       ON CONFLICT (id) DO UPDATE SET \
       reconciled_at = excluded.built_at, \
       built_at = excluded.built_at, \
       updated_at = excluded.built_at",
      [],
    )?;
    Ok(())
  }

  /// When the search index last read the whole tree, or `None` when it never
  /// has.
  pub fn built_at(&self) -> Result<Option<String>, StoreError> {
    use rusqlite::OptionalExtension;
    Ok(
      self
        .conn
        .query_row("SELECT built_at FROM index_state WHERE id = 1", [], |row| {
          row.get(0)
        })
        .optional()?
        .flatten(),
    )
  }

  /// When the search index was last reconciled, as that reconcile stamped it.
  pub fn reconciled_at(&self) -> Result<Option<String>, StoreError> {
    use rusqlite::OptionalExtension;
    Ok(
      self
        .conn
        .query_row(
          "SELECT reconciled_at FROM index_state WHERE id = 1",
          [],
          |row| row.get(0),
        )
        .optional()?,
    )
  }

  /// The measured size of the index's tables in bytes, read from `dbstat`
  /// (issue 0373), and the whole store's from its page count. An FTS5 table's
  /// bytes are in its shadow tables and a table's indexes count with it.
  pub fn index_sizes(&self) -> Result<std::collections::BTreeMap<String, u64>, StoreError> {
    let mut sizes = std::collections::BTreeMap::new();
    let mut stmt = self.conn.prepare(
      "SELECT family, SUM(pgsize) FROM (SELECT CASE \
         WHEN name LIKE 'src_sections%' THEN 'src_sections' \
         WHEN name LIKE 'doc_sections%' THEN 'doc_sections' \
         WHEN name LIKE 'symbols%' THEN 'symbols' \
         WHEN name = 'index_file' OR name LIKE 'sqlite_autoindex_index_file%' THEN 'index_file' \
         WHEN name LIKE 'resolved%' OR name LIKE 'sqlite_autoindex_resolved%' \
           OR name LIKE 'resolution%' OR name LIKE 'sqlite_autoindex_resolution%' THEN 'resolved' \
       END AS family, pgsize FROM dbstat) WHERE family IS NOT NULL GROUP BY family",
    )?;
    let rows = stmt.query_map([], |row| {
      Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
      let (family, bytes) = row?;
      sizes.insert(family, u64::try_from(bytes).unwrap_or(0));
    }
    let pages: i64 = self
      .conn
      .query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = self
      .conn
      .query_row("PRAGMA page_size", [], |row| row.get(0))?;
    sizes.insert(
      "store".to_string(),
      u64::try_from(pages.saturating_mul(page_size)).unwrap_or(0),
    );
    Ok(sizes)
  }

  /// The language the index recorded for a path, if it recorded one.
  ///
  /// **ONE HOME FOR A PATH'S LANGUAGE.** `src_sections` deliberately does not
  /// carry it: a fact in two tables disagrees the first time a file is
  /// reclassified, and this is a lookup on a primary key.
  pub fn index_lang(&self, path: &str) -> Result<Option<String>, StoreError> {
    match self.conn.query_row(
      "SELECT lang FROM index_file WHERE path = ?1",
      params![path],
      |row| row.get::<_, Option<String>>(0),
    ) {
      Ok(lang) => Ok(lang),
      // A path the index does not hold has no language, which is an answer and
      // not a failure: a search may name a file the index has never read.
      Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
      Err(e) => Err(e.into()),
    }
  }

  /// Record vectors, replacing any this chunk and model already had.
  ///
  /// **THE WIDTH IS CHECKED AGAINST THE ROW'S OWN `dims`**, because a vector
  /// stored at the wrong width is not a smaller vector: it scores, at a
  /// position nobody can account for.
  pub fn record_embeddings(&mut self, rows: &[crate::embed::Stored]) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    for row in rows {
      let mut bytes = Vec::with_capacity(row.vector.len() * 4);
      for value in &row.vector {
        bytes.extend_from_slice(&value.to_le_bytes());
      }
      tx.execute(
        "INSERT INTO embeddings (chunk_id, model, dims, vector) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (chunk_id, model) DO UPDATE SET
           dims = excluded.dims,
           vector = excluded.vector,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![row.chunk_id, row.model, row.vector.len() as i64, bytes],
      )?;
    }
    tx.commit()?;
    Ok(())
  }

  /// Every vector one model produced, in chunk order.
  ///
  /// **ONE MODEL AT A TIME, BY THE SIGNATURE.** A reader that could ask for
  /// "all the vectors" would get a set it must not compare, and the mistake
  /// would be a ranking rather than an error.
  pub fn embeddings_of(&self, model: &str) -> Result<Vec<crate::embed::Stored>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT chunk_id, model, dims, vector FROM embeddings WHERE model = ?1 ORDER BY chunk_id",
    )?;
    let rows = stmt.query_map(params![model], |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, i64>(2)? as usize,
        row.get::<_, Vec<u8>>(3)?,
      ))
    })?;
    let mut out = Vec::new();
    for row in rows {
      let (chunk_id, model, dims, bytes) = row?;
      // **A BLOB THAT IS NOT A WHOLE NUMBER OF f32s, OR NOT `dims` OF THEM, IS
      // SKIPPED RATHER THAN TRUNCATED.** A short vector still has a cosine, so
      // reading one would put a damaged row in the ranking at a plausible
      // position; leaving it out is the only answer that does not lie.
      if bytes.len() != dims * 4 {
        continue;
      }
      let vector = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
      out.push(crate::embed::Stored {
        chunk_id,
        model,
        vector,
      });
    }
    Ok(out)
  }

  /// Every symbol in one FILE, in the order a reader meets them (AC-24.3's
  /// `--outline`).
  ///
  /// **THE SIBLING OF [`Self::symbols_named`] AND IT ASKS THE OTHER QUESTION.**
  /// `symbols_named` asks *where is this name*, by the name and never by a part
  /// of one, because the Highlander question is exact; this asks *what is in
  /// this file*, which is the question an agent asks INSTEAD of reading the
  /// whole file -- and answering it from the index is where the saving is, not
  /// in racing grep.
  pub fn symbols_in(&self, path: &str) -> Result<Vec<crate::index::symbols::Symbol>, StoreError> {
    // No DISTINCT: issue 0358's duplicate is resolved at extraction (ST0076
    // WP-01), so a duplicate row here is a defect to see, not to hide.
    self.symbol_rows(
      &format!(
        "SELECT {SYMBOL_COLUMNS} FROM symbols WHERE path = ?1 \
         ORDER BY start_line, name, name_line, name_col"
      ),
      &[&path],
    )
  }

  /// Every symbol this name names: the symbol's own name, whole or by its last
  /// segments after `::` or `.`, or a definition's container or a reference's
  /// qualifier joined with its name (issues Id8c1962 and I46783aa). Elixir
  /// writes a module's whole dotted name as its symbol's name, and a reader
  /// asks for it by the last segment, so `LogText` finds the module
  /// `Laksa.LogText`, and `LogText.render` finds the calls written through it.
  ///
  /// **A SYMBOL WHOSE OWN NAME IS THE ASKED TEXT COMES FIRST**, then the rest,
  /// each part ordered by path then line. A short name also finds the longer
  /// names that end with it, so `Store` finds the struct `Store` and then the
  /// module `Laksa.Store`, and a capped answer keeps the exact name.
  ///
  /// **BY SEGMENTS, NEVER BY A PART OF ONE, BECAUSE THE QUESTION IS EXACT.**
  /// `--kind def <name>` asks whether a thing with this name already exists --
  /// the Highlander check -- and a prefix or substring match answers a
  /// different and softer question, so `Error` does not find `AddressError`.
  /// The lexical tier beside it is where an approximate search belongs, and it
  /// answers the same query in the same envelope.
  ///
  /// **THE READ NARROWS AND [`crate::search::symbol_named`] JUDGES**, as in
  /// [`Self::symbols_filtered`]. The read keeps every name that holds the asked
  /// text's [`crate::search::last_segment`], a superset of the symbols the rule
  /// names, and the rule decides each row. A part of a name cannot seek the
  /// `name` index, so the read takes its rowids from a scan of that index,
  /// which is smaller than the table, and reads only those rows.
  pub fn symbols_named(
    &self,
    name: &str,
  ) -> Result<Vec<crate::index::symbols::Symbol>, StoreError> {
    let segment = crate::search::last_segment(name);
    let mut symbols = self.symbol_rows(
      &format!(
        "SELECT {SYMBOL_COLUMNS} FROM symbols WHERE rowid IN \
         (SELECT rowid FROM symbols WHERE instr(name, ?1) > 0) ORDER BY path, start_line"
      ),
      &[&segment],
    )?;
    symbols.retain(|symbol| crate::search::symbol_named(name, symbol));
    // A stable sort, so each part keeps the read's path and line order.
    symbols.sort_by_key(|symbol| symbol.name != name);
    Ok(symbols)
  }

  /// Every symbol whose subkind is one of `subkinds` and whose container holds
  /// `container`, ordered by path then line (ST0076 WP-04's search asked only
  /// its filters). An empty `subkinds` or an absent `container` narrows nothing.
  ///
  /// **A NARROWING, NEVER THE JUDGE.** The container clause keeps every
  /// container that CONTAINS the asked text, a superset of
  /// [`crate::search::name_matches`], so the matching rule stays in one
  /// place and [`crate::search::SearchQuery::keeps`] decides each row the door
  /// answers.
  pub fn symbols_filtered(
    &self,
    subkinds: &[String],
    container: Option<&str>,
  ) -> Result<Vec<crate::index::symbols::Symbol>, StoreError> {
    let mut clauses = Vec::new();
    let mut binds: Vec<&dyn rusqlite::ToSql> = Vec::new();
    if !subkinds.is_empty() {
      clauses.push(format!(
        "subkind IN ({})",
        vec!["?"; subkinds.len()].join(", ")
      ));
      binds.extend(subkinds.iter().map(|word| word as &dyn rusqlite::ToSql));
    }
    if let Some(container) = container.as_ref() {
      clauses.push("instr(container, ?) > 0".to_string());
      binds.push(container);
    }
    let filter = if clauses.is_empty() {
      "1".to_string()
    } else {
      clauses.join(" AND ")
    };
    self.symbol_rows(
      &format!(
        "SELECT {SYMBOL_COLUMNS} FROM symbols WHERE {filter} \
         ORDER BY path, start_line, name, name_line, name_col"
      ),
      &binds,
    )
  }

  /// The one place a `symbols` row becomes a [`crate::index::symbols::Symbol`].
  ///
  /// **EXTRACTED RATHER THAN COPIED when the second query arrived** -- the
  /// mapping carries a real decision (an unknown language comes back as the
  /// empty name rather than being invented), and a second copy of it would hold
  /// that decision in two places for exactly as long as nobody changed one.
  fn symbol_rows(
    &self,
    sql: &str,
    binds: &[&dyn rusqlite::ToSql],
  ) -> Result<Vec<crate::index::symbols::Symbol>, StoreError> {
    let mut stmt = self.conn.prepare(sql)?;
    let rows = stmt.query_map(binds, |row| {
      let lang: String = row.get(1)?;
      let kind: String = row.get(3)?;
      Ok(crate::index::symbols::Symbol {
        path: row.get(0)?,
        // **THE STORED LANGUAGE IS MATCHED TO THE ROSTER RATHER THAN LEAKED AS
        // A `String`.** `Symbol::lang` is `&'static str` because the roster is
        // the vocabulary; a row naming a language this build has never heard of
        // is a row no surface can render, and it comes back as the empty name
        // rather than being invented.
        lang: crate::index::symbols::LANGUAGES
          .iter()
          .find(|(known, _)| *known == lang)
          .map_or("", |(known, _)| *known),
        name: row.get(2)?,
        kind: match kind.as_str() {
          "ref" => crate::index::symbols::SymbolKind::Ref,
          _ => crate::index::symbols::SymbolKind::Def,
        },
        span: crate::index::symbols::Span {
          start_line: row.get::<_, i64>(4)? as u32,
          end_line: row.get::<_, i64>(5)? as u32,
        },
        // Both or neither: one statement writes the two, and a row an earlier
        // extractor wrote has neither.
        name_at: match (row.get(14)?, row.get(15)?) {
          (Some(line), Some(column)) => Some(crate::index::symbols::Position { line, column }),
          _ => None,
        },
        subkind: row.get(6)?,
        container: row.get(7)?,
        container_kind: row.get(8)?,
        trait_name: row.get(9)?,
        arity: row.get(10)?,
        arity_min: row.get(11)?,
        qualifier: row.get(12)?,
        level: row.get(13)?,
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  // -------------------------------------------------------------------------
  // Level 3 (ST0076 WP-05): references a toolchain resolved
  //
  // DB-only and derived from the working tree, like the index beside it, so
  // `rebuild` leaves these tables alone and `snapshot` excludes them.
  // -------------------------------------------------------------------------

  /// Store one language's run in one transaction: the files it joined are
  /// replaced whole, rows whose path has left the index are purged, and the
  /// language's record takes the run's counts.
  ///
  /// **EXACTLY THE FILES THE RUN JOINED** (vc decision 25 (3)). An incremental
  /// compile reads a handful of files, so a replace that emptied the language
  /// would unresolve the project whenever one file changed. A file the run did
  /// not join keeps the rows an earlier run gave it, and its hash says whether
  /// they are still current.
  ///
  /// **THE PURGE IS HERE AND NEVER IN A RECONCILE.** A resolved row is the one
  /// thing in the index a reconcile cannot recompute, and a path can leave the
  /// index for a moment no toolchain saw; the next run is what knows it has
  /// gone.
  pub fn replace_resolved(
    &mut self,
    lang: &str,
    tool: &str,
    symbols_version: i64,
    joined: &crate::index::resolved::Joined,
  ) -> Result<(), StoreError> {
    let tx = Self::write_tx(&mut self.conn)?;
    let t = &joined.tally;
    tx.execute(
      "INSERT INTO resolution (lang, state, tool, resolved_at, run, matched, unmatched, dropped,
         ambiguous, symbols_version)
         VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), 1, ?4, ?5, ?6, ?7, ?8)
       ON CONFLICT (lang) DO UPDATE SET
         state = excluded.state,
         tool = excluded.tool,
         path = NULL,
         line = NULL,
         detail = NULL,
         resolved_at = excluded.resolved_at,
         run = resolution.run + 1,
         matched = excluded.matched,
         unmatched = excluded.unmatched,
         dropped = excluded.dropped,
         ambiguous = excluded.ambiguous,
         symbols_version = excluded.symbols_version,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
      params![
        lang,
        crate::index::resolved::CURRENT,
        tool,
        t.matched as i64,
        t.unmatched as i64,
        t.dropped as i64,
        t.ambiguous as i64,
        symbols_version,
      ],
    )?;
    tx.execute(
      "DELETE FROM resolution_dropped WHERE lang = ?1",
      params![lang],
    )?;
    for (reason, count) in &t.dropped_by {
      tx.execute(
        "INSERT INTO resolution_dropped (lang, reason, count) VALUES (?1, ?2, ?3)",
        params![lang, reason, *count as i64],
      )?;
    }
    let paths: Vec<String> = joined.files.iter().map(|f| f.path.clone()).collect();
    stage_gone(&tx, &paths)?;
    tx.execute(
      "DELETE FROM resolved WHERE path IN (SELECT path FROM temp.gone)",
      [],
    )?;
    tx.execute(
      "DELETE FROM resolved_file WHERE path IN (SELECT path FROM temp.gone)",
      [],
    )?;
    // **EACH INSERT IS PREPARED ONCE, OUTSIDE ITS LOOP.** A workspace's run
    // stores references by the hundred thousand, and `execute` compiles its
    // statement again on every call.
    {
      let mut insert = tx.prepare(
        "INSERT INTO resolved_file (path, lang, sha256, run)
           VALUES (?1, ?2, ?3, (SELECT run FROM resolution WHERE lang = ?2))",
      )?;
      for file in &joined.files {
        insert.execute(params![file.path, lang, file.sha256])?;
      }
    }
    {
      let mut insert = tx.prepare(
        "INSERT INTO resolved (path, line, name, target, target_path, target_line)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      )?;
      for row in &joined.rows {
        insert.execute(params![
          row.path,
          row.line as i64,
          row.name,
          row.target,
          row.target_path,
          row.target_line.map(i64::from),
        ])?;
      }
    }
    tx.execute(
      "DELETE FROM resolved WHERE path IN (SELECT path FROM resolved_file WHERE lang = ?1
         AND path NOT IN (SELECT path FROM index_file WHERE skipped_reason IS NULL))",
      params![lang],
    )?;
    tx.execute(
      "DELETE FROM resolved_file WHERE lang = ?1
         AND path NOT IN (SELECT path FROM index_file WHERE skipped_reason IS NULL)",
      params![lang],
    )?;
    tx.commit()?;
    Ok(())
  }

  /// Record that a language's run stored nothing, and why.
  ///
  /// **THE RECORD IS THE WHOLE WRITE** (vc decision 25 (3)): the rows, the
  /// hashes, the counts and `resolved_at` stay as the last run that stored left
  /// them.
  pub fn record_unresolved(
    &mut self,
    lang: &str,
    tool: &str,
    why: &crate::index::resolved::Unresolved,
  ) -> Result<(), StoreError> {
    use crate::index::resolved::Unresolved;
    let (path, line, detail) = match why {
      Unresolved::Missing { detail } => (None, None, detail),
      Unresolved::Failed { path, line, detail } => (path.as_deref(), *line, detail),
      Unresolved::NotApplicable { detail } => (None, None, detail),
    };
    let tx = Self::write_tx(&mut self.conn)?;
    tx.execute(
      "INSERT INTO resolution (lang, state, tool, path, line, detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
       ON CONFLICT (lang) DO UPDATE SET
         state = excluded.state,
         tool = excluded.tool,
         path = excluded.path,
         line = excluded.line,
         detail = excluded.detail,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
      params![lang, why.state(), tool, path, line.map(i64::from), detail],
    )?;
    tx.commit()?;
    Ok(())
  }

  /// Every language's level 3, keyed by language, with the paths gone stale
  /// since each file was resolved.
  ///
  /// **A PATH IS STALE WHEN THE INDEX NO LONGER HOLDS THE BYTES ITS ROWS WERE
  /// RESOLVED AGAINST**: its hash moved, the index stopped holding its content,
  /// or it left the index and no run has purged it yet.
  ///
  /// `extractor` is the version this build's extractor writes: a language whose
  /// last stored run joined under another version has every resolved path
  /// stale, because the written rows it joined have been re-extracted.
  pub fn resolution(
    &self,
    extractor: i64,
  ) -> Result<std::collections::BTreeMap<String, crate::index::resolved::Run>, StoreError> {
    let mut runs = std::collections::BTreeMap::new();
    let mut stmt = self.conn.prepare(
      "SELECT lang, state, tool, path, line, detail, resolved_at, run, matched, unmatched,
         dropped, ambiguous, symbols_version
         FROM resolution ORDER BY lang",
    )?;
    let rows = stmt.query_map([], |row| {
      Ok((
        row.get::<_, String>(0)?,
        crate::index::resolved::Run {
          state: row.get(1)?,
          tool: row.get(2)?,
          path: row.get(3)?,
          line: row.get::<_, Option<i64>>(4)?.map(|n| n as u32),
          detail: row.get(5)?,
          resolved_at: row.get(6)?,
          run: row.get::<_, i64>(7)? as u64,
          files: 0,
          joined: 0,
          symbols_version: row.get(12)?,
          tally: crate::index::resolved::Tally {
            matched: row.get::<_, i64>(8)? as u64,
            unmatched: row.get::<_, i64>(9)? as u64,
            dropped: row.get::<_, i64>(10)? as u64,
            ambiguous: row.get::<_, i64>(11)? as u64,
            dropped_by: std::collections::BTreeMap::new(),
          },
          stale: Vec::new(),
        },
      ))
    })?;
    for row in rows {
      let (lang, run) = row?;
      runs.insert(lang, run);
    }
    // Every file the language's rows are in, and the ones the stored run wrote
    // (issue 0440): a file carries the run that last joined it.
    let mut stmt = self.conn.prepare(
      "SELECT f.lang, COUNT(*), SUM(f.run = r.run) FROM resolved_file f
         JOIN resolution r ON r.lang = f.lang
         GROUP BY f.lang",
    )?;
    let covered = stmt.query_map([], |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, i64>(1)? as u64,
        row.get::<_, i64>(2)? as u64,
      ))
    })?;
    for row in covered {
      let (lang, files, joined) = row?;
      if let Some(run) = runs.get_mut(&lang) {
        run.files = files;
        run.joined = joined;
      }
    }
    let mut stmt = self
      .conn
      .prepare("SELECT lang, reason, count FROM resolution_dropped ORDER BY lang, reason")?;
    let dropped = stmt.query_map([], |row| {
      Ok((
        row.get::<_, String>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, i64>(2)? as u64,
      ))
    })?;
    for row in dropped {
      let (lang, reason, count) = row?;
      if let Some(run) = runs.get_mut(&lang) {
        run.tally.dropped_by.insert(reason, count);
      }
    }
    let mut stmt = self.conn.prepare(
      "SELECT f.lang, f.path FROM resolved_file f
         LEFT JOIN index_file i ON i.path = f.path
         LEFT JOIN resolution r ON r.lang = f.lang
         WHERE i.indexed_sha256 IS NULL OR i.indexed_sha256 != f.sha256
           OR r.symbols_version IS NOT ?1
         ORDER BY f.lang, f.path",
    )?;
    let stale = stmt.query_map(params![extractor], |row| {
      Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in stale {
      let (lang, path) = row?;
      if let Some(run) = runs.get_mut(&lang) {
        run.stale.push(path);
      }
    }
    Ok(runs)
  }

  /// One file's resolved rows, in line order.
  pub fn resolved_in(&self, path: &str) -> Result<Vec<crate::index::resolved::Row>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT path, line, name, target, target_path, target_line FROM resolved
         WHERE path = ?1 ORDER BY line, name, target",
    )?;
    let rows = stmt.query_map(params![path], |row| {
      Ok(crate::index::resolved::Row {
        path: row.get(0)?,
        line: row.get::<_, i64>(1)? as u32,
        name: row.get(2)?,
        target: row.get(3)?,
        target_path: row.get(4)?,
        target_line: row.get::<_, Option<i64>>(5)?.map(|n| n as u32),
      })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
  }

  /// Every written reference a resolved row joins to `target`, ordered by path
  /// then line (ST0076 WP-07, AC-07.2).
  ///
  /// **A NARROWING, NEVER THE JUDGE**, as [`Self::symbols_filtered`] is: it
  /// reads rows whatever their file's staleness, and
  /// [`crate::search::SearchQuery::keeps`] decides each one the door answers,
  /// after the facade has given it what level 3 still says about it.
  pub fn references_to(
    &self,
    target: &str,
  ) -> Result<Vec<crate::index::symbols::Symbol>, StoreError> {
    self.symbol_rows(
      &format!(
        "SELECT {SYMBOL_COLUMNS} FROM symbols WHERE kind = 'ref' AND EXISTS (
           SELECT 1 FROM resolved WHERE resolved.target = ?1 AND resolved.path = symbols.path
             AND resolved.line = symbols.start_line AND resolved.name = symbols.name)
         ORDER BY path, start_line, name, name_line, name_col"
      ),
      &[&target],
    )
  }

  /// Whether the index holds `manifest` and read it (ST0076 WP-07): a search
  /// answer asks this of each carried language no run has recorded.
  ///
  /// **A NARROWING IN SQL AND THE JUDGE IN [`crate::index::resolved::Manifest::dir_of`]**,
  /// the one rule a reader's own not-applicable test reads, so the two cannot
  /// disagree. The statement returns only the held paths that contain the name
  /// and the loop stops at the first that is the manifest, so an answer pays for
  /// those rather than for every path the index holds.
  pub fn holds_manifest(
    &self,
    manifest: &crate::index::resolved::Manifest,
  ) -> Result<bool, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT path FROM index_file WHERE skipped_reason IS NULL AND instr(path, ?1) > 0",
    )?;
    let mut rows = stmt.query(params![manifest.name])?;
    while let Some(row) = rows.next()? {
      let path: String = row.get(0)?;
      if manifest.dir_of(&path).is_some() {
        return Ok(true);
      }
    }
    Ok(false)
  }

  /// Whether any resolved row names `target`, stale or not.
  pub fn names_resolved_target(&self, target: &str) -> Result<bool, StoreError> {
    Ok(self.conn.query_row(
      "SELECT EXISTS (SELECT 1 FROM resolved WHERE target = ?1)",
      params![target],
      |row| row.get(0),
    )?)
  }

  /// Every target a resolved row names, once each, in order.
  pub fn resolved_targets(&self) -> Result<Vec<String>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT DISTINCT target FROM resolved ORDER BY target")?;
    let rows = stmt.query_map([], |row| row.get(0))?;
    Ok(rows.collect::<Result<Vec<String>, _>>()?)
  }

  /// What a language's run joins against: the hash the index read each held
  /// file at, and every written reference in that language.
  pub fn resolution_basis(
    &self,
    lang: &str,
  ) -> Result<
    (
      std::collections::BTreeMap<String, String>,
      std::collections::BTreeSet<crate::index::resolved::Key>,
    ),
    StoreError,
  > {
    let mut stmt = self.conn.prepare(
      "SELECT path, indexed_sha256 FROM index_file
         WHERE lang = ?1 AND skipped_reason IS NULL AND indexed_sha256 IS NOT NULL",
    )?;
    let indexed: std::collections::BTreeMap<String, String> = stmt
      .query_map(params![lang], |row| Ok((row.get(0)?, row.get(1)?)))?
      .collect::<Result<_, rusqlite::Error>>()?;
    let mut stmt = self
      .conn
      .prepare("SELECT path, start_line, name FROM symbols WHERE kind = 'ref' AND lang = ?1")?;
    let written = stmt
      .query_map(params![lang], |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)? as u32, row.get(2)?))
      })?
      .collect::<Result<std::collections::BTreeSet<crate::index::resolved::Key>, rusqlite::Error>>(
      )?;
    Ok((indexed, written))
  }

  /// Every definition row in one language, for a reader that locates targets
  /// by them.
  pub fn definitions(&self, lang: &str) -> Result<Vec<crate::index::symbols::Symbol>, StoreError> {
    self.symbol_rows(
      &format!(
        "SELECT {SYMBOL_COLUMNS} FROM symbols WHERE kind = 'def' AND lang = ?1 ORDER BY path, start_line"
      ),
      &[&lang],
    )
  }

  /// Every source row, ordered by path then position.
  pub fn src_sections(&self) -> Result<Vec<crate::index::source::Section>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT path, seq, start_line, end_line, kind, name, name_parts, body
         FROM src_sections ORDER BY path, seq",
    )?;
    let rows = stmt.query_map([], |row| {
      Ok(crate::index::source::Section {
        path: row.get(0)?,
        seq: row.get::<_, i64>(1)? as u32,
        start_line: row.get::<_, i64>(2)? as u32,
        end_line: row.get::<_, i64>(3)? as u32,
        kind: row.get(4)?,
        name: row.get(5)?,
        name_parts: row.get(6)?,
        body: row.get(7)?,
      })
    })?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  /// Every section of one file, in document order.
  pub fn doc_sections_for(&self, file: &str) -> Result<Vec<DocSection>, StoreError> {
    self.doc_sections_query(
      "SELECT owner_type, owner_id, file, seq, heading, level, body FROM doc_sections WHERE file = ?1 ORDER BY seq",
      params![file],
    )
  }

  /// Full-text search across headings and bodies -- what `intent search` runs
  /// (design.md). Results are ordered by FTS relevance, then by address so the
  /// ordering is total rather than merely mostly-determined.
  pub fn search(&self, query: &str) -> Result<Vec<DocSection>, StoreError> {
    Ok(
      self
        .search_hits(query)?
        .into_iter()
        .map(|row| row.section)
        .collect(),
    )
  }

  /// Each thread attachment's thread id and path, the path relative to the
  /// thread's own directory (issue I430ed56). The prose index holds an
  /// attachment's section under its thread, so a search reads this table to
  /// tell an attachment from the thread's own prose, never a file name.
  pub fn attachment_paths(&self) -> Result<Vec<(String, String)>, StoreError> {
    let mut stmt = self
      .conn
      .prepare("SELECT thread_id, path FROM attachments ORDER BY thread_id, seq")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  /// [`Self::search`], with each hit's match in its BODY located by the
  /// engine: the byte offset in `body` of the first match on the line that
  /// holds the most matched tokens, or `None` when the match is in the
  /// heading alone (issue 0195).
  ///
  /// **THE ENGINE LOCATES IT, THROUGH `highlight()` ON THE SAME QUERY.** A
  /// Rust re-match of the operator's expression would be a second matcher
  /// that agrees with FTS5's tokenizer, stemming and operators only until it
  /// does not. `highlight` puts a mark before and after each matched token
  /// and changes nothing else, and [`crate::search::best_match`] reads the
  /// line and the offset from the marks (issue I16012ca). The marks are
  /// private-use characters; a body that already carries one gets no offset
  /// rather than a guessed one.
  pub fn search_hits(&self, query: &str) -> Result<Vec<SearchRow>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT owner_type, owner_id, file, seq, heading, level, body, \
       highlight(doc_sections, 6, ?2, ?3), rank FROM doc_sections WHERE doc_sections MATCH ?1 \
       ORDER BY rank, file, seq",
    )?;
    let marks = [
      crate::search::MATCH_OPEN.to_string(),
      crate::search::MATCH_CLOSE.to_string(),
    ];
    let rows = stmt.query_map(params![query, marks[0], marks[1]], |row| {
      let section = section_from(row)?;
      let marked: String = row.get(7)?;
      let at = crate::search::best_match(&section.body, &marked);
      // **FTS5's OWN RANK, CARRIED RATHER THAN RECOMPUTED.** The rows were
      // already ordered by it. It is negative and lower is better, and it is
      // comparable only within this table. Issue I326937b: a search gives
      // each hit its place in this order as its score, not this number,
      // because the code table's rank is on another scale.
      let rank: f64 = row.get(8)?;
      Ok(SearchRow { section, at, rank })
    })?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  /// One `src_sections` row a query matched, with where it matched and its
  /// rank.
  ///
  /// **THE SOURCE TIER'S ROWS ARE THE SAME LEXICAL ANSWER AS PROSE'S, from a
  /// different table with a different tokeniser.** They join the LEXICAL group
  /// rather than forming one of their own: a tier is a group and a corpus is an
  /// entry, so code arriving in the corpus does not add a tier.
  pub fn search_source(&self, query: &str) -> Result<Vec<SourceRow>, StoreError> {
    let mut stmt = self.conn.prepare(
      "SELECT path, seq, start_line, end_line, kind, name, name_parts, body, \
       highlight(src_sections, 7, ?2, ?3), rank FROM src_sections \
       WHERE src_sections MATCH ?1 ORDER BY rank, path, seq",
    )?;
    let marks = [
      crate::search::MATCH_OPEN.to_string(),
      crate::search::MATCH_CLOSE.to_string(),
    ];
    let rows = stmt.query_map(params![query, marks[0], marks[1]], |row| {
      let section = crate::index::source::Section {
        path: row.get(0)?,
        seq: row.get::<_, i64>(1)? as u32,
        start_line: row.get::<_, i64>(2)? as u32,
        end_line: row.get::<_, i64>(3)? as u32,
        kind: row.get(4)?,
        name: row.get(5)?,
        name_parts: row.get(6)?,
        body: row.get(7)?,
      };
      let marked: String = row.get(8)?;
      let at = crate::search::best_match(&section.body, &marked);
      let rank: f64 = row.get(9)?;
      Ok(SourceRow { section, at, rank })
    })?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  fn doc_sections_query(
    &self,
    sql: &str,
    args: impl rusqlite::Params,
  ) -> Result<Vec<DocSection>, StoreError> {
    let mut stmt = self.conn.prepare(sql)?;
    let rows = stmt.query_map(args, section_from)?;
    let mut out = Vec::new();
    for row in rows {
      out.push(row?);
    }
    Ok(out)
  }

  fn dump_table(&self, table: &str) -> Result<serde_json::Value, StoreError> {
    // Table names come from the fixed list in `snapshot`, never from input.
    let mut stmt = self
      .conn
      .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let rows = stmt.query_map([], |row| {
      let mut obj = serde_json::Map::new();
      for (idx, name) in names.iter().enumerate() {
        // **RECORD TIMESTAMPS ARE EXCLUDED, AND THE ALTERNATIVE IS A FLAKY
        // TEST RATHER THAN A FAILING ONE.** This dump answers "is the modelled
        // content identical", which is what rebuild-identity and the openness
        // round trip assert. A record timestamp is per-machine and re-stamped
        // on rebuild BY DESIGN, so including it makes those properties false
        // by construction -- and at one-second granularity two rebuilds inside
        // the same test usually land in the same second, so it would pass on
        // this machine and fail on a slow one. Excluded here, once, rather
        // than worked around at each assertion.
        if RECORD_TIMESTAMPS.contains(&name.as_str())
          || RECORD_WRITE_METADATA.contains(&name.as_str())
        {
          continue;
        }
        let value = match row.get_ref(idx)? {
          rusqlite::types::ValueRef::Null => serde_json::Value::Null,
          rusqlite::types::ValueRef::Integer(i) => json!(i),
          rusqlite::types::ValueRef::Real(f) => json!(f),
          rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
          rusqlite::types::ValueRef::Blob(b) => json!(b.to_vec()),
        };
        obj.insert(name.clone(), value);
      }
      Ok(serde_json::Value::Object(obj))
    })?;
    let mut list = Vec::new();
    for row in rows {
      list.push(row?);
    }
    Ok(serde_json::Value::Array(list))
  }
}

#[cfg(test)]
mod not_this_checkouts_tests {
  //! Each arm of [`super::not_this_checkouts`] on its own (issue 0739):
  //! the integration test drives a real switch, and these pin the arms it
  //! cannot tell apart.
  use std::collections::BTreeSet;

  fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|p| p.to_string()).collect()
  }

  #[test]
  fn a_carried_path_the_store_lacks_is_named() {
    assert_eq!(
      super::not_this_checkouts(&set(&["a"]), &set(&["a", "b"]), &set(&["a"])),
      vec!["b".to_string()]
    );
  }

  #[test]
  fn a_held_path_gone_from_disk_that_the_index_recorded_is_named() {
    assert_eq!(
      super::not_this_checkouts(&set(&["a", "b"]), &set(&["a"]), &set(&["a", "b"])),
      vec!["b".to_string()]
    );
  }

  #[test]
  fn a_held_path_never_recorded_is_a_create_still_landing_and_passes() {
    assert_eq!(
      super::not_this_checkouts(&set(&["a", "b"]), &set(&["a"]), &set(&["a"])),
      Vec::<String>::new()
    );
  }
}
