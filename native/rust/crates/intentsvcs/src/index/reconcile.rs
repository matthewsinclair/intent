//! The impure rim: what the index has to touch the filesystem to know.
//!
//! **AT-18.3** is `a_same_size_same_mtime_rewrite_is_caught_by_one_policy_and_
//! missed_by_the_other`, the missed-edit case driven on a real file and put to
//! both policies; the pure decision it exercises, and the arms that drive it on
//! values, are in `index::freshness`.
//!
//! **IT DECIDES NOTHING IT CAN ASK [`super::corpus`] INSTEAD** (IN-AG-PFIC-001).
//! The rules -- which corpus a path joins, what counts as binary, what the cap
//! is -- are pure and live one module over, driven on values. What is here is
//! the reading: a `stat` that must not follow a link, a bounded read that can
//! fail, and the ordering between them.

use std::io::Read;
use std::path::Path;

use super::Row;
use super::corpus::{BINARY_SAMPLE_BYTES, SkipReason, corpus_of, looks_binary};
use super::freshness::Stamp;
use crate::sync::{Scanned, SyncError, repository_files, repository_files_under};

/// Why the index will hold no content for this in-scope file, or `None` when it
/// will hold it.
///
/// **THE ORDER OF THE FOUR CHECKS IS LOAD-BEARING AND IS NOT A PREFERENCE.**
///
/// - The symlink question comes first because it is the only one that must not
///   follow the link. `metadata` follows; `symlink_metadata` does not, and
///   asking about size or bytes first would silently answer about the TARGET --
///   including a target outside the repository, which is the case the skip
///   exists for.
/// - The cap comes before the read, because the read is what the cap exists to
///   avoid paying for.
/// - Unreadable comes before binary because a file that could not be read has
///   no bytes to judge, and calling it text by default is how an unreadable
///   file becomes a silently empty index entry.
///
/// **AN ERROR HERE IS A REASON AND NEVER A FAILURE** (IN-AG-NO-SILENT-001 read
/// in the right direction). Nothing is swallowed: an I/O error becomes
/// [`SkipReason::Unreadable`], which is reported to the operator by
/// `intent index status` as a row. One unreadable file must not fail a
/// reconcile over thousands, and it must not vanish either.
pub fn skip_for(path: &Path, max_bytes: u64) -> Option<SkipReason> {
  sample_of(path, max_bytes).err()
}

/// The first block of a file that the index can hold, or the reason that it
/// cannot hold the file. The checks, and their order, are [`skip_for`]'s.
///
/// **ONE READ ANSWERS TWO QUESTIONS** (ST4ef9a52, WP f2b25cd5). The block
/// says whether the file is binary, and its first line names the language of
/// a script whose extension the map does not know.
fn sample_of(path: &Path, max_bytes: u64) -> Result<Vec<u8>, SkipReason> {
  let meta = std::fs::symlink_metadata(path).map_err(|_| SkipReason::Unreadable)?;
  if meta.file_type().is_symlink() {
    return Err(SkipReason::Symlink);
  }
  if meta.len() > max_bytes {
    return Err(SkipReason::TooLarge);
  }
  let file = std::fs::File::open(path).map_err(|_| SkipReason::Unreadable)?;
  let mut sample = Vec::with_capacity(BINARY_SAMPLE_BYTES);
  file
    .take(BINARY_SAMPLE_BYTES as u64)
    .read_to_end(&mut sample)
    .map_err(|_| SkipReason::Unreadable)?;
  if looks_binary(&sample) {
    return Err(SkipReason::Binary);
  }
  Ok(sample)
}

/// What a stat says about this file now, or `None` when it cannot be stat'd.
///
/// **THE SPELLING IS `sync`'s AND IS NOT RESTATED HERE.** The recorded stamp
/// this is compared against was written by the change detector, so a second
/// formatting of the same instant would make every file look modified on the
/// first reconcile after either moved -- and the symptom would be a slow index
/// rather than an error.
pub fn stamp_of(path: &Path) -> Option<Stamp> {
  crate::sync::stamp_of(path)
    .ok()
    .map(|(size, mtime)| Stamp { size, mtime })
}

/// Every path in the index's scope, as a row per path: the corpus it joins, and
/// the reason the index will not hold it if there is one.
///
/// **THE STORE'S OWN PROJECTIONS ARE NOT IN THE RESULT AT ALL**, which is the
/// one absence here that is correct: a rendered view and the canon extract are
/// the store's prose seen twice, so they are not files the index declined --
/// they are not files the index is about. Everything else in scope gets a row,
/// skipped ones included.
///
/// **A ROW IS NOT PROOF THE FILE WAS READ.** `indexed_sha256` is left `None`
/// here for every row, skipped or not: a survey walks and stats, and the hash
/// is the content indexer's to write when it reads the bytes. Filling it in
/// from a hash taken now would claim the file had been indexed at that content
/// when nothing had indexed it at all.
///
/// `carried` is every path the store already carries prose for and `canon_dir`
/// is the extract's directory; both are the caller's to supply, so this can be
/// driven without a store.
pub fn survey(
  root: &Path,
  carried: &[std::path::PathBuf],
  canon_dir: &Path,
  max_bytes: u64,
) -> Result<Vec<Row>, SyncError> {
  rows_under(root, None, carried, canon_dir, max_bytes)
}

