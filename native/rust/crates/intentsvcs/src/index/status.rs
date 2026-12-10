//! What `intent index status` answers, computed from rows.
//!
//! **PURE. IT WALKS NOTHING AND OPENS NOTHING** (IN-AG-PFIC-001). The rows
//! arrive from a survey or from the store; this decides what a reader is told
//! about them, so the same summary can be driven on values and cannot differ
//! between the two sources.
//!
//! # Why each list names its first paths and counts them all
//!
//! AC-18.2 says nothing is skipped silently, and a count alone is silence with
//! a number on it: an operator who reads `3 skipped` cannot tell whether the
//! file they look for is one of them. So a report names paths. But a list of
//! every path can be too large to read: a site with thousands of images gave
//! an answer that no agent could take in one call (issue Ia8b69ff).
//!
//! **SO EACH LIST NAMES ITS FIRST [`PATHS_NAMED`] PATHS, IN PATH ORDER, WITH
//! THE COUNT OF ALL OF THEM BESIDE.** `intent index status --all` lists every
//! path, and `--path <glob>` names the paths under a path ([`Listing`]).
//! [`Status`] keeps every path, and [`report`] decides what a reader is given.

use std::collections::BTreeMap;

use serde::Serialize;

use super::Row;
use super::corpus::{Corpus, SkipReason};

/// How many paths a list names before it counts the rest, in a search answer
/// and in a status report (issue Ia8b69ff). A bound on what a reader is given,
/// not a measurement: `intent index status --all` lists every path.
pub const PATHS_NAMED: usize = 20;

/// Which paths a status report names (issue Ia8b69ff): the first
/// [`PATHS_NAMED`] of each list, or every path with `all`, and only the paths
/// that the `path` glob matches where it is given. The two compose.
///
/// **THEY NARROW THE PATH LISTS ALONE.** What the index holds, its sizes, its
/// grammars, its stamps and each run's state and counts are the whole index's,
/// so a narrowed report never says that a language is current when a stale
/// file is outside the glob.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
  pub all: bool,
  pub path: Option<String>,
}

/// One list of paths as a report gives it: the paths it names, in path order,
/// and how many paths the list holds in all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Named {
  pub paths: Vec<String>,
  pub paths_total: usize,
}

impl Listing {
  /// `paths`, which are in path order, as this listing names them.
  pub fn named(&self, paths: &[String]) -> Named {
    let matched: Vec<&String> = paths
      .iter()
      .filter(|path| {
        self
          .path
          .as_deref()
          .is_none_or(|glob| crate::search::glob_matches(glob, path))
      })
      .collect();
    let shown = if self.all { matched.len() } else { PATHS_NAMED };
    Named {
      paths_total: matched.len(),
      paths: matched.into_iter().take(shown).cloned().collect(),
    }
  }

  /// `files` as this listing names them, with the error lines of each path
  /// that it names and of no other path.
  pub fn named_files(&self, files: &UnindexedFiles) -> NamedFiles {
    let named = self.named(&files.paths);
    let error_lines = named
      .paths
      .iter()
      .filter_map(|path| Some((path.clone(), files.error_lines.get(path)?.clone())))
      .collect();
    NamedFiles { named, error_lines }
  }
}

/// One language's files for one reason as a report gives them (issues
/// Ia8b69ff and Ie56432d): the list as [`Named`] gives it, and the lines of
/// the parse errors of each path that the list names. **A LIST THAT NAMES ITS
/// FIRST PATHS KEEPS THE LINES OF THOSE PATHS, AND NO OTHERS**, so each key of
/// `error_lines` is a path in `paths`, as in a search answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedFiles {
  #[serde(flatten)]
  pub named: Named,
  /// Left out when empty, as [`UnindexedFiles::error_lines`] is.
  #[serde(skip_serializing_if = "BTreeMap::is_empty")]
  pub error_lines: BTreeMap<String, Vec<super::LineRange>>,
}

impl Named {
  /// The line that counts the paths this list does not name, or `None` where
  /// it names them all. Each face prints it after the paths.
  pub fn rest(&self) -> Option<String> {
    let more = self.paths_total.saturating_sub(self.paths.len());
    (more > 0).then(|| {
      format!(
        "and {more} more: intent index status --all lists them all, and --path <glob> names those under a path"
      )
    })
  }
}