/// What an event under `under` changes about the index, against the rows the
/// store holds.
///
/// **THE SHAPE IS `sync::changed_under`'s ON PURPOSE, AND THE QUESTION IS NOT.**
/// That one answers which CANON files differ, for a corpus of the named root
/// files plus `intent/`; this answers which INDEX rows differ, for the
/// gitignore-aware repository. A watcher that widened the first instead of
/// calling the second would put every source edit through a canon ingest.
///
/// **THE SCOPE IS STATED ONCE AND THE NAMED PATHS ARE FILTERED THROUGH IT**
/// (vc, 2026-09-12, ruling the shape of the same defect in the watcher). A walk
/// from the event's path that kept whatever was under it would be a SECOND
/// statement of scope, disagreeing with the first at exactly the paths that
/// matter -- a root event enumerating the whole tree for a corpus that is three
/// files by name. As built 2026-09-14 (issue 0355), the enumeration starts at
/// the named paths through [`repository_files_under`], which asks the same
/// scope object, and the rows are still filtered by `names`, so a refresh
/// naming one file no longer surveys the repository.
///
/// `indexed_sha256` is NOT part of the comparison, and the upserts carry the
/// stored value forward. A survey does not read bytes, so it has no opinion
/// about what the index holds; comparing on it would report every row as
/// changed forever, and writing its `None` would erase the record.
pub fn changed_under(
  root: &Path,
  under: Option<&[std::path::PathBuf]>,
  previous: &[Row],
  carried: &[std::path::PathBuf],
  canon_dir: &Path,
  max_bytes: u64,
) -> Result<Change, SyncError> {
  let seen = rows_under(root, under, carried, canon_dir, max_bytes)?;
  let mut upserts = Vec::new();
  for mut row in seen {
    let before = previous.iter().find(|p| p.path == row.path);
    row.indexed_sha256 = before.and_then(|b| b.indexed_sha256.clone());
    row.symbols_version = before.and_then(|b| b.symbols_version);
    row.unindexed_reason = before.and_then(|b| b.unindexed_reason.clone());
    row.error_lines = before.and_then(|b| b.error_lines.clone());
    // **A SOURCE FILE AN OLDER EXTRACTOR WROTE IS CHANGED** (ST0076), so the
    // next reconcile re-reads it instead of leaving its rows in the old shape
    // beside rows in the new one. Only a file some pass has READ is stale: one
    // never read holds no symbols of any shape.
    let stale_symbols = row.corpus == "code"
      && row.indexed_sha256.is_some()
      && row.symbols_version != Some(super::symbols::EXTRACTOR_VERSION);
    if before != Some(&row) || stale_symbols {
      upserts.push(row);
    }
  }
  // **THE REMOVALS ARE SCOPED BY THE SAME PREDICATE THE WALK USES**, so a root
  // event cannot delete a row it would not have visited. They were a separate
  // expression until this function learned to take `None`, and the two would
  // have disagreed about the root the moment either moved.
  // Issue 0360: a path indexed before the store came to carry it is removed as
  // well. The walk no longer visits it, so without this its `file` rows stayed
  // beside the store's own sections and one line answered a search twice.
  let removed = previous
    .iter()
    .filter(|p| names(root, under, &root.join(&p.path)))
    .filter(|p| {
      let path = root.join(&p.path);
      !path.exists() || carried.contains(&path)
    })
    .map(|p| p.path.clone())
    .collect();
  Ok(Change { upserts, removed })
}

/// What a scoped reconcile found: the rows to write, and the paths that have
/// gone.
///
/// **REMOVALS ARE THEIR OWN FIELD RATHER THAN AN ABSENCE**, because the caller
/// is reconciling a SUBTREE: a row missing from `upserts` is a row that did not
/// change, and a row missing from the whole answer would be indistinguishable
/// from one outside the event's path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Change {
  pub upserts: Vec<Row>,
  pub removed: Vec<String>,
}

impl Change {
  /// How many paths this change names: its upserts and its removals.
  pub fn paths(&self) -> usize {
    self.upserts.len() + self.removed.len()
  }