/// What the index holds, and what it does not hold and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
  /// Files the index holds, by the names that [`bucket`] gives, and `canon`,
  /// counted as each search answer counts it (issue I7f81d52).
  pub held: BTreeMap<String, usize>,
  /// What this build can do for each language the project declares.
  ///
  /// **A LANGUAGE THAT NAMES NO SYMBOLS SAYS WHY.** Three different facts
  /// produce an empty structural answer -- no grammar compiled in, a grammar
  /// with no tags query, a language nothing supports -- and a reader who is
  /// told none of them concludes the index is broken or that their code has no
  /// definitions in it.
  pub grammars: BTreeMap<String, String>,
  /// Files the index does not hold, by reason, each with its paths in path
  /// order. A reason with nothing under it is not carried.
  pub skipped: BTreeMap<String, Vec<String>>,
  /// The measured size in bytes of each index table family and of the whole
  /// store (issue 0373). Read, never estimated; empty until the store fills it.
  pub sizes: BTreeMap<String, u64>,
  /// Level 3, per language a resolution run has recorded (ST0076 WP-05): the
  /// last run's state and counts, and the paths gone stale since. A language no
  /// run has recorded is absent. Empty until the store fills it.
  pub resolution: BTreeMap<String, super::resolved::Run>,
  /// When the index was last brought in line with the tree, as the reconcile
  /// that did it stamped the store (ST0090 WP-01, AC-01.4): a rebuild, a
  /// whole-scope refresh, or a watcher refresh that changed something. Read
  /// from the store's `reconciled_at`, never from a clock at render (D42), and
  /// `None` for an index no reconcile has stamped. `None` until the store
  /// fills it.
  pub reconciled_at: Option<String>,
  /// When the index last read the whole tree, as the reconcile that did it
  /// stamped the store (ST4ef9a52, WP 1e95293d). A refresh of changed paths
  /// does not stamp it, so `None` says the index has never read the whole
  /// tree. `None` until the store fills it.
  pub built_at: Option<String>,
  /// The files the index holds and names no symbols in, or not all of them,
  /// by language and then by reason, each with its paths in path order
  /// (ST4ef9a52, WP 1e95293d). A search names a few of them; this lists them
  /// all. A file with no source language is not here, because no grammar
  /// could name its symbols. Empty until [`unindexed`] fills it.
  pub unindexed: BTreeMap<String, BTreeMap<String, UnindexedFiles>>,
}

/// The files of one language and one reason that the index names no symbols
/// in, or not all of them, as `intent index status` lists them.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct UnindexedFiles {
  /// Each file, in path order.
  pub paths: Vec<String>,
  /// The lines of the parse errors of each file in `paths` whose read placed
  /// them (issue Ie56432d), as a search answer gives them. Left out when
  /// empty.
  #[serde(skip_serializing_if = "BTreeMap::is_empty")]
  pub error_lines: BTreeMap<String, Vec<super::LineRange>>,
}

impl Status {
  /// Does this project's index hold nothing at all?
  ///
  /// **A SEPARATE QUESTION FROM "NOTHING IS SKIPPED", and a reader needs both.**
  /// An index that holds nothing and skipped nothing has not been built; one
  /// that holds nothing and skipped everything is a project of binaries.
  pub fn is_empty(&self) -> bool {
    self.held.values().all(|n| *n == 0)
  }

  /// Has the index read the whole tree at least once?
  pub fn built(&self) -> bool {
    self.built_at.is_some()
  }

  /// What a reader is owed when the index has never read the whole tree, or
  /// `None` when it has (ST4ef9a52, WP 1e95293d). It keys on the build
  /// stamp, not on an empty corpus: an index that a watcher filled one change
  /// at a time is not empty and is not whole.
  pub fn unbuilt_note(&self) -> Option<&'static str> {
    (!self.built())
      .then_some("the index has not read this tree yet. Run intent index rebuild to read it.")
  }
}