  /// This change cut into pieces of at most `cap` paths each, in its own
  /// order: its upserts, then its removals (issue I00da1a4).
  ///
  /// **A PIECE IS WHAT ONE WRITE OF THE INDEX CARRIES.** A refresh writes each
  /// piece in its own transaction, so the cap bounds how long the refresh holds
  /// the store's writer lock at one time. An empty change has no pieces.
  pub fn into_pieces(self, cap: std::num::NonZeroUsize) -> Vec<Change> {
    let mut pieces: Vec<Change> = Vec::new();
    for row in self.upserts {
      match pieces.last_mut() {
        Some(piece) if piece.paths() < cap.get() => piece.upserts.push(row),
        _ => pieces.push(Change {
          upserts: vec![row],
          removed: Vec::new(),
        }),
      }
    }
    for path in self.removed {
      match pieces.last_mut() {
        Some(piece) if piece.paths() < cap.get() => piece.removed.push(path),
        _ => pieces.push(Change {
          upserts: Vec::new(),
          removed: vec![path],
        }),
      }
    }
    pieces
  }
}

/// Does any path of this batch name this path?
///
/// **`None` IS THE WHOLE SCOPE AND THE ROOT IS DEPTH ONE, WHICH ARE DIFFERENT
/// ANSWERS.** A caller with no path is reconciling everything -- the daemonless
/// query does this before it answers -- while an EVENT naming the bare project
/// root names the root's own files and never descends: a coalesced root event
/// answered by a whole-corpus reconcile against a lagging index publishes
/// everything, which is ingested, which rewrites files, which coalesces to the
/// root again (vc, 2026-09-12, on a loop dc attributed four-of-four with and
/// none without). Every other path means its subtree, because a directory event
/// that did not descend would answer about nothing.
fn names(root: &Path, under: Option<&[std::path::PathBuf]>, path: &Path) -> bool {
  match under {
    None => true,
    Some(under) => under.iter().any(|under| {
      if under == root {
        path.parent() == Some(root)
      } else {
        path.starts_with(under)
      }
    }),
  }
}

fn rows_under(
  root: &Path,
  under: Option<&[std::path::PathBuf]>,
  carried: &[std::path::PathBuf],
  canon_dir: &Path,
  max_bytes: u64,
) -> Result<Vec<Row>, SyncError> {
  let scope = Scanned::for_root(root)?;
  let files = match under {
    None => repository_files(root, &scope)?,
    Some(under) => repository_files_under(root, &scope, under)?,
  };
  let mut out = Vec::new();
  for path in files {
    if !names(root, under, &path) {
      continue;
    }
    let Some(corpus) = corpus_of(&path, carried, canon_dir) else {
      continue;
    };
    // **A PATH THAT CANNOT BE STAT'D IS STILL A ROW.** It is in scope, so the
    // report owes the operator a line about it, and `unreadable` is exactly
    // what happened. Dropping it would make the one file nobody can read the
    // one file nothing says anything about.
    let stamp = stamp_of(&path);
    let sample = sample_of(&path, max_bytes);
    let lang = match &corpus {
      super::corpus::Corpus::Code { .. } => {
        super::corpus::lang_of_file(&path, sample.as_deref().ok())
      }
      _ => None,
    };
    out.push(Row {
      path: crate::project::relative(root, &path),
      corpus: corpus.as_str().to_string(),
      lang: lang.map(str::to_string),
      size: stamp.as_ref().map(|s| s.size).unwrap_or_default(),
      mtime: stamp.map(|s| s.mtime).unwrap_or_default(),
      indexed_sha256: None,
      skipped_reason: sample.err().map(|r| r.as_str().to_string()),
      symbols_version: None,
      unindexed_reason: None,
      error_lines: None,
    });
  }
  Ok(out)
}

/// Record on each row what this pass read it at: the hash, and for a source
/// file the extractor version that wrote its symbols (ST0076).
///
/// **ONE HOME FOR THE MARK**, which the rebuild and the incremental refresh
/// both apply before their rows are written, so `index_file` says what the
/// section and symbol tables beside it were read from.
pub fn mark_read(rows: &mut [Row], content: &Content) {
  for (path, sha) in &content.indexed {
    if let Some(row) = rows.iter_mut().find(|r| &r.path == path) {
      row.indexed_sha256 = Some(sha.clone());
      if row.corpus == "code" {
        row.symbols_version = Some(super::symbols::EXTRACTOR_VERSION);
        // ST4ef9a52 (WP 8d3b94c2): this pass read the file, so its reason is
        // this pass's, and `None` here says that the parse was whole. Its
        // error lines are this pass's too (issue Ie56432d).
        let unindexed = content.unindexed.iter().find(|u| &u.path == path);
        row.unindexed_reason = unindexed.map(|u| u.reason.to_string());
        row.error_lines = unindexed.and_then(|u| u.error_lines.clone());
      }
    }
  }
}