/// The files of `rows` that the index holds and names no symbols in, or not
/// all of them, by language and then by reason, each list in path order
/// (ST4ef9a52, WP 1e95293d).
///
/// **THE RULE OF EVERY SEARCH ANSWER** ([`super::symbols::reason_for`]): the
/// build and the declaration are judged now, and a parse fault is read from
/// the record, so this list and an answer never disagree about a file.
pub fn unindexed(
  rows: &[Row],
  declared: &[String],
) -> BTreeMap<String, BTreeMap<String, UnindexedFiles>> {
  let mut unindexed: BTreeMap<String, BTreeMap<String, UnindexedFiles>> = BTreeMap::new();
  for row in rows.iter().filter(|row| row.skipped_reason.is_none()) {
    let Some(lang) = row.lang.as_deref() else {
      continue;
    };
    if let Some(reason) =
      super::symbols::reason_for(lang, row.unindexed_reason.as_deref(), declared)
    {
      let files = unindexed
        .entry(lang.to_string())
        .or_default()
        .entry(reason.to_string())
        .or_default();
      files.paths.push(row.path.clone());
      if let Some(lines) = row.error_lines_for(reason) {
        files.error_lines.insert(row.path.clone(), lines.to_vec());
      }
    }
  }
  for files in unindexed.values_mut().flat_map(BTreeMap::values_mut) {
    files.paths.sort();
  }
  unindexed
}

/// Summarise rows into the answer.
///
/// **A SKIPPED FILE IS NOT COUNTED AS HELD**, which is the one arithmetic
/// mistake available here: the corpus it belongs to is known for a skipped file
/// too, so adding it to that corpus's tally would report an index holding
/// content it has never read.
/// The bucket a `code` row with no language is counted under.
///
/// **NOT A CORPUS AND DELIBERATELY NOT SPELLED LIKE ONE.** Nothing in the store
/// carries this word; it exists so a count a person reads means what the word
/// says.
pub const OTHER: &str = "other";

/// The name that `index status` and each search answer count `row` under, or
/// `None` for a row that the index skipped (issue I7f81d52).
///
/// **ONE RULE FOR BOTH ANSWERS.** `code` is a held file with a detected
/// source language, declared or not, and [`OTHER`] is a held file of the code
/// corpus with no language. The declared languages are not an input, so no
/// count moves when a project declares a language. A skipped file is listed
/// under its reason and is not held. Before this, a search counted every file
/// of the code corpus that the walk found, skipped files included, and named
/// no `other`, so one tree gave two counts.
///
/// **`code` MEANS A FILE WHOSE LANGUAGE THIS BUILD KNOWS, AND EVERYTHING ELSE
/// IN THAT CORPUS IS REPORTED AS `other`** (vc, 2026-09-12, on ic's
/// end-to-end drive). The CORPUS is right and its note says why -- a file the
/// index cannot classify is still a file it must be able to name -- but the
/// WORD misleads a reader: a project with two source files was told `code 5`,
/// the other three being `.prettierignore`, a config file and an
/// `.intentfiles`. The store's column is untouched; this is the count saying
/// what it counted.
pub fn bucket(row: &Row) -> Option<&str> {
  if row.skipped_reason.is_some() {
    return None;
  }
  let other = row.corpus == (Corpus::Code { lang: None }).as_str() && row.lang.is_none();
  Some(if other { OTHER } else { row.corpus.as_str() })
}

pub fn summarise(rows: &[Row]) -> Status {
  let mut held: BTreeMap<String, usize> = BTreeMap::new();
  let mut skipped: BTreeMap<String, Vec<String>> = BTreeMap::new();
  for row in rows {
    if let Some(reason) = &row.skipped_reason {
      skipped
        .entry(reason.clone())
        .or_default()
        .push(row.path.clone());
    }
    if let Some(bucket) = bucket(row) {
      *held.entry(bucket.to_string()).or_default() += 1;
    }
  }
  for paths in skipped.values_mut() {
    paths.sort();
  }
  Status {
    held,
    grammars: BTreeMap::new(),
    skipped,
    sizes: BTreeMap::new(),
    resolution: BTreeMap::new(),
    reconciled_at: None,
    built_at: None,
    unindexed: BTreeMap::new(),
  }
}