/// What the index holds after reading the files it said it would hold.
///
/// **`indexed` IS A PAIR PER FILE AND NOT A FLAG**, because the column it fills
/// records what was read rather than that something was: a later reconcile
/// compares it with the file's current hash to know whether the rows beside it
/// are the bytes on disk.
#[derive(Debug, Clone, Default)]
pub struct Content {
  /// Disk prose, split by the same splitter canon prose goes through.
  pub prose: Vec<crate::prose::DocSection>,
  /// Code, one row per file at the lexical tier.
  pub source: Vec<super::source::Section>,
  /// Definitions and name-matched references, from each grammar's own tags
  /// query, for the languages this project declares and this build carries.
  pub symbols: Vec<super::symbols::Symbol>,
  /// `(path, sha256)` for every file actually read.
  pub indexed: Vec<(String, String)>,
  /// **WHY A SOURCE FILE NAMED NO SYMBOLS, OR NOT ALL OF THEM, WHERE IT IS NOT
  /// BECAUSE IT HAS NONE.** A grammar that is not compiled in, bytes that will
  /// not parse, a grammar that ships no tags query, a language the project
  /// does not declare, and a tree with an error node are five different
  /// answers, and none of them is a file that holds nothing.
  ///
  /// One for each file read that has a reason. [`mark_read`] writes it to
  /// `index_file.unindexed_reason` (ST4ef9a52, WP 8d3b94c2) and
  /// `index_file.error_lines` (issue Ie56432d), where every answer reads it.
  pub unindexed: Vec<ReadGap>,
}

/// Why a file that was read names no symbols, or not all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadGap {
  pub path: String,
  /// A [`super::symbols::reason`] spelling.
  pub reason: &'static str,
  /// The lines of the parse errors, for [`super::symbols::reason::PARSE_ERRORS`]
  /// (issue Ie56432d): [`super::symbols::Extracted::error_lines`].
  pub error_lines: Option<Vec<super::LineRange>>,
}

/// Read every row the index says it holds, and turn the bytes into rows.
///
/// **IT READS ONLY WHAT THE SURVEY ALREADY DECIDED TO HOLD.** A skipped row is
/// not opened -- that is the whole of what a skip buys -- and a row the survey
/// did not produce is not in scope, so this never makes a scope decision of its
/// own.
///
/// **A FILE WHOSE BYTES ARE NOT UTF-8 IS INDEXED LOSSILY RATHER THAN DROPPED,
/// AND THE ESTATE ALREADY HANDLES WHAT THAT COSTS.** A search index is over
/// text; a Latin-1 `notes.txt` is prose somebody wrote and the corpus rule
/// keeps it, because binary is a NUL and not a failed decode. The lossy body
/// differs from the file on disk, and `SearchHit`'s line is `None` unless the
/// indexed body IS the file byte for byte -- so such a hit is found and carries
/// no line, which is the honest outcome rather than a line pointing at bytes
/// that are not there.
///
/// **A READ THAT FAILS HERE IS PASSED OVER SILENTLY ON PURPOSE.** The row
/// already exists and its `indexed_sha256` stays as it was, so the file is
/// reported by `index status` exactly as it was before; making this a refusal
/// would fail a whole reconcile over one file that changed its permissions
/// between the walk and the read.
pub fn read_content(root: &Path, rows: &[Row], declared: &[String]) -> Content {
  let mut out = Content::default();
  for row in rows {
    if row.skipped_reason.is_some() {
      continue;
    }
    let path = root.join(&row.path);
    let Ok(bytes) = std::fs::read(&path) else {
      continue;
    };
    let text = String::from_utf8_lossy(&bytes);
    match row.corpus.as_str() {
      "prose" => out.prose.extend(crate::prose::split(
        crate::prose::FILE_OWNER,
        &row.path,
        &row.path,
        &text,
      )),
      "code" => out.source.push(super::source::whole_file(&row.path, &text)),
      // `canon` is the store's own prose and is indexed FROM the store, so a
      // file carrying that corpus is not this pass's to read. It cannot arise
      // from a survey today and is passed over rather than assumed away.
      _ => continue,
    }
    // **SYMBOLS ONLY FOR A LANGUAGE THE PROJECT DECLARES.** A repository
    // carries files in languages nobody works in, and parsing them costs the
    // grammar's time for rows no surface of this project asks about. The
    // declaration is the same one `intent lang` writes and the critics read.
    // A file that is not parsed, or not parsed whole, records why.
    if let Some(lang) = row.lang.as_deref() {
      let declared = declared.iter().any(|d| d == lang);
      let mut error_lines = None;
      let reason = match super::symbols::blind_to(lang, declared) {
        Some(reason) => Some(reason),
        None => match super::symbols::extract_symbols(lang, &row.path, &bytes) {
          Ok(extracted) => {
            // Issue 0371: the words inside the names this file defines, so a
            // part of a CamelCase or snake_case name finds the file.
            if let Some(section) = out.source.last_mut()
              && section.path == row.path
            {
              section.name_parts = super::source::name_parts(
                extracted
                  .symbols
                  .iter()
                  .filter(|s| s.kind == super::symbols::SymbolKind::Def)
                  .map(|s| s.name.as_str()),
              );
            }
            out.symbols.extend(extracted.symbols);
            error_lines = extracted.error_lines;
            extracted
              .parse_errors
              .then_some(super::symbols::reason::PARSE_ERRORS)
          }
          Err(why) => Some(why.reason()),
        },
      };
      if let Some(reason) = reason {
        out.unindexed.push(ReadGap {
          path: row.path.clone(),
          reason,
          error_lines,
        });
      }
    }
    out
      .indexed
      .push((row.path.clone(), crate::sync::sha256_of(&bytes)));
  }
  out
}