/// What this build can do for each language a project declares.
///
/// **PURE, AND A FUNCTION OF THE BUILD RATHER THAN OF THE STORE.** Nothing is
/// recorded about a grammar: whether one is compiled in is a fact about this
/// binary, so a status read back from the store and one returned by a rebuild
/// give the same answer, which is the property that lets the two renderings be
/// compared.
pub fn grammars(declared: &[String]) -> BTreeMap<String, String> {
  declared
    .iter()
    .map(|lang| {
      (
        lang.clone(),
        super::symbols::readiness(lang).as_str().to_string(),
      )
    })
    .collect()
}

/// Every reason, in the order a report lists them, so that a reason with
/// nothing under it can be shown as absent rather than forgotten.
pub const REASONS: &[SkipReason] = &[
  SkipReason::Binary,
  SkipReason::TooLarge,
  SkipReason::Symlink,
  SkipReason::Unreadable,
];

/// A status as a report gives it, with each path list named as a [`Listing`]
/// says (issue Ia8b69ff).
///
/// **ONE SHAPE FOR BOTH JSON FACES.** The terminal's `--json` and the MCP tool
/// serialise this, so the two cannot answer one status two ways. The terminal
/// adds `rebuilt`, which only its rebuild can say.
#[derive(Debug, Serialize)]
pub struct Report<'a> {
  pub held: &'a BTreeMap<String, usize>,
  pub grammars: &'a BTreeMap<String, String>,
  /// Every reason in [`REASONS`], one with nothing under it included, so that
  /// "no symlink was skipped" does not read as "this build does not look".
  pub skipped: BTreeMap<&'static str, Named>,
  pub sizes: &'a BTreeMap<String, u64>,
  pub resolution: BTreeMap<&'a str, crate::search::RunReport<'a>>,
  pub reconciled_at: Option<&'a str>,
  pub built: bool,
  pub built_at: Option<&'a str>,
  /// Each language and reason that has a path the listing reaches.
  pub unindexed: BTreeMap<&'a str, BTreeMap<&'a str, NamedFiles>>,
  pub empty: bool,
}

/// What a report gives for `status`, with each path list named as `listing`
/// says (issue Ia8b69ff).
pub fn report<'a>(status: &'a Status, listing: &Listing) -> Report<'a> {
  Report {
    held: &status.held,
    grammars: &status.grammars,
    skipped: REASONS
      .iter()
      .map(|reason| {
        let paths = status
          .skipped
          .get(reason.as_str())
          .map(Vec::as_slice)
          .unwrap_or_default();
        (reason.as_str(), listing.named(paths))
      })
      .collect(),
    sizes: &status.sizes,
    resolution: crate::search::resolution_report(&status.resolution, listing),
    reconciled_at: status.reconciled_at.as_deref(),
    built: status.built(),
    built_at: status.built_at.as_deref(),
    unindexed: status
      .unindexed
      .iter()
      .map(|(lang, reasons)| {
        let named: BTreeMap<&str, NamedFiles> = reasons
          .iter()
          .map(|(reason, files)| (reason.as_str(), listing.named_files(files)))
          .filter(|(_, files)| files.named.paths_total > 0)
          .collect();
        (lang.as_str(), named)
      })
      .filter(|(_, reasons)| !reasons.is_empty())
      .collect(),
    empty: status.is_empty(),
  }
}

#[cfg(test)]
mod tests {
  use super::super::corpus::Corpus;
  use super::*;

  fn row(path: &str, corpus: Corpus, skipped: Option<SkipReason>) -> Row {
    Row {
      path: path.to_string(),
      corpus: corpus.as_str().to_string(),
      // **THE FIXTURE CARRIES THE LANGUAGE IT WAS HANDED.** It discarded it and
      // wrote `None` on every row, which was invisible while nothing read the
      // field -- and the moment `summarise` split `code` from `other` by it, a
      // row built as `Code { lang: Some("rust") }` counted as a file whose
      // language nothing knows. A fixture that quietly drops an argument tests
      // a shape the caller cannot produce.
      lang: match &corpus {
        Corpus::Code { lang } => lang.map(str::to_string),
        _ => None,
      },
      size: 0,
      mtime: String::new(),
      indexed_sha256: None,
      skipped_reason: skipped.map(|r| r.as_str().to_string()),
      symbols_version: None,
      unindexed_reason: None,
      error_lines: None,
    }
  }

  #[test]
  fn a_skipped_file_is_listed_by_reason_and_not_counted_as_held() {
    let rows = vec![
      row("README.md", Corpus::Prose, None),
      row("docs/guide.md", Corpus::Prose, None),
      row("src/lib.rs", Corpus::Code { lang: Some("rust") }, None),
      row(
        "assets/logo.bin",
        Corpus::Code { lang: None },
        Some(SkipReason::Binary),
      ),
      row(
        "vendor/huge.json",
        Corpus::Code { lang: None },
        Some(SkipReason::TooLarge),
      ),
    ];

    let status = summarise(&rows);

    assert_eq!(status.held.get("prose"), Some(&2));
    assert_eq!(
      status.held.get("code"),
      Some(&1),
      "the binary and the oversized file belong to the code corpus and are NOT \
       held -- counting them would report an index holding content it never read"
    );
    assert_eq!(
      status.skipped.get("binary"),
      Some(&vec!["assets/logo.bin".to_string()]),
      "the PATHS are the answer: `1 skipped` is silence with a number on it"
    );
    assert_eq!(
      status.skipped.get("too-large"),
      Some(&vec!["vendor/huge.json".to_string()])
    );
    assert!(
      !status.skipped.contains_key("symlink"),
      "a reason with nothing under it is absent"
    );
    assert!(!status.is_empty());
  }

  #[test]
  fn an_index_that_holds_nothing_says_so_separately_from_skipping_nothing() {
    assert!(summarise(&[]).is_empty());
    let all_skipped = vec![row(
      "a.bin",
      Corpus::Code { lang: None },
      Some(SkipReason::Binary),
    )];
    let status = summarise(&all_skipped);
    assert!(
      status.is_empty(),
      "an index that holds nothing and skipped everything is a project of \
       binaries, and a reader needs to be able to tell that from one that was \
       never built"
    );
    assert_eq!(status.skipped.get("binary").map(Vec::len), Some(1));
  }

  #[test]
  fn the_listed_paths_are_in_path_order() {
    let rows = vec![
      row(
        "b.bin",
        Corpus::Code { lang: None },
        Some(SkipReason::Binary),
      ),
      row(
        "a.bin",
        Corpus::Code { lang: None },
        Some(SkipReason::Binary),
      ),
    ];
    assert_eq!(
      summarise(&rows).skipped.get("binary"),
      Some(&vec!["a.bin".to_string(), "b.bin".to_string()]),
      "a report whose order varies by filesystem cannot be compared between two \
       runs, which is the first thing anyone does with it"
    );
  }

  /// Issue Ia8b69ff: a report names the first [`PATHS_NAMED`] paths of a list
  /// and counts them all; `all` names every path, and `path` names and counts
  /// only the paths that its glob matches. The status keeps every path.
  #[test]
  fn a_report_names_the_first_paths_of_each_list_and_counts_them_all() {
    let binary = |path: &str| row(path, Corpus::Code { lang: None }, Some(SkipReason::Binary));
    let mut rows: Vec<Row> = (0..=PATHS_NAMED)
      .rev()
      .map(|n| binary(&format!("site/img{n:03}.png")))
      .collect();
    rows.push(binary("docs/logo.png"));
    let status = summarise(&rows);
    let every = status.skipped.get("binary").cloned().unwrap_or_default();
    assert_eq!(every.len(), rows.len(), "the status keeps every path");
    let named = |listing: &Listing| report(&status, listing).skipped.get("binary").cloned();

    let capped = named(&Listing::default());
    assert_eq!(
      capped
        .as_ref()
        .map(|named| (&named.paths[..], named.paths_total)),
      Some((&every[..PATHS_NAMED], every.len())),
      "the first paths in path order, and the count of them all"
    );
    assert!(
      capped
        .and_then(|named| named.rest())
        .is_some_and(|rest| rest.contains("intent index status --all")),
      "the line after the paths names the verb that lists them all"
    );

    let all = named(&Listing {
      all: true,
      path: None,
    });
    assert_eq!(all.as_ref().map(|named| &named.paths), Some(&every));
    assert_eq!(all.and_then(|named| named.rest()), None);

    let docs: Vec<String> = every
      .iter()
      .filter(|path| path.starts_with("docs/"))
      .cloned()
      .collect();
    assert_eq!(
      named(&Listing {
        all: false,
        path: Some("docs/**".to_string()),
      }),
      Some(Named {
        paths_total: docs.len(),
        paths: docs,
      }),
      "the glob narrows the names and the count"
    );
  }