#[cfg(test)]
mod tests {
  use super::super::corpus::DEFAULT_MAX_FILE_BYTES;
  use super::*;

  fn at(dir: &tempfile::TempDir, name: &str) -> std::path::PathBuf {
    dir.path().join(name)
  }

  #[test]
  fn a_file_the_index_can_hold_is_not_skipped() {
    // **THE CONTROL, FIRST.** Without it every arm below passes under a
    // function that skips everything.
    let dir = tempfile::tempdir().expect("tempdir");
    let path = at(&dir, "notes.md");
    std::fs::write(&path, "# a heading\n\nand a paragraph.\n").expect("write");
    assert_eq!(skip_for(&path, DEFAULT_MAX_FILE_BYTES), None);
  }

  #[test]
  fn a_nul_makes_it_binary_and_the_bytes_around_it_do_not() {
    let dir = tempfile::tempdir().expect("tempdir");
    let binary = at(&dir, "artefact.bin");
    std::fs::write(&binary, b"\xff\xfe\x00Bud1\xff\xfe").expect("write");
    assert_eq!(
      skip_for(&binary, DEFAULT_MAX_FILE_BYTES),
      Some(SkipReason::Binary)
    );

    // Not UTF-8 and not binary: the rule is grep's NUL, not decodability. A
    // Latin-1 file is prose somebody wrote and the index can hold it.
    let latin1 = at(&dir, "notes.txt");
    std::fs::write(&latin1, b"caf\xe9 au lait\n").expect("write");
    assert_eq!(skip_for(&latin1, DEFAULT_MAX_FILE_BYTES), None);
  }

  #[test]
  fn the_cap_is_a_cap_and_the_file_at_it_is_held() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = at(&dir, "big.md");
    std::fs::write(&path, vec![b'x'; 64]).expect("write");
    assert_eq!(
      skip_for(&path, 63),
      Some(SkipReason::TooLarge),
      "one byte over the cap is over the cap"
    );
    assert_eq!(
      skip_for(&path, 64),
      None,
      "and the file exactly AT the cap is held, or the cap would be off by one \
       in the direction that quietly drops content"
    );
  }

  #[test]
  fn a_symlink_is_skipped_and_its_target_is_not() {
    let dir = tempfile::tempdir().expect("tempdir");
    let real = at(&dir, "real.md");
    std::fs::write(&real, "# real\n").expect("write");
    let link = at(&dir, "link.md");
    std::os::unix::fs::symlink(&real, &link).expect("symlink");

    assert_eq!(
      skip_for(&link, DEFAULT_MAX_FILE_BYTES),
      Some(SkipReason::Symlink),
      "the link is skipped -- indexing it would hold the same bytes twice, \
       under a name that is not where they live"
    );
    assert_eq!(
      skip_for(&real, DEFAULT_MAX_FILE_BYTES),
      None,
      "and the target is held once, at its real path"
    );
  }

  #[test]
  fn an_unreadable_file_is_a_reason_rather_than_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = at(&dir, "sealed.md");
    std::fs::write(&path, "# sealed\n").expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).expect("chmod");

    // **THE PRECONDITION IS ASSERTED, because a run as root reads it anyway**
    // and this arm would then be measuring nothing while passing.
    assert!(
      std::fs::read(&path).is_err(),
      "precondition: this file must actually be unreadable to this process"
    );
    assert_eq!(
      skip_for(&path, DEFAULT_MAX_FILE_BYTES),
      Some(SkipReason::Unreadable),
      "an I/O error is reported as a reason, not raised as a failure and not \
       swallowed into `None`"
    );

    // Left readable so the tempdir can clean itself up.
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod back");
  }

  #[test]
  fn an_absent_path_is_unreadable_rather_than_indexable() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(
      skip_for(&at(&dir, "never-written.md"), DEFAULT_MAX_FILE_BYTES),
      Some(SkipReason::Unreadable),
      "a path that vanished between the walk and the read is the same class of \
       answer as one that cannot be opened"
    );
  }

  #[test]
  fn a_same_size_same_mtime_rewrite_is_caught_by_one_policy_and_missed_by_the_other() {
    // **THE MISSED-EDIT PAIR, DRIVEN ON A REAL FILE RATHER THAN ON TWO
    // STRUCTS.** The pure arms in `freshness` assert the decision; this asserts
    // that the case they describe is one a filesystem actually produces --
    // same length, mtime put back, different bytes.
    use super::super::freshness::{Policy, must_read};

    let dir = tempfile::tempdir().expect("tempdir");
    let path = at(&dir, "src.rs");
    std::fs::write(&path, "fn a() {}\n").expect("write");
    let before = stamp_of(&path).expect("stamp");
    let was = crate::sync::file_sha256(&path).expect("hash");
    let times = std::fs::FileTimes::new().set_modified(
      std::fs::metadata(&path)
        .expect("meta")
        .modified()
        .expect("mtime"),
    );

    std::fs::write(&path, "fn b() {}\n").expect("rewrite, same length");
    std::fs::File::options()
      .write(true)
      .open(&path)
      .expect("open")
      .set_times(times)
      .expect("put the mtime back");

    let after = stamp_of(&path).expect("stamp");
    assert_eq!(
      before, after,
      "precondition: the rewrite must leave the stat untouched, or this arm is \
       measuring an ordinary edit"
    );
    assert_ne!(
      was,
      crate::sync::file_sha256(&path).expect("hash"),
      "precondition: the bytes must actually differ"
    );

    assert!(
      must_read(Policy::HashAlways, Some(&before), &after),
      "canon catches it, which is what D24 and AC-03.3 require"
    );
    assert!(
      !must_read(Policy::StatThenHash, Some(&before), &after),
      "and source misses it, which is the accepted cost: one stale hit, against \
       hashing every source file on every reconcile"
    );
  }

  /// A project root that is a real repository, because the survey's scope is
  /// git's answer and a fixture without git has no rules at all.
  fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let ok = std::process::Command::new("git")
      .args(["init", "-q"])
      .current_dir(dir.path())
      .status()
      .expect("run git")
      .success();
    assert!(ok, "git init failed");
    std::fs::write(dir.path().join(".gitignore"), "build/\n").expect("gitignore");
    dir
  }

  fn write(dir: &tempfile::TempDir, rel: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.path().join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&path, bytes).expect("write");
    path
  }

  fn surveyed(rows: &[Row], rel: &str) -> Row {
    rows
      .iter()
      .find(|r| r.path == rel)
      .unwrap_or_else(|| panic!("no row for `{rel}`; rows: {rows:?}"))
      .clone()
  }

  #[test]
  fn every_in_scope_path_gets_a_row_and_a_skipped_one_is_still_a_row() {
    let dir = repo();
    write(&dir, "README.md", b"# readme\n");
    write(&dir, "src/lib.rs", b"fn main() {}\n");
    write(&dir, "assets/logo.bin", b"\x00\x01binary");
    write(&dir, "build/out.o", b"ignored\n");
    let canon = dir.path().join("intent/.canon");

    let rows = survey(
      dir.path(),
      &[],
      &canon,
      super::super::corpus::DEFAULT_MAX_FILE_BYTES,
    )
    .expect("survey");

    assert_eq!(surveyed(&rows, "README.md").corpus, "prose");
    assert_eq!(surveyed(&rows, "README.md").skipped_reason, None);
    assert!(
      surveyed(&rows, "README.md").size > 0,
      "a row carries the file's stat, which is what the stat-then-hash policy \
       compares against"
    );
    assert_eq!(surveyed(&rows, "src/lib.rs").corpus, "code");
    assert_eq!(surveyed(&rows, "src/lib.rs").lang.as_deref(), Some("rust"));
    assert_eq!(
      surveyed(&rows, "assets/logo.bin").skipped_reason.as_deref(),
      Some("binary"),
      "a file the index will not hold is a ROW SAYING WHY, which is the whole \
       of AC-18.2 -- it is not missing from the survey"
    );
    assert!(
      !rows.iter().any(|r| r.path.starts_with("build/")),
      "and an IGNORED file is not in scope at all, so it gets no row: the \
       corpus is the gitignore-aware repository, not everything on disk"
    );
  }

  #[test]
  fn the_stores_own_projections_are_absent_rather_than_skipped() {
    // **THE ONE CORRECT ABSENCE.** A view is not a file the index declined; it
    // is the store's prose seen twice, and a row saying `skipped` would invite
    // an operator to go looking for the reason.
    let dir = repo();
    let view = write(&dir, "intent/st/ST0001/info.md", b"# a view\n");
    write(&dir, "intent/.canon/st/ST0001.json", b"{}\n");
    let beside = write(&dir, "intent/st/ST0001/notes.md", b"# not a view\n");
    let canon = dir.path().join("intent/.canon");

    let rows = survey(
      dir.path(),
      &[view],
      &canon,
      super::super::corpus::DEFAULT_MAX_FILE_BYTES,
    )
    .expect("survey");

    assert!(!rows.iter().any(|r| r.path == "intent/st/ST0001/info.md"));
    assert!(
      !rows
        .iter()
        .any(|r| r.path == "intent/.canon/st/ST0001.json")
    );
    // The control: the rule is the renderer's answer, not the directory.
    assert_eq!(
      surveyed(&rows, "intent/st/ST0001/notes.md").corpus,
      "prose",
      "a file the renderer does not produce, in the same directory, stays in \
       the corpus -- or the exclusion would be a path-shape hack"
    );
    assert!(beside.exists());
  }

  #[test]
  fn a_survey_claims_nothing_about_content_it_has_not_read() {
    // The survey walks and stats; the hash belongs to whatever reads the bytes.
    let dir = repo();
    write(&dir, "README.md", b"# readme\n");
    let canon = dir.path().join("intent/.canon");
    let rows = survey(
      dir.path(),
      &[],
      &canon,
      super::super::corpus::DEFAULT_MAX_FILE_BYTES,
    )
    .expect("survey");
    assert!(
      rows.iter().all(|r| r.indexed_sha256.is_none()),
      "`indexed_sha256` says what this row was last indexed AT, and nothing has \
       indexed anything yet"
    );
  }

  #[test]
  fn the_survey_and_the_predicate_cannot_disagree() {
    // One scope object answers both the enumeration and the question. Without
    // this, a survey that walked its own way would drift from
    // `Scanned::in_repository` in whichever direction nobody was looking.
    let dir = repo();
    write(&dir, "README.md", b"# readme\n");
    write(&dir, "src/lib.rs", b"fn main() {}\n");
    write(&dir, "build/out.o", b"ignored\n");
    write(&dir, "intent/.cache/intent.db", b"SQLite format 3\x00");
    let canon = dir.path().join("intent/.canon");

    let rows = survey(
      dir.path(),
      &[],
      &canon,
      super::super::corpus::DEFAULT_MAX_FILE_BYTES,
    )
    .expect("survey");
    let scope = Scanned::for_root(dir.path()).expect("the scope builds over a root with no config");

    for row in &rows {
      assert!(
        scope.in_repository(&dir.path().join(&row.path)),
        "the survey enumerated `{}` and the predicate excludes it",
        row.path
      );
    }
    assert!(
      rows.len() >= 2,
      "the fixture surveyed {} row(s), too few for either direction to mean \
       anything: {rows:?}",
      rows.len()
    );
    for out in ["build/out.o", "intent/.cache/intent.db"] {
      assert!(
        !rows.iter().any(|r| r.path == out),
        "`{out}` is out of scope and the survey named it anyway"
      );
    }
  }

  fn rows_of(dir: &tempfile::TempDir) -> Vec<Row> {
    survey(
      dir.path(),
      &[],
      &dir.path().join("intent/.canon"),
      super::super::corpus::DEFAULT_MAX_FILE_BYTES,
    )
    .expect("survey")
  }

  fn changes(dir: &tempfile::TempDir, under: &str, previous: &[Row]) -> Change {
    changed_under(
      dir.path(),
      Some(&[dir.path().join(under)]),
      previous,
      &[],
      &dir.path().join("intent/.canon"),
      super::super::corpus::DEFAULT_MAX_FILE_BYTES,
    )
    .expect("changed_under")
  }

  #[test]
  fn an_unchanged_subtree_changes_nothing() {
    // The control that every arm below needs: a reconcile that reported work
    // on a tree nobody touched would wake the daemon forever.
    let dir = repo();
    write(&dir, "src/lib.rs", b"fn main() {}\n");
    write(&dir, "README.md", b"# readme\n");
    let previous = rows_of(&dir);

    assert_eq!(changes(&dir, "src", &previous), Change::default());
  }

  #[test]
  fn an_edit_under_the_event_is_an_upsert_and_one_outside_it_is_not() {
    let dir = repo();
    write(&dir, "src/lib.rs", b"fn main() {}\n");
    write(&dir, "docs/guide.md", b"# guide\n");
    let previous = rows_of(&dir);

    write(&dir, "src/lib.rs", b"fn main() { let longer = 1; }\n");
    write(
      &dir,
      "docs/guide.md",
      b"# a much longer guide than before\n",
    );

    let change = changes(&dir, "src", &previous);
    assert_eq!(
      change
        .upserts
        .iter()
        .map(|r| r.path.as_str())
        .collect::<Vec<_>>(),
      vec!["src/lib.rs"],
      "the reconcile answers about the event's subtree; the edit to `docs/` is \
       real and is not this event's business"
    );
    assert!(change.removed.is_empty());
  }

  #[test]
  fn a_file_that_has_gone_is_removed_and_not_silently_dropped() {
    let dir = repo();
    write(&dir, "src/lib.rs", b"fn main() {}\n");
    write(&dir, "src/old.rs", b"fn gone() {}\n");
    let previous = rows_of(&dir);

    std::fs::remove_file(dir.path().join("src/old.rs")).expect("remove");
    let change = changes(&dir, "src", &previous);

    assert_eq!(change.removed, vec!["src/old.rs".to_string()]);
    assert!(
      change.upserts.is_empty(),
      "and nothing else in the subtree is claimed to have changed"
    );
  }

  #[test]
  fn the_reconcile_carries_forward_what_the_index_holds() {
    // **`indexed_sha256` IS NOT THE SURVEY'S TO KNOW OR TO ERASE.** A survey
    // stats and does not read, so comparing on this column would report every
    // row as changed forever, and writing its `None` would erase the record of
    // what the index actually holds.
    let dir = repo();
    write(&dir, "src/lib.rs", b"fn main() {}\n");
    let mut previous = rows_of(&dir);
    for row in &mut previous {
      row.indexed_sha256 = Some("deadbeef".to_string());
      row.symbols_version = Some(super::super::symbols::EXTRACTOR_VERSION);
    }

    assert_eq!(
      changes(&dir, "src", &previous),
      Change::default(),
      "a row whose only difference is a hash the survey cannot see is NOT a change"
    );

    write(&dir, "src/lib.rs", b"fn main() { let longer = 1; }\n");
    let change = changes(&dir, "src", &previous);
    assert_eq!(
      change.upserts[0].indexed_sha256.as_deref(),
      Some("deadbeef"),
      "and when the file really does change, the upsert still says what the \
       index holds -- stale content, honestly recorded, until something reads \
       the new bytes"
    );
  }

  #[test]
  fn a_root_event_names_the_root_files_and_does_not_descend() {
    // The bound vc ruled: a coalesced event names the bare project root, and a
    // reconcile that answered it by walking the whole corpus published
    // everything, which was ingested, which rewrote files, which coalesced to
    // the root again.
    let dir = repo();
    write(&dir, "README.md", b"# readme\n");
    write(&dir, "src/lib.rs", b"fn a() {}\n");
    let previous = rows_of(&dir);

    write(&dir, "README.md", b"# readme, now longer\n");
    write(&dir, "src/lib.rs", b"fn a() { let longer = 1; }\n");

    let change = changes(&dir, ".", &previous);
    assert_eq!(
      change
        .upserts
        .iter()
        .map(|r| r.path.as_str())
        .collect::<Vec<_>>(),
      vec!["README.md"],
      "a root event reconciles the root's own files; the edit under `src/` is \
       real and belongs to the event that names that directory"
    );
  }

  /// The paths a change names, in its order: its upserts, then its removals.
  fn named(change: &Change) -> Vec<String> {
    change
      .upserts
      .iter()
      .map(|r| r.path.clone())
      .chain(change.removed.iter().cloned())
      .collect()
  }

  /// Issue I00da1a4: **A CHANGE IS CUT INTO PIECES OF AT MOST THE CAP, AND THE
  /// PIECES TOGETHER ARE THE CHANGE, IN ITS ORDER.** A refresh writes each piece
  /// in its own transaction, so a piece over the cap is a lock held past the
  /// bound, and a path lost or reordered between pieces is an index that
  /// disagrees with the tree.
  #[test]
  fn a_change_is_cut_into_pieces_of_at_most_the_cap_in_its_own_order() {
    let dir = repo();
    for name in ["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"] {
      write(&dir, &format!("src/{name}"), b"fn a() {}\n");
    }
    let change = Change {
      upserts: rows_of(&dir),
      removed: vec!["src/gone.rs".to_string(), "src/went.rs".to_string()],
    };
    let whole = named(&change);
    let cap = std::num::NonZeroUsize::new(2).expect("a cap");

    let pieces = change.into_pieces(cap);

    assert!(
      pieces
        .iter()
        .all(|piece| (1..=cap.get()).contains(&piece.paths())),
      "every piece names at least one path and at most the cap: {pieces:?}"
    );
    assert_eq!(
      pieces.iter().flat_map(named).collect::<Vec<_>>(),
      whole,
      "the pieces together are the change, in its order"
    );
    assert_eq!(
      pieces.len(),
      whole.len().div_ceil(cap.get()),
      "only the last piece is short"
    );
  }

  #[test]
  fn an_empty_change_has_no_pieces() {
    assert_eq!(
      Change::default().into_pieces(std::num::NonZeroUsize::MIN),
      Vec::<Change>::new()
    );
  }
}