  /// Issue Ia8b69ff: a run's stale files are named as the report's lists are,
  /// and its state is the whole run's, so a report narrowed to a path with no
  /// stale file still says the run is stale.
  #[test]
  fn a_narrowed_report_keeps_each_runs_state() {
    let run = super::super::resolved::Run {
      state: super::super::resolved::CURRENT.to_string(),
      tool: "rust-analyzer".to_string(),
      path: None,
      line: None,
      detail: None,
      resolved_at: Some("2026-12-10T00:00:00Z".to_string()),
      run: 1,
      files: 1,
      joined: 1,
      symbols_version: Some(super::super::symbols::EXTRACTOR_VERSION),
      tally: super::super::resolved::Tally::default(),
      stale: vec!["src/lib.rs".to_string()],
    };
    let mut status = summarise(&[]);
    status.resolution.insert("rust".to_string(), run.clone());
    let json = |listing: &Listing| {
      serde_json::to_value(report(&status, listing)).expect("the report serialises")["resolution"]
        ["rust"]
        .clone()
    };
    let whole = json(&Listing::default());
    assert_eq!(whole["state"], run.language_state());
    assert_eq!(whole["stale"], serde_json::json!(run.stale));
    assert_eq!(whole["stale_total"], serde_json::json!(run.stale.len()));
    let elsewhere = json(&Listing {
      all: false,
      path: Some("docs/**".to_string()),
    });
    assert_eq!(
      (&elsewhere["state"], &elsewhere["stale_total"]),
      (&whole["state"], &serde_json::json!(0)),
      "the run is still stale, and the docs hold none of its stale files: {elsewhere}"
    );
  }

  /// Issues Ia8b69ff and Ie56432d (cc's rule for C1): a report that names the
  /// first paths of an unindexed list keeps the error lines of those paths and
  /// of no other path, so each key of `error_lines` is a path in `paths`.
  #[test]
  fn a_capped_unindexed_list_keeps_the_error_lines_of_the_paths_it_names() {
    let paths: Vec<String> = (0..=PATHS_NAMED)
      .map(|n| format!("bin/tool{n:03}.sh"))
      .collect();
    // The fixture gives the file at index n an error on line n + 1.
    let lines_of = |paths: &[String]| -> BTreeMap<String, Vec<crate::index::LineRange>> {
      paths
        .iter()
        .zip(1u32..)
        .map(|(path, line)| (path.clone(), vec![[line, line]]))
        .collect()
    };
    let files = UnindexedFiles {
      error_lines: lines_of(&paths),
      paths: paths.clone(),
    };
    let mut status = summarise(&[]);
    status.unindexed.insert(
      "shell".to_string(),
      BTreeMap::from([("parse-errors".to_string(), files.clone())]),
    );
    let entry = |listing: &Listing| {
      report(&status, listing)
        .unindexed
        .get("shell")
        .and_then(|reasons| reasons.get("parse-errors"))
        .cloned()
    };

    assert_eq!(
      entry(&Listing::default()),
      Some(NamedFiles {
        named: Named {
          paths: paths[..PATHS_NAMED].to_vec(),
          paths_total: paths.len(),
        },
        error_lines: lines_of(&paths[..PATHS_NAMED]),
      }),
      "the first paths, the count of them all, and the lines of the named paths alone"
    );
    assert_eq!(
      entry(&Listing {
        all: true,
        path: None,
      })
      .map(|named| named.error_lines),
      Some(files.error_lines),
      "a report that names every path keeps the lines of every path"
    );
  }
}
