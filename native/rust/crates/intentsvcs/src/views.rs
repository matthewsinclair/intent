//! Deterministic view generation: model -> markdown.
//!
//! **The renderer has no clock, and that is structural rather than
//! disciplinary** (vc law, 2026-08-14). Its inputs are a [`RenderContext`] and
//! the model, full stop: no `SystemTime`, no `$HOSTNAME`, no `$USER`, no
//! locale, no absolute paths, no environment. Nothing in this module can reach
//! one, so "the view is deterministic" is a property of the type signature and
//! not of anybody remembering.
//!
//! The reason is AC-03.4 rather than tidiness. A view that stamps its own
//! render time cannot render the same bytes twice (AC-03.2), and it makes the
//! skew check diff every view on every run -- so the check becomes either
//! useless or trained-to-be-ignored, which is the same outcome arriving later.
//! v2 had three instances, and the third is the one that mattered: the
//! generated-banner footer that data-model.md ratifies as "the AGENTS.md
//! pattern" embedded a render date, so the blessed pattern carried the defect
//! into every view nobody had written yet. Git already records when a view was
//! regenerated, and it does it correctly.
//!
//! Views are 100% generated (D02). No region markers survive the port: v2's
//! `steel_threads.md` wrapped a generated table in `<!-- BEGIN: ... -->` inside
//! an authored file, and its authored half rotted (`stp_version: 1.2.0`, a
//! March 2025 verblock) while the generated half stayed current. That is the
//! mixed-file failure as a measurement rather than a principle.

use std::path::PathBuf;

use crate::contract::satisfied_by_tests;
use crate::finding::{Finding, FindingClass};
use crate::id::Named;
use crate::ingest::Canon;
use crate::model::{
  AcState, AcceptanceTest, AtKind, Criterion, Issue, Thread, ThreadStatus, WorkPackage,
};
use crate::project::{ACCEPTANCE_VIEW, INFO_VIEW, Project, WP_DIR};
use crate::write_set::WriteSet;

/// The line an EMPTY item list renders as: a `todo` bucket with nothing in it,
/// and a board section with no live items.
///
/// **ONE SPELLING, BECAUSE THIS FILE IS NOT ITS ONLY READER.** `wbmigrate`
/// reads boards and inboxes written in this shape, and while each side typed
/// its sentinels as bare literals they could drift apart with nothing to
/// notice -- and they had: the reader knew [`EMPTY_INBOX`] and not this one, so
/// WP-14's cutover carried two empty sections on hv's board as a `doing` item
/// and a `todo` item, each reading `_(none)_`. Renderer and reader now name the
/// same value.
///
/// **NOT `EMPTY_SECTION`**: `rootfiles` has a private constant of that name for
/// a different sentinel, and two constants sharing a name and not a meaning is
/// the drift this exists to end.
pub const EMPTY_ITEMS: &str = "_(none)_";

/// The line an inbox with no entries renders as, so an inbox is never an
/// ambiguous zero-byte file. One home for the reason [`EMPTY_ITEMS`] gives.
pub const EMPTY_INBOX: &str = "_(empty)_";

/// Everything a render is allowed to depend on besides the model.
///
/// Deliberately tiny. Every field here is a fact about the tool or the
/// project's data -- never about the moment of rendering.
#[derive(Debug, Clone)]
pub struct RenderContext<'a> {
  /// The Intent version, for the generated banner.
  pub version: &'a str,
  /// The `todo` DONE watermark: completions at or after it appear in the DONE
  /// bucket. **v2 stored this INSIDE the generated view and read it back out**
  /// (`bin/intent_todo:read_done_watermark`), which made the view its own
  /// database -- so deleting a file the model calls disposable silently reset
  /// the flush and resurrected every item ever flushed. v3 takes it from
  /// project CANON -- `intent/.canon/project.json`, via
  /// `ingest::carry_project_state` into the store -- so the view is OUTPUT
  /// ONLY.
  ///
  /// **CORRECTED:** this said *derives it from the event log
  /// (`event::todo_watermark`)*, and that function no longer exists. hv ruled
  /// on 2026-08-26 that the cutoff is canon STATE rather than history: *a flush
  /// happened at T* stays in the log, *the current cutoff is T* does not, and a
  /// cutoff filed as history could not cross a clone. Nothing derives it from
  /// the log now, by design and with no fallback.
  ///
  /// **OWNED rather than borrowed, and that is what keeps one authority.** The
  /// two callers that matter are `Facade::projection`, which WRITES the views,
  /// and `Facade::doctor`, which re-renders them to detect skew. Those two
  /// disagreeing about the watermark would make `doctor` report `todo.md` as
  /// hand-edited on every project that had ever flushed, permanently, with
  /// nothing wrong.
  pub todo_watermark: Option<String>,
  /// Whether the project builds and tests through `bin/devbin` (issue 0672),
  /// read by whoever builds this context from the project's root with
  /// [`crate::rootfiles::has_devbin`]: a root file's `[[#devbin]]` blocks are
  /// kept on it, and on its absence [`crate::rootfiles::build_case`] weighs the
  /// config's declared commands (issue 0678). A fact about the project's tree,
  /// never about the moment of rendering.
  pub devbin: bool,
  /// The canon format this render is for (ST0096 WP-05): in the release's,
  /// a thread's cover renders its own fields only, and its work packages and
  /// criteria are records read through their own verbs. Project state, owned
  /// for the reason [`Self::todo_watermark`] gives: each builder reads it from
  /// the one reader it has (the facade from the store, a door outside it
  /// through [`crate::intentfiles::reported_format`]), so a projection and
  /// doctor's re-render of it agree.
  pub canon_format: crate::canon_format::CanonFormat,
}

/// One rendered view: where it goes and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
  pub path: PathBuf,
  pub content: String,
}

// ---------------------------------------------------------------------------
// Markdown tables -- one aligner, formatter-stable
// ---------------------------------------------------------------------------

/// How a table is being rendered.
///
/// Both modes live in one function for the reason v2 gives at
/// `bin/intent_helpers:render_table` -- `st list`, `st sync` and `wp list`
/// share it "so the two tables cannot drift apart", and
/// `tests/unit/output_width.bats` pins that by asserting `st list --status
/// all` and `st sync` render byte-identically. Two renderers would satisfy
/// that on the day they were written and not afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableMode {
  /// On-screen: pipeless (`a | b`, `---|---`), rendered to `fill` columns
  /// exactly. `0` means content-fit only.
  ///
  /// **`fill` USED TO BE A FLOOR AND IS NOW A TARGET, AND THAT IS A DECLARED
  /// DEVIATION FROM v2.** Both implementations carried the same rule in the
  /// same words -- v2's `render_table` says *content-fit is the floor, so
  /// nothing is ever truncated* and this said *a narrow terminal never
  /// truncates, it just stops padding*. The consequence neither comment states
  /// is that ONE oversized cell sets the width of EVERY row: measured
  /// 2026-08-25, `issues list` rendered 312 columns into an 80-column terminal
  /// because a single title ran to 287 characters. **A width that only ever
  /// grows is not a width.** hv ruled truncation with an ellipsis.
  Terminal { fill: usize },
  /// A persisted file: canonical GFM, always content-fit.
  ///
  /// It ignores any fill target ON PURPOSE. A markdown file whose column
  /// widths depended on the terminal that happened to generate it would
  /// change bytes every time someone regenerated it at a different window
  /// size, and AC-03.4's skew check would report files nobody had touched.
  Markdown,
}

/// Render a table: on-screen for the CLI, or the way `prettier` would write it
/// for a persisted file.
///
/// **Markdown idempotence has to hold THROUGH the formatter, not merely
/// through the renderer** (vc ruling, 2026-08-14, from a defect ic hit for
/// real). This repository -- and every consumer repository -- runs `prettier
/// --write` over staged markdown in its pre-commit hook. A renderer that
/// emitted narrow separator rows would have its output widened at commit time
/// and narrowed again at the next regeneration, so every generated view would
/// oscillate forever and the skew check (AC-03.4) would report files nobody
/// had touched. A check that cries wolf gets ignored, which is the same
/// failure as a non-deterministic renderer arriving by a different road.
///
/// So in markdown mode: columns padded to the widest cell, minimum three,
/// exactly as prettier pads them. `view_determinism.rs` runs the real
/// formatter over the real output rather than trusting this comment.
pub fn table(headers: &[&str], rows: &[Vec<String>], mode: TableMode) -> String {
  let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
  for row in rows {
    for (i, c) in row.iter().enumerate() {
      if let Some(w) = widths.get_mut(i) {
        *w = (*w).max(c.chars().count());
      }
    }
  }

  match mode {
    // prettier never writes a separator narrower than `---`, and prettier is
    // a SECOND WRITER of this file that wins any disagreement. v2 has no such
    // floor, which is the one place the two modes genuinely differ -- and it
    // is only visible on a column narrower than three, so on an empty table.
    TableMode::Markdown => {
      for w in &mut widths {
        *w = (*w).max(3);
      }
    }
    // Expand to fill the terminal, sharing the slack out in proportion to
    // each column's content width so the widest column absorbs most of it,
    // with the remainder landing on the last. Content-fit is the FLOOR, so a
    // narrow terminal never truncates -- it just stops padding.
    TableMode::Terminal { fill } => {
      let separators = widths.len().saturating_sub(1) * 3;
      let content: usize = widths.iter().sum();
      // **THE SHRINK PASS, AND IT IS THE HALF THAT WAS MISSING.** Take the
      // overflow off the WIDEST column each time round, so a table blown out by
      // one runaway cell loses width where the width actually is rather than
      // spreading the loss over columns that were already the right size.
      //
      // Every column floors at its HEADER width: a header is the one part of a
      // table that must stay readable, since a clipped header makes the column
      // unidentifiable and the row below it unreadable rather than merely
      // shortened. If the headers alone cannot fit, the table overflows -- an
      // honest overflow, because there is no narrower correct answer.
      if fill > 0 && content + separators > fill {
        let floors: Vec<usize> = headers.iter().map(|h| h.chars().count().max(1)).collect();
        let mut total = content + separators;
        while total > fill {
          let Some((i, _)) = widths
            .iter()
            .enumerate()
            .filter(|(i, w)| **w > floors[*i])
            .max_by_key(|(_, w)| **w)
          else {
            break;
          };
          widths[i] -= 1;
          total -= 1;
        }
      }
      if fill > content + separators && content > 0 {
        let slack = fill - content - separators;
        let mut distributed = 0;
        let last = widths.len() - 1;
        // Shares are computed from the CONTENT widths, so an earlier column's
        // expansion cannot change a later column's share.
        let shares = widths.clone();
        for (i, w) in widths.iter_mut().enumerate() {
          let add = if i == last {
            slack - distributed
          } else {
            slack * shares[i] / content
          };
          *w += add;
          distributed += add;
        }
      }
    }
  }

  let header_cells: Vec<String> = headers.iter().map(|h| (*h).to_string()).collect();
  let mut out = row_line(&header_cells, &widths, mode);
  let dashes: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
  match mode {
    TableMode::Markdown => {
      out.push('|');
      for d in &dashes {
        out.push_str(&format!(" {d} |"));
      }
    }
    TableMode::Terminal { .. } => out.push_str(&dashes.join("-|-")),
  }
  out.push('\n');
  for row in rows {
    out.push_str(&row_line(row, &widths, mode));
  }
  out
}

fn row_line(cells: &[String], widths: &[usize], mode: TableMode) -> String {
  let padded: Vec<String> = widths
    .iter()
    .enumerate()
    .map(|(i, width)| {
      let cell = cells.get(i).map(String::as_str).unwrap_or("");
      // Clipped by CHARACTERS, never by bytes -- a byte slice through a
      // multi-byte character produces broken output, and `views` already
      // measures every width with `chars().count()` for the same reason.
      // The ellipsis is one character and three bytes, which is exactly the
      // trap a byte-based `truncate` would fall into here.
      let len = cell.chars().count();
      if len > *width {
        let keep = width.saturating_sub(1);
        let clipped: String = cell.chars().take(keep).collect();
        return format!("{clipped}\u{2026}");
      }
      format!("{cell:<width$}")
    })
    .collect();
  let mut line = match mode {
    TableMode::Markdown => format!("| {} |", padded.join(" | ")),
    TableMode::Terminal { .. } => padded.join(" | "),
  };
  line.push('\n');
  line
}

/// Make a value safe to put in a table cell.
///
/// A `|` inside a cell breaks the table it is rendered into. v2 hit this in
/// `render_table` and answered it by substituting `|` -> `/`, pinned by
/// `tests/unit/title_pipe_sanitize_guard.bats`; the same answer here, for the
/// same reason, so a view cannot be corrupted by its own content. Newlines
/// collapse for the same reason -- a cell is one line by construction.
fn cell(text: &str) -> String {
  text.replace('|', "/").replace(['\n', '\r'], " ")
}

/// One line of a header block (D13: line-oriented `key: value`, never YAML).
///
/// An absent value emits `key:` with NO trailing space. That is not cosmetic:
/// prettier strips trailing whitespace, so `completed: ` on a thread with no
/// completion date would be rewritten at commit time and regenerated at the
/// next render, oscillating forever. Found by running the real formatter.
///
/// Quotes are deliberately absent too. Under D13 a surrounding quote pair is a
/// display delimiter rather than syntax, and quotes INSIDE a value are literal
/// and never escaped -- so emitting bare values keeps the file honest and
/// sidesteps the escaping trap that made 2-of-5 boards unparseable under the
/// YAML reading.
fn kv(key: &str, value: &str) -> String {
  if value.is_empty() {
    format!("{key}:\n")
  } else {
    format!("{key}: {value}\n")
  }
}

/// Close a view with the generated footer, which names the tool and the source
/// and never the time. **The source is a phrase naming the model the view is
/// rendered from, never a file name, so the footer prints it as prose**: every
/// caller passes one, and the backticks that suited `thread.json` made the
/// thread canon read as code.
///
/// It normalises the trailing blank lines rather than assuming the caller got
/// them right. Sections end with a varying number of newlines depending on
/// what they contain, and prettier collapses a run of blank lines to one -- so
/// a view whose body happened to end with two would be rewritten at commit
/// time and regenerated back at the next render, oscillating forever. Found by
/// `view_determinism.rs` running the real formatter, not by reading.
fn finish(mut out: String, ctx: &RenderContext<'_>, source: &str) -> String {
  while out.ends_with('\n') {
    out.pop();
  }
  // **THE BANNER OPENS WITH [`BANNER_MARKER`] ITSELF**, so every reader that
  // keys on the marker keys on the bytes this writes (issue 0439).
  out.push_str(BANNER_MARKER);
  out.push_str(&format!(
    "{} from {source}. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._\n",
    banner_version(ctx.version)
  ));
  out
}

/// The version a generated footer names: the MAJOR alone (hv, 2026-09-25).
///
/// The full version rewrote every realised view at every patch release for one
/// character -- the v3.2.1 release commit changed 102 files, almost all of them
/// only in this line -- and left every view nothing re-renders reading as a
/// stale render. The major names the line the file belongs to, and a real
/// rendering change still shows, because skew compares bytes, not versions.
/// One home for the root files' footer token as well as the views'.
pub fn banner_version(version: &str) -> &str {
  version.split('.').next().unwrap_or(version)
}

// ---------------------------------------------------------------------------
// info.md -- a thread's cover
// ---------------------------------------------------------------------------

/// Render one thread's `info.md`.
///
/// 100% generated, which is why `objective`, `context` and `related` are
/// modelled fields rather than authored prose (vc ruling, 2026-08-14): under
/// D02 a file is entirely authored or entirely generated, and v2's info.md was
/// both at once.
pub fn info(thread: &Thread, ctx: &RenderContext<'_>) -> String {
  let mut out = String::new();
  out.push_str("---\n");
  out.push_str(&kv("st_id", &thread.id.shown()));
  out.push_str(&kv("title", &thread.title));
  out.push_str(&kv("status", thread.status.display()));
  // **Only when there is one, unlike `completed` below.** The field exists only
  // after a guarded transition, so emitting it always would put an empty key on
  // every thread in the estate to say nothing. Conditional also means adding it
  // churns no committed view today: nothing currently carries a reason.
  if let Some(reason) = &thread.status_reason {
    out.push_str(&kv("status_reason", reason));
  }
  out.push_str(&kv("created", &thread.created));
  out.push_str(&kv("completed", thread.completed.as_deref().unwrap_or("")));
  out.push_str("---\n\n");

  out.push_str(&format!("# {}: {}\n\n", thread.id.shown(), thread.title));

  // **ABOVE the first generated section, which is the whole reason this is its
  // own field rather than part of `body`.** `body` renders below `## Context`,
  // so a preamble carried there returns beneath two headings it was written
  // above -- bytes preserved, position moved, and a silent MOVE is harder to
  // see than a silent drop. Here the region goes back exactly where its author
  // put it: after the title, before the first heading.
  //
  // Stored stripped, so the renderer re-emits the layout. That is the trade the
  // contract rules explicitly: the blank lines are markdown, not content.
  if !thread.preamble.is_empty() {
    out.push_str(&thread.preamble);
    out.push_str("\n\n");
  }

  out.push_str("## Objective\n\n");
  out.push_str(&section_body(&thread.objective));

  out.push_str("## Context\n\n");
  out.push_str(&section_body(&thread.context));

  // Every other authored section, verbatim and in authored order. Without this
  // slot the field is ingested and dropped on the first projection, which is
  // the same silent loss D28 exists to prevent one level down.
  //
  // **Placed after Context rather than interleaved**, because the model holds
  // two named sections and one opaque block: a thread that authored `## Scope`
  // BETWEEN Objective and Context has it relocated below both. That is a known
  // and accepted relocation -- `wp_info` has made the same trade since D28 --
  // and it is the price of a catch-all that cannot lose a heading nobody
  // foresaw. Reordering is visible and recoverable; dropping is neither.
  if !thread.body.trim().is_empty() {
    out.push_str(thread.body.trim_end());
    out.push_str("\n\n");
  }

  // **An authored section wins and the generated default defers**, the same
  // rule `wp_info` carries and for the same reason: the author's copy states
  // their project's own convention, and the generated one asserts ours.
  //
  // Measured on this estate at the moment the catch-all landed: `Work Packages`
  // doubles on 8 threads (v2 never generated it, so none is template-identical
  // and all 8 carry), `Acceptance` on none (12 of 12 are template-identical and
  // drop), and `Related Steel Threads` on none TODAY only because `related` is
  // empty -- **52 threads carry one, so this deferral is a precondition of
  // parsing `related` rather than a companion to it** (vc's ruling). Landing
  // that field alone would run a renderer path never once exercised on a
  // migrated estate and double 52 threads in the same commit.
  //
  // **IN THE RELEASE'S FORMAT THE COVER RENDERS ITS THREAD'S OWN FIELDS ONLY**
  // (ST0096 WP-05, hv decision 74): each work package, criterion and test is a
  // record of its own, so a view rendered from them cannot stay in git, and
  // both sections point at the verbs that read them, in ic's words. They render
  // whether or not the thread has packages, because the cover no longer knows.
  // 3.4.0's cover is unchanged. One match, so a format added later is a
  // compile error here rather than a cover with neither section.
  match ctx.canon_format {
    crate::canon_format::CanonFormat::V4 => {
      let st = thread.id.shown();
      if !carries_heading(&thread.body, "Work Packages") {
        out.push_str(&work_packages_pointer(&st));
      }
      if !carries_heading(&thread.body, "Acceptance") {
        out.push_str(&acceptance_pointer(&st));
      }
    }
    crate::canon_format::CanonFormat::V3 => {
      if !thread.wps.is_empty() && !carries_heading(&thread.body, "Work Packages") {
        out.push_str("## Work Packages\n\n");
        let rows: Vec<Vec<String>> = thread
          .wps
          .iter()
          .map(|wp| {
            vec![
              wp.seq.heading(),
              cell(&wp.title),
              wp.scope_display(),
              wp.status.display().to_string(),
            ]
          })
          .collect();
        out.push_str(&table(
          &["WP", "Title", "Size", "Status"],
          &rows,
          TableMode::Markdown,
        ));
        out.push('\n');
      }
      if !carries_heading(&thread.body, "Acceptance") {
        out.push_str("## Acceptance\n\n");
        out.push_str(&format!(
          "{THREAD_ACCEPTANCE_RENDERED}, which is a GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in this thread's model, and the verbs write it: {CONTRACT_VERBS}. This cover never restates them.\n\n"
        ));
      }
    }
  }

  if !thread.related.is_empty() && !carries_heading(&thread.body, "Related Steel Threads") {
    out.push_str("## Related Steel Threads\n\n");
    for r in &thread.related {
      match &r.note {
        Some(note) => out.push_str(&format!("- {}: {note}\n", r.id.shown())),
        None => out.push_str(&format!("- {}\n", r.id.shown())),
      }
    }
    out.push('\n');
  }

  finish(out, ctx, "the thread canon")
}

/// Does this carried body already carry `## <heading>` of its own?
///
/// **Exact, line-anchored, and deliberately not a `contains`.** The bodies
/// this is asked about are authored markdown containing fenced code, tables
/// and quoted prose, so a substring test would defer to the word "Acceptance"
/// appearing inside a sentence -- and the failure would be silent, because the
/// generated section simply would not appear.
///
/// One home for it: the same collision exists at thread level the moment
/// `Thread.body` lands, and two private copies of "does the author already
/// have this heading" is the drift the Highlander rule exists to stop.
pub(crate) fn carries_heading(body: &str, heading: &str) -> bool {
  body
    .lines()
    .any(|l| l.strip_prefix("## ").is_some_and(|h| h.trim() == heading))
}

/// A prose block, normalised only in its trailing blank line -- the body
/// itself is carried verbatim, never reflowed.
fn section_body(text: &str) -> String {
  if text.trim().is_empty() {
    return "_(not yet written)_\n\n".to_string();
  }
  format!("{}\n\n", text.trim_end_matches('\n'))
}

// ---------------------------------------------------------------------------
// info.md -- reading the authored sections back (hv, 2026-08-29)
// ---------------------------------------------------------------------------

/// The sections of `info.md` a human may edit and `sync --to-store` reads back.
///
/// **ONE DECLARATION, CONSUMED IN BOTH DIRECTIONS.** [`info`] renders these and
/// [`info_read_back`] reads them; a heading renamed in one place and not the
/// other stops round-tripping, and the compiler cannot see that. Keeping the
/// list here -- in the module that owns the format -- is what makes the two
/// halves one fact rather than two that agree today.
///
/// **IT IS CLOSED, AND THAT IS THE WHOLE DESIGN.** v2's reader parsed an
/// `info.md` into `preamble`/`objective`/`context`/`body` where `body` is an
/// OPEN catch-all -- everything that is not Objective or Context. Pointed at a
/// v3 view that catch-all swallows `## Work Packages`, `## Acceptance` and
/// `## Related Steel Threads` into authored `body`, and the next render freezes
/// a generated table as authored prose. That is the damage class of issues
/// 0124, 0126, 0127, 0129 and 0133 arriving through the door built to stop it.
pub const INFO_ROUND_TRIP_SECTIONS: &[&str] = &["Objective", "Context"];

/// The sections [`info`] GENERATES for itself when the thread's `body` does not
/// carry one of its own.
///
/// **THESE ARE THE REGIONS A STALE VIEW DIFFERS IN, AND THAT IS WHY THEY ARE
/// DECLARED.** A view is only brought level with the model by `--to-disk`, so
/// between a canon change and the next render these regions disagree with the
/// model through nobody's fault. Treating that disagreement as a hand-edit
/// refused `sync --to-store` on two threads in `sync_scope.rs` the moment a
/// title changed, and would have done it to every estate in the fleet.
///
/// **A HEADING HERE IS ONLY GENERATED WHEN THE BODY DOES NOT CLAIM IT** -- see
/// [`carries_heading`]. An author who writes their own `## Work Packages` owns
/// those bytes, and the renderer defers to them, so the reader must too.
const INFO_GENERATED_SECTIONS: &[&str] = &["Work Packages", "Acceptance", "Related Steel Threads"];

/// **THE VERBS THAT WRITE A CONTRACT ROW, SAID ONCE FOR BOTH COVERS** (issue
/// 0334). The thread's and the work package's `## Acceptance` paragraphs sent a
/// reader to mint or reword a row in the thread's canon file and run `intent
/// sync --to-store`, as though these verbs did not exist -- a hand-edit of
/// canon, the route they retired. Every spelling here is a shipped verb.
const CONTRACT_VERBS: &str = "`intent ac new` and `intent at new` mint a row, `intent ac edit` and `intent at edit` reword or re-cite one, and `intent ac satisfy|unsatisfy|descope|rescope|withdraw|reinstate` and `intent at green|red|na` move its state";

/// A thread cover's `## Work Packages` section in the release's format, for
/// the thread shown as `st` (ST0096 WP-05; ic's words on cc's meaning): where
/// the packages are read, since each is a record of its own.
fn work_packages_pointer(st: &str) -> String {
  format!(
    "## Work Packages\n\nEach work package is a record of its own: `intent wp list {st}` lists them, and `intent wp show {st}/<id>` shows one. A realised package's cover is `{WP_DIR}/<id>/{INFO_VIEW}` beside this file. This cover carries the thread's own fields only.\n\n"
  )
}

/// A thread cover's `## Acceptance` section in the release's format, for the
/// thread shown as `st` (ST0096 WP-05; ic's words on cc's meaning).
fn acceptance_pointer(st: &str) -> String {
  format!(
    "## Acceptance\n\nAcceptance criteria and tests are records of their own: `intent ac list {st}` and `intent at list {st}` list them, and `intent ac gate {st}` says whether the contract passes. `{ACCEPTANCE_VIEW}` beside this file is a GENERATED VIEW of them, and a row authored there is discarded by the next sync. The verbs write the contract: {CONTRACT_VERBS}. This cover never restates them.\n\n"
  )
}

/// What [`info_read_back`] recovered: the two authored sections, as edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoReadBack {
  pub objective: String,
  pub context: String,
}

/// One region of a rendered view: the text before the first `## ` heading,
/// then one region per `## ` heading, in order.
///
/// Line-anchored on `## `, matching [`carries_heading`] exactly rather than
/// approximately -- two ways of deciding what a heading is would be two
/// answers the day a body quotes one.
///
/// **EXCEPT A HEADING LINE THE SECTION'S OWN STORED FIELD CARRIES** (issue
/// 0588). `own(section)` names the H2 lines the model's field for that section
/// holds, and inside that section each is read as the field's text, as many
/// times as the field holds it, rather than as the next section. Split at every
/// H2, a Context carrying `## Started, P0` read back as the text before it: an
/// unedited cover looked like a hand edit, and the carry would have cut the
/// field there. A heading the field does NOT hold still starts a region, so a
/// section typed in by hand still refuses as one.
fn regions<'a>(text: &str, own: impl Fn(&str) -> Vec<&'a str>) -> Vec<(Option<String>, String)> {
  let mut out: Vec<(Option<String>, String)> = Vec::new();
  let mut heading: Option<String> = None;
  let mut held: Vec<&str> = Vec::new();
  let mut buf = String::new();
  for line in text.lines() {
    let owned = held.iter().position(|h| *h == line.trim_end());
    match (line.strip_prefix("## "), owned) {
      (Some(_), Some(at)) => {
        held.remove(at);
        buf.push_str(line);
        buf.push('\n');
      }
      (Some(h), None) => {
        out.push((heading.take(), std::mem::take(&mut buf)));
        heading = Some(h.trim().to_string());
        held = own(h.trim());
      }
      (None, _) => {
        buf.push_str(line);
        buf.push('\n');
      }
    }
  }
  out.push((heading, buf));
  out
}

/// Read the authored sections of `info.md` back out of an edited file.
///
/// # Why this compares against a render rather than parsing the file
///
/// **THE SAME HEADING CAN BE AUTHORED OR GENERATED AND THE BYTES DO NOT SAY
/// WHICH.** [`info`] emits `## Work Packages` itself, UNLESS the thread's
/// `body` already carries one, in which case the authored copy is rendered
/// verbatim from `body` and the generated one defers (`carries_heading`). A
/// reader looking only at the file cannot tell those apart, so any rule of the
/// form "these headings are generated" is wrong on some real thread.
///
/// Rendering the model and diffing REGION BY REGION sidesteps the question
/// entirely: this never needs to know whether a region is authored, only
/// whether it CHANGED. That also makes the runtime check and the safeguard test
/// the same predicate rather than two that have to be kept in step.
///
/// # Why an out-of-scope edit refuses rather than being dropped
///
/// hv ruled it on 2026-08-29: refuse, name the sections, leave both the store
/// and the file untouched. Carrying the two sections and discarding the rest
/// would be a silent loss on the one path we just opened an editor onto --
/// `IN-AG-NO-SILENT-001`, and the exact shape of the damage class this
/// allow-list exists to prevent.
pub fn info_read_back(
  thread: &Thread,
  ctx: &RenderContext<'_>,
  disk: &str,
) -> Result<InfoReadBack, Vec<String>> {
  // **RENDER AGAINST THE VERSION THE FILE ITSELF DECLARES, NOT OURS.** `finish`
  // stamps `Generated by Intent v{version}` into every view, so a file written
  // by yesterday's binary differs in a byte no human touched.
  let stamped = declared_version(disk);
  let ctx = RenderContext {
    version: stamped.unwrap_or(ctx.version),
    todo_watermark: ctx.todo_watermark.clone(),
    devbin: ctx.devbin,
    canon_format: ctx.canon_format,
  };
  let rendered = info(thread, &ctx);

  let want = authored_regions(thread, &rendered);
  let got = authored_regions(thread, disk);

  // **A STRUCTURAL DIFFERENCE IS REFUSED BEFORE ANY BODY IS COMPARED**, because
  // a heading added or removed by hand makes the region lists non-corresponding
  // and every later comparison would be against the wrong neighbour -- one edit
  // reported as several, none of them where the author actually typed.
  // **TEXT AFTER THE BANNER IS REFUSED HERE RATHER THAN INSIDE
  // `authored_regions`** (issue 0192; placement cc's, vc agreed). That function
  // truncates AND would then also have to refuse, which is two jobs in one
  // home; its contract is "the regions the author wrote", and a region that is
  // outside the view entirely is not one of them.
  //
  // **TRAILING WHITESPACE IS NOT AUTHORED TEXT**, so the comparison is
  // `trim_end`: a file that lost or gained a final newline round-trips
  // unchanged and must not be refused, while `\n## Hand Added\n\nTEXT\n`
  // appended by a script is real content that this view cannot carry.
  //
  // **DRIVEN BOTH WAYS BEFORE IT WAS WRITTEN, ON AN ESTATE THAT COULD EXHIBIT
  // IT.** A fresh project cannot: `resync_inner` builds `touched` from files
  // that are `Changed` AND present in the PREVIOUS index, so an unindexed
  // estate has an empty baseline and the carry is a designed no-op. The drive
  // therefore syncs once to build the baseline, and only then edits.
  let mut said: Vec<String> = Vec::new();
  if after_banner(disk).trim_end() != after_banner(&rendered).trim_end() {
    said.push("text after the trailing banner (added by hand)".to_string());
  }

  let want_headings: Vec<&Option<String>> = want.iter().map(|(h, _)| h).collect();
  let got_headings: Vec<&Option<String>> = got.iter().map(|(h, _)| h).collect();
  if want_headings != got_headings {
    let name = |h: &Option<String>| match h {
      Some(h) => format!("## {h}"),
      None => "the preamble".to_string(),
    };
    said.extend(
      got_headings
        .iter()
        .filter(|h| !want_headings.contains(h))
        .map(|h| format!("{} (added by hand)", name(h))),
    );
    said.extend(
      want_headings
        .iter()
        .filter(|h| !got_headings.contains(h))
        .map(|h| format!("{} (removed by hand)", name(h))),
    );
    if said.is_empty() {
      said.push("the sections were reordered by hand".to_string());
    }
    return Err(said);
  }
  // **BOTH KINDS REPORT IN ONE RUN.** A file carrying an added section AND
  // appended text is one editing session, and naming half of it sends the
  // author back for a second refusal they could have fixed the first time.
  if !said.is_empty() {
    return Err(said);
  }

  let mut carried = InfoReadBack {
    objective: thread.objective.clone(),
    context: thread.context.clone(),
  };
  let mut refused: Vec<String> = Vec::new();

  for ((heading, want_body), (_, got_body)) in want.iter().zip(got.iter()) {
    let Some(heading) = heading else {
      // The preamble is AUTHORED and is not in the allow-list, so an edit to it
      // is real text that cannot be carried -- exactly what hv ruled must be
      // refused rather than dropped.
      if want_body != got_body {
        refused.push("the preamble (authored, but not carried)".to_string());
      }
      continue;
    };
    match INFO_ROUND_TRIP_SECTIONS.contains(&heading.as_str()) {
      true => {
        match heading.as_str() {
          "Objective" => carried.objective = undo_section_body(got_body),
          // **THE BODY'S TEXT BEFORE ITS FIRST HEADING RENDERS STRAIGHT AFTER
          // CONTEXT'S OWN, SO IT ARRIVES IN THIS REGION, AND IT IS THE BODY'S**
          // (issue 0568). Read whole, the region folded the body into
          // `context` on every carry, and the next render showed it twice. It
          // is taken off the end before the rest is carried; an edit to it is
          // authored text this door cannot take, so it refuses.
          "Context" => match got_body.trim_end().strip_suffix(body_lead(&thread.body)) {
            Some(context) => carried.context = undo_section_body(context),
            None => refused.push(
              "the body's text under ## Context, before its first heading (authored, but not carried)"
                .to_string(),
            ),
          },
          other => refused.push(format!(
            "## {other} (declared round-trippable, but nothing carries it)"
          )),
        }
      }
      // Reached only by a section carried in `body` -- the generated ones were
      // filtered out above -- so a difference here is authored text that this
      // door cannot take.
      false => {
        if want_body != got_body {
          refused.push(format!("## {heading} (authored, but not carried)"));
        }
      }
    }
  }

  match refused.is_empty() {
    true => Ok(carried),
    false => Err(refused),
  }
}

/// The text a thread's `body` carries before its first `## ` heading, as
/// [`info`] renders it: after `## Context`'s own text, inside that region.
///
/// Empty when the body opens with a heading, which every body carried from a
/// v2 cover does; `intent set <ID> body` is what writes one that does not.
fn body_lead(body: &str) -> &str {
  let body = body.trim_end();
  let end = match body.starts_with("## ") {
    true => 0,
    false => body.find("\n## ").unwrap_or(body.len()),
  };
  body[..end].trim_start_matches('\n').trim_end()
}

/// Whether `disk`, a thread's cover, differs from its render only in the
/// sections `intent sync --to-store` carries back, and does differ there.
///
/// **ONE ANSWER FOR THE TWO PLACES THAT MUST AGREE ON IT**: `doctor`'s skew
/// finding names the verb that keeps such an edit (issue 0556), and `sync
/// --apply`'s views step leaves such a cover rather than rewriting it (the
/// hooks' path in 0559's family). A second reading of "carriable" in either
/// would let the finding promise to keep an edit the hook had already
/// discarded. It asks [`info_read_back`], the carry's own reader, so it cannot
/// call carriable what the carry would refuse.
pub fn carriable_cover(thread: &Thread, ctx: &RenderContext<'_>, disk: &str) -> bool {
  info_read_back(thread, ctx, disk)
    .is_ok_and(|carried| carried.objective != thread.objective || carried.context != thread.context)
}

/// The thread whose cover (`info.md`) `path` is, when it is one: the thread
/// [`Project::owner_of`] names, when that thread's cover is this path.
pub fn cover_thread<'a>(
  project: &Project,
  canon: &'a Canon,
  path: &std::path::Path,
) -> Option<&'a Thread> {
  let Some(Named::Thread(id)) = project.owner_of(path) else {
    return None;
  };
  canon
    .threads
    .iter()
    .find(|t| t.id == id && project.info_view(&t.id) == path)
}

/// The regions of a rendered `info.md` whose bytes belong to the AUTHOR.
///
/// **THE GENERATED FRAME IS REMOVED RATHER THAN COMPARED, AND THAT IS THE
/// WHOLE CORRECTION.** Comparing a render against a view cannot distinguish a
/// hand-edit from a view the model has simply moved past -- both are "the bytes
/// differ". Asking the MODEL which regions it generates separates them: the
/// frontmatter, the title, the trailing banner and the three generated sections
/// are all regions a stale view legitimately differs in, and none of them is
/// anybody's writing.
///
/// What is left is exactly the author's: the preamble, and every section the
/// thread's `body` carries.
/// The banner every rendered view ends with, as the delimiter two functions key
/// on: [`authored_regions`] takes everything BEFORE it, [`after_banner`] takes
/// everything from it. **One home, because the pair only works while they agree
/// -- text between two different notions of "the banner" is text neither of them
/// examines, which is exactly the hole issue 0192 records.**
const BANNER_MARKER: &str = "\n\n---\n\n_Generated by Intent v";

/// Everything after the trailing banner's own LINE, or `""` when there is none.
///
/// **THE BANNER LINE ITSELF IS EXCLUDED, AND THAT IS AN INVARIANT RATHER THAN
/// A DETAIL.** `finish` appends the banner unconditionally and the sentence
/// inside it says the file is generated, so a REWORDED banner is regenerated
/// rather than refused -- `invariant_a_reworded_banner_does_not_reach_the_model`
/// holds exactly that, and it caught this function comparing from the marker
/// onward, which made an edit to generated bytes refuse. **Text after the line
/// is the author's; the line is the renderer's.**
///
/// **THE COMPLEMENT OF [`authored_regions`]'s TRUNCATION, AND IT EXISTS BECAUSE
/// THE TRUNCATION HAD NO COMPLEMENT** (issue 0192). `authored_regions` cuts the
/// text at the banner and hands back the regions before it; it is called for
/// BOTH sides of the round-trip comparison, so anything after the banner landed
/// in neither `want` nor `got`, the structural guard compared two lists that
/// agreed, and the next projection rewrote the file without it. `>>` is how a
/// script appends, which makes that the likely way to lose text rather than an
/// exotic one.
fn after_banner(text: &str) -> &str {
  let Some(at) = text.rfind(BANNER_MARKER) else {
    return "";
  };
  let line = at + BANNER_MARKER.len();
  match text[line..].find('\n') {
    Some(end) => &text[line + end + 1..],
    // The banner line is the last line, so there is nothing after it.
    None => "",
  }
}

/// A view this renderer wrote, without its banner: the text before the trailing
/// banner, or `None` when the text does not end with one.
///
/// **NOTHING MAY FOLLOW THE BANNER LINE.** Text there is an author's (see
/// `after_banner`), so a file carrying any is not a view as the renderer left
/// it, and is read whole.
///
/// **IT IS HOW `wb migrate` TELLS THE RENDERER'S LINES FROM A BOARD'S** (issue
/// 0439). A registered node's board and inboxes are views, and read as
/// hand-authored markdown the banner's rule and sentence were units: a coerced
/// item on the board, and a refused line in every empty inbox.
pub fn view_body(text: &str) -> Option<&str> {
  let at = text.rfind(BANNER_MARKER)?;
  after_banner(text).trim().is_empty().then(|| &text[..at])
}

fn authored_regions(thread: &Thread, text: &str) -> Vec<(Option<String>, String)> {
  let trunk = match text.rfind(BANNER_MARKER) {
    Some(at) => &text[..at],
    None => text,
  };
  let own = |section: &str| {
    let field = match section {
      "Objective" => thread.objective.as_str(),
      "Context" => thread.context.as_str(),
      _ => "",
    };
    field
      .lines()
      .filter(|l| l.starts_with("## "))
      .map(str::trim_end)
      .collect()
  };
  regions(trunk, own)
    .into_iter()
    .filter(|(heading, _)| match heading {
      None => true,
      Some(h) => {
        !(INFO_GENERATED_SECTIONS.contains(&h.as_str()) && !carries_heading(&thread.body, h))
      }
    })
    .map(|(heading, body)| match heading {
      // The pre-heading region is frontmatter, then the title, then the
      // preamble. Only the last of those is authored.
      None => (None, preamble_of(&body).to_string()),
      some => (some, body),
    })
    .collect()
}

/// The authored preamble inside the pre-heading region: everything after the
/// generated `# <id>: <title>` line.
///
/// A view with no title line is not one this renderer produced; the whole
/// region is handed back so the mismatch surfaces rather than being trimmed
/// away into an accidental agreement.
fn preamble_of(region: &str) -> &str {
  match region.split_once("\n# ") {
    Some((_, after_marker)) => match after_marker.split_once('\n') {
      Some((_, preamble)) => preamble,
      None => "",
    },
    None => region,
  }
}

/// The Intent version a rendered view says it was generated by.
///
/// Read from the LAST occurrence, because the banner is a suffix and a body
/// that quotes one -- this estate's own docs do -- would otherwise hand back
/// the quoted version instead of the real one.
///
/// `None` when the file carries no banner at all, which is a file that did not
/// come from this renderer; the caller then compares against its own version
/// and the mismatch surfaces as the refusal it should be.
fn declared_version(text: &str) -> Option<&str> {
  let (_, tail) = text.rsplit_once("_Generated by Intent v")?;
  let (version, _) = tail.split_once(" from ")?;
  Some(version)
}

/// Byte offset of the first place two renderings differ.
///
/// **IT IS WHAT TELLS A HAND EDIT FROM A RENDERER CHANGE WITHOUT A SCRATCH
/// CLONE** (issue `0309`). The skew detail carried the two LENGTHS, which are
/// equal whenever an edit substitutes rather than adds, so the commonest shape
/// of hand edit printed two identical numbers and said nothing. An offset in the
/// body is somebody's edit; an offset inside the trailing banner is the
/// renderer, and an operator can see which without rendering the tree
/// themselves.
///
/// Bytes rather than chars: it is an index into the file, and every consumer of
/// it -- `head -c`, an editor's goto-byte -- counts the same way.
fn first_difference(a: &str, b: &str) -> usize {
  a.as_bytes()
    .iter()
    .zip(b.as_bytes())
    .position(|(x, y)| x != y)
    .unwrap_or_else(|| a.len().min(b.len()))
}

/// The lines of a generated view whose TEXT the renderer owns, by the prefix
/// every version of the renderer has written them with.
///
/// **THE ACCEPTANCE COVER PARAGRAPH IS THE RENDERER'S, NOT THE AUTHOR'S**
/// (issue 0446). `render_info` and the work package cover write it only where
/// the author wrote no `## Acceptance` of their own, and its wording has moved
/// between releases -- "canon in this thread's model: change a state with..."
/// became "canon in this thread's model, and the verbs write it..." -- so a view
/// an older Intent rendered differs from today's render in a sentence nobody
/// typed. The prefix is what every version shares, and it is the whole line
/// that is masked: the paragraph is one line and all of it is generated.
///
/// **EACH PREFIX IS THE OPENING ITS PARAGRAPH IS RENDERED FROM** (ST1c2db93
/// close sweep, A 1.13), so the mask and the render cannot part.
const RENDERER_OWNED_LINES: &[&str] = &[THREAD_ACCEPTANCE_RENDERED, WP_ACCEPTANCE_RENDERED];

/// The opening of a thread cover's acceptance paragraph, with the contract's
/// file name from project.rs's `acceptance_view!`.
const THREAD_ACCEPTANCE_RENDERED: &str = concat!(
  "Acceptance Criteria and Acceptance Tests are RENDERED into `",
  crate::project::acceptance_view!(),
  "`"
);

/// The opening of a work package cover's acceptance paragraph, up to the
/// thread's part of the contract's path.
const WP_ACCEPTANCE_RENDERED: &str =
  "Acceptance Criteria for this work package are RENDERED into `";

/// The frontmatter that opens `intent/todo.md`: its generator marker, byte for
/// byte as v2's `intent todo` wrote it (issue `0528`).
///
/// **IT IS A CONTRACT WITH ANOTHER TOOL, NOT DECORATION.** Utilz's `todo` keeps
/// a todo.md of its own and refuses to overwrite one whose leading frontmatter
/// names another generator, and it takes a file with no frontmatter for its own
/// pre-marker format and rewrites it. v2 stamped this view with the marker for
/// exactly that guard; v3 dropped it at the port, so Utilz's `todo add` run
/// beside Intent's view overwrote it. The bytes are v2's, so a guard written
/// against v2 reads v3 unchanged.
pub const TODO_FRONTMATTER: &str = "---\ngenerator: intent todo\n---\n\n";

/// A view's text with the parts its RENDERER owns masked, or `None` when it
/// carries no banner and so did not come from this renderer at all.
///
/// Masked: the trailing banner LINE (see `after_banner`: the line is the
/// renderer's, and its WORDING has moved as well as its version: the source it
/// names lost its backticks between releases) and each
/// `RENDERER_OWNED_LINES` line. Kept byte for byte: every other line before
/// the banner, and everything after the banner's line, which is the author's.
///
/// **THE TODO VIEW'S GENERATOR MARKER IS DROPPED FIRST, AND ONLY AS THE
/// RENDERER'S OWN BYTES** (issue `0528`). A todo view an older v3 wrote has no
/// marker, so without this every one of them would read as skew after an
/// upgrade and block its estate's commits. A marker naming any other generator
/// is not [`TODO_FRONTMATTER`], so it stays in the text and still differs.
///
/// **ONE HOME FOR "WHAT A HAND EDIT COULD HAVE TOUCHED"**, asked by
/// [`differs_only_in_renderer_owned_text`] and by the egest's empty-estate
/// guard, which measures whether the AUTHORED text of a face would shrink.
pub fn authored_text(text: &str) -> Option<String> {
  let text = text.strip_prefix(TODO_FRONTMATTER).unwrap_or(text);
  let at = text.rfind(BANNER_MARKER)?;
  let mut out = String::with_capacity(text.len());
  for line in text[..at].split_inclusive('\n') {
    if RENDERER_OWNED_LINES
      .iter()
      .any(|owned| line.starts_with(owned))
    {
      out.push_str("<renderer-owned>\n");
    } else {
      out.push_str(line);
    }
  }
  out.push_str(BANNER_MARKER);
  out.push_str("<renderer-owned>\n");
  out.push_str(after_banner(text));
  Some(out)
}

/// Does this view differ from its render ONLY in text the renderer owns?
///
/// **THE QUESTION IS ASKED BEFORE SKEW IS DECIDED, AND THE ORDER IS THE WHOLE
/// FIX** (issue `0309`, vc's ruling 2026-09-12). Every view's footer carries the
/// running binary's version, so one patch release makes every view on disk
/// differ from what the binary renders. Asked afterwards, this would be a label
/// on a blocking finding and would change nothing for the operator whose commit
/// the gate has already refused.
///
/// **WIDENED FROM "THE FOOTER'S VERSION" TO "RENDERER-OWNED TEXT"** (issue
/// 0446). The version was the only renderer-owned difference 0309 had seen.
/// Rehearsing the fleet trawl found 65 views across four estates that differed
/// from today's render only in the footer's WORDING or in the Acceptance cover
/// paragraph -- both written by an older Intent, neither touched by a human --
/// and every one was refused as a possible hand edit, with a per-file decision
/// as its remedy. This asks the question 0309 meant: could a person have
/// written the difference? See [`authored_text`] for what is masked.
///
/// Both sides must carry a banner, so a file that did not come from this
/// renderer is never this class; and a one-byte edit anywhere the author owns
/// -- body, heading, or text appended after the banner -- still differs.
pub fn differs_only_in_renderer_owned_text(on_disk: &str, rendered: &str) -> bool {
  on_disk != rendered
    && matches!(
      (authored_text(on_disk), authored_text(rendered)),
      (Some(disk), Some(render)) if disk == render
    )
}

/// A board view as an Intent before issue 0532 rendered the same board: this
/// render with [`ITEM_INDENT`] taken off every line that starts with it.
///
/// **EXACT, AND ONLY BECAUSE THE BOARD RENDER INDENTS NO OTHER LINE.** The
/// header, the title, the headings, each item's `- ` line, the empty sentinel
/// and the footer all start at column 0, so the lines this takes the indent off
/// are an item's continuation lines and nothing else, and the result is the
/// older renderer's bytes. `board_lines_outside_an_item_start_at_column_0` in
/// this file's tests asserts that invariant: a render change that indents
/// anything else fails there, instead of silently widening what
/// [`board_rendered_before_0532`] excuses.
pub fn board_before_0532(rendered: &str) -> String {
  rendered
    .split_inclusive('\n')
    .map(|line| line.strip_prefix(ITEM_INDENT).unwrap_or(line))
    .collect()
}

/// Does this board view differ from its render ONLY in the shape an Intent
/// before issue 0532 wrote multi-line items in, with text the renderer owns
/// free to differ as well?
///
/// **ASKED BEFORE SKEW IS DECIDED, FOR 0528's REASON.** Indenting an item's
/// continuation lines changed the render of every board holding a multi-line
/// item, in every estate, and with `doctor` on the pre-commit gate (0308) a
/// skew there refuses the estate's commits until each such board is
/// re-rendered. Nobody edited those boards: an older Intent wrote them. Any
/// other difference, a one-byte edit anywhere included, still differs.
pub fn board_rendered_before_0532(on_disk: &str, rendered: &str) -> bool {
  let before = board_before_0532(rendered);
  before != rendered && (on_disk == before || differs_only_in_renderer_owned_text(on_disk, &before))
}

/// An inbox view as an Intent before issue 0612 rendered the same messages,
/// read backwards: `on_disk` with the ` (handled)` mark taken off the end of
/// every heading that carries one, before `(edited)` where both are there.
///
/// **EXACT, AND ONLY AT THE END OF A HEADING.** The older renderer put the mark
/// there and nowhere else, after the stamp, `claimed`, `Re:` and `FYI only`,
/// and before `(edited)`; a ` (handled)` anywhere else on the line, or in a
/// body, is left as it is and still differs.
pub fn inbox_without_handled_marks(on_disk: &str) -> String {
  on_disk
    .split_inclusive('\n')
    .map(|line| {
      let (text, end) = match line.strip_suffix('\n') {
        Some(text) => (text, "\n"),
        None => (line, ""),
      };
      if !text.starts_with("## (") {
        return line.to_string();
      }
      if let Some(head) = text.strip_suffix(" (handled) (edited)") {
        return format!("{head} (edited){end}");
      }
      text
        .strip_suffix(" (handled)")
        .map_or_else(|| line.to_string(), |head| format!("{head}{end}"))
    })
    .collect()
}

/// Does this inbox view differ from its render ONLY by the ` (handled)` marks
/// an Intent before issue 0612 wrote on its headings, with text the renderer
/// owns free to differ as well?
///
/// **ASKED BEFORE SKEW IS DECIDED, FOR 0532's REASON.** The inbox view stopped
/// showing handled state when the message moved to its sender's board, so every
/// inbox holding a handled message renders differently in every estate, and
/// with `doctor` on the pre-commit gate a skew there refuses the estate's
/// commits until its views are re-rendered. Nobody edited those inboxes. Any
/// other difference, a one-byte edit anywhere included, still differs.
pub fn inbox_rendered_before_0612(on_disk: &str, rendered: &str) -> bool {
  let without = inbox_without_handled_marks(on_disk);
  without != on_disk
    && (without == rendered || differs_only_in_renderer_owned_text(&without, rendered))
}

/// What an older Intent rendered, where a view differs from today's render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OlderRender {
  /// Only text the renderer owns differs (issues 0309, 0446 and 0528).
  RendererOwnedText,
  /// A node's board view in the shape before issue 0532, with any text the
  /// renderer owns differing besides.
  BoardBefore0532,
  /// An inbox view in the shape before issue 0612, its headings marked
  /// `(handled)`, with any text the renderer owns differing besides.
  InboxBefore0612,
  /// A view in the shape an earlier canon format renders (issue 0746), with
  /// any text the renderer owns differing besides.
  EarlierCanonFormat,
}

/// Which kind of view a path is, as [`rendered_by_an_older_intent`] asks it:
/// each older shape is excused on the one kind of view it occurs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
  /// A node's board view, its `wip.md`.
  Board,
  /// An inbox view, `<recipient>/inbox.<sender>.md`.
  Inbox,
  /// Any other generated view.
  Other,
}

/// The kind of view `path` is.
pub(crate) fn view_kind(project: &Project, path: &std::path::Path) -> ViewKind {
  match whiteboard_owner(project, path) {
    Some(node) if project.wb_board_view(&node) == path => ViewKind::Board,
    Some(_) => ViewKind::Inbox,
    None => ViewKind::Other,
  }
}

/// **DID AN OLDER INTENT RENDER THIS VIEW?** Doctor's skew, a write's
/// foreign-bytes check and organize's removal gate each ask this of a view that
/// differs from today's render (issue 0539).
///
/// Before this, all three asked [`differs_only_in_renderer_owned_text`], and
/// only doctor also asked [`board_rendered_before_0532`]. So after 0532, the
/// first thread write over a board an older Intent wrote warned that an edit to
/// a generated file was gone, on a board nobody had edited: 0385's false alarm
/// again, one door over. With one predicate, a shape an older Intent wrote is
/// excused by every door or by none.
///
/// **THE VIEW'S KIND IS THE CALLER'S TO SAY**, because only the caller knows
/// what the view is. Doctor and the write path ask `view_kind`. Organize's
/// gate removes thread and issue views only, never a whiteboard view, so it
/// passes [`ViewKind::Other`]. The 0532 shape is asked of a node's board and
/// the 0612 shape of an inbox, each of no other view, because the invariant
/// that makes each exact holds there alone (see [`board_before_0532`] and
/// [`inbox_without_handled_marks`]).
///
/// **`earlier` IS THE VIEW'S RENDER IN EACH EARLIER CANON FORMAT** (ST1c2db93
/// P22, from issue 0746). After a move to the release's canon format, a view
/// the old renderer wrote differs from today's render because the renderer
/// changed. The view is excused when it is one of those renders, or differs
/// from one only in text the renderer owns, and nothing wider, so a byte a
/// person wrote is still caught. Until P22 only organize's upgrade run asked
/// this, so doctor called a view stale that the write guard called edited.
/// [`earlier_renders`] is the one builder of the slice.
pub fn rendered_by_an_older_intent(
  kind: ViewKind,
  on_disk: &str,
  rendered: &str,
  earlier: &[String],
) -> Option<OlderRender> {
  if differs_only_in_renderer_owned_text(on_disk, rendered) {
    return Some(OlderRender::RendererOwnedText);
  }
  let shape = match kind {
    ViewKind::Board => {
      board_rendered_before_0532(on_disk, rendered).then_some(OlderRender::BoardBefore0532)
    }
    ViewKind::Inbox => {
      inbox_rendered_before_0612(on_disk, rendered).then_some(OlderRender::InboxBefore0612)
    }
    ViewKind::Other => None,
  };
  shape.or_else(|| {
    earlier
      .iter()
      .any(|prior| prior == on_disk || differs_only_in_renderer_owned_text(on_disk, prior))
      .then_some(OlderRender::EarlierCanonFormat)
  })
}

/// Each view's render in every earlier canon format than `ctx`'s, for the
/// views `wanted` names: the `earlier` that [`rendered_by_an_older_intent`]
/// takes (ST1c2db93 P22).
///
/// **ONE BUILDER FOR EVERY DOOR**: doctor's skew, the write guard and
/// organize's removal gate each ask it, so a view one door excuses is excused
/// by all three. A format equal to `ctx`'s is skipped, because its render is
/// today's.
pub fn earlier_renders(
  project: &Project,
  canon: &Canon,
  ctx: &RenderContext<'_>,
  wanted: impl Fn(&std::path::Path) -> bool,
) -> std::collections::BTreeMap<PathBuf, Vec<String>> {
  let mut earlier: std::collections::BTreeMap<PathBuf, Vec<String>> =
    std::collections::BTreeMap::new();
  for format in crate::canon_format::CanonFormat::EARLIER {
    if format == ctx.canon_format {
      continue;
    }
    let mut then = ctx.clone();
    then.canon_format = format;
    for view in render_all(project, canon, &then) {
      if wanted(&view.path) {
        earlier.entry(view.path).or_default().push(view.content);
      }
    }
  }
  earlier
}

/// [`earlier_renders`] of every view, built the first time a door asks, so a
/// pass where every view matches today's render renders nothing more.
pub struct EarlierRenders<'a> {
  project: &'a Project,
  canon: &'a Canon,
  ctx: &'a RenderContext<'a>,
  built: std::cell::OnceCell<std::collections::BTreeMap<PathBuf, Vec<String>>>,
}

impl<'a> EarlierRenders<'a> {
  pub fn new(project: &'a Project, canon: &'a Canon, ctx: &'a RenderContext<'a>) -> Self {
    EarlierRenders {
      project,
      canon,
      ctx,
      built: std::cell::OnceCell::new(),
    }
  }

  /// The view at `path` in each earlier canon format; empty when none
  /// renders it.
  pub fn of(&self, path: &std::path::Path) -> &[String] {
    self
      .built
      .get_or_init(|| earlier_renders(self.project, self.canon, self.ctx, |_| true))
      .get(path)
      .map_or(&[], Vec::as_slice)
  }
}

/// The node whose board view `path` is, when it is one: its `wip.md`, never
/// an inbox view or its `board.json`.
pub(crate) fn node_board_view(project: &Project, path: &std::path::Path) -> Option<String> {
  whiteboard_owner(project, path).filter(|node| project.wb_board_view(node) == path)
}

/// Whether a generated view differs from its render only as a formatter
/// leaves it: a run of blank lines collapsed to one, or single-asterisk
/// emphasis rewritten with underscores (issue 0378).
///
/// **A HINT, NOT A VERDICT.** Asked once skew is decided, it names the likely
/// second writer in the finding and changes nothing about whether the view is
/// skewed, because a hand edit can take the same shape.
pub fn differs_as_a_formatter_would(on_disk: &str, rendered: &str) -> bool {
  on_disk != rendered && formatter_normal(on_disk) == formatter_normal(rendered)
}

/// A text with the two rewrites [`differs_as_a_formatter_would`] asks about
/// applied, so a view and its render compare equal when those are the only
/// difference.
#[allow(
  clippy::expect_used,
  reason = "INVARIANT: the emphasis pattern is a constant that compiles"
)]
fn formatter_normal(text: &str) -> String {
  static EMPHASIS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
  let emphasis = EMPHASIS.get_or_init(|| {
    regex::Regex::new(r"(^|[^*\w`])\*([^*\s`](?:[^*`]*[^*\s`])?)\*($|[^*\w`])")
      .expect("the emphasis pattern compiles")
  });
  let mut out = String::with_capacity(text.len());
  let mut blank_run = false;
  for line in text.lines() {
    let blank = line.trim().is_empty();
    if blank && blank_run {
      continue;
    }
    blank_run = blank;
    out.push_str(&emphasis.replace_all(line, "${1}_${2}_${3}"));
    out.push('\n');
  }
  out
}

/// The inverse of [`section_body`], as far as it has one.
///
/// **THE PLACEHOLDER MUST NOT ROUND-TRIP.** `section_body` renders an empty
/// field as `_(not yet written)_`, so reading that back verbatim would write
/// the placeholder into the model as though a human had typed it, and the next
/// render would show it as real prose. Trailing layout is dropped for the same
/// reason it is added: the blank lines are markdown, not content.
fn undo_section_body(rendered: &str) -> String {
  match rendered.trim() == "_(not yet written)_" {
    true => String::new(),
    // The model's one form (issue 0402): the read-back `trim()`med until then,
    // which took an author's first-line indentation with the framing.
    false => crate::model::authored_section(rendered),
  }
}

// ---------------------------------------------------------------------------
// acceptance.md -- the contract and its coverage map
// ---------------------------------------------------------------------------

const ACCEPTANCE_PREAMBLE: &str = "\
> **THIS FILE IS A GENERATED VIEW, AND A ROW AUTHORED HERE IS DISCARDED BY THE NEXT SYNC.** The acceptance contract is canon in the thread model; this file renders it. Acceptance Criteria (AC) are the ratified completeness boundary; Acceptance Tests (AT) are the small red-to-green tests that prove them.
>
> Done = every AC is covered by a GREEN AT, or (for a non-test AC) its named evidence is satisfied, AND the AC set is the ratified full boundary. Done is read from this map, never from a hand-ticked box.
>
> Test-backed satisfaction is COMPUTED from covering green ATs and never stored -- storing it would be double truth. An AC has four states, not two: beyond satisfied and unsatisfied, a requirement can be **descoped** to a named thread or **withdrawn** with its reason on the record. Both are non-blocking and both are reported separately, so a thread that descoped half its contract looks like one.
";

/// Render one thread's `acceptance.md`.
pub fn acceptance(thread: &Thread, ctx: &RenderContext<'_>) -> String {
  let mut out = String::new();
  out.push_str("---\n");
  out.push_str(&kv("st_id", &thread.id.shown()));
  out.push_str(&kv("title", &thread.title));
  out.push_str("---\n\n");
  out.push_str(&format!(
    "# {}: {} -- Acceptance\n\n",
    thread.id.shown(),
    thread.title
  ));
  out.push_str(ACCEPTANCE_PREAMBLE);
  out.push('\n');

  out.push_str("## Acceptance Criteria\n\n");
  let criteria = thread.criteria_in_order();
  for group in groups(thread) {
    out.push_str(&format!("### {}\n\n", group_heading(thread, &group)));
    let mut any = false;
    for c in criteria
      .iter()
      .filter(|c| crate::id::section_of(&c.id) == group)
    {
      out.push_str(&criterion_line(thread, c));
      any = true;
    }
    if !any {
      out.push_str("_(no criteria in this group)_\n");
    }
    out.push('\n');
  }

  out.push_str("## Acceptance Tests\n\n");
  let tests = thread.tests_in_order();
  for group in groups(thread) {
    out.push_str(&format!("### {}\n\n", group_heading(thread, &group)));
    let mut any = false;
    for t in tests
      .iter()
      .filter(|t| crate::id::section_of(&t.id) == group)
    {
      out.push_str(&test_line(t));
      any = true;
    }
    if !any {
      out.push_str("_(no tests in this group)_\n");
    }
    out.push('\n');
  }

  finish(out, ctx, "the thread canon")
}

/// Every AC/AT section present, in [`crate::id::section_order`]: `00`
/// (ST-level) first, then each package's in the package list's order, so a
/// git-style package's section sits by when the package was made, not by its
/// hex (issue Ib383ad5). A section whose group names no package of the thread
/// goes last. The rows under each section are in
/// [`crate::id::thread_label_order`], the one order of every face that lists a
/// thread's criteria or tests (ST1c2db93 744e).
fn groups(thread: &Thread) -> Vec<String> {
  let packages = thread.package_ids();
  let mut seen: Vec<String> = thread
    .criteria
    .iter()
    .map(|c| crate::id::section_of(&c.id))
    .chain(thread.tests.iter().map(|t| crate::id::section_of(&t.id)))
    .collect();
  seen.sort_by(|a, b| crate::id::section_order(&packages, a, b));
  seen.dedup();
  seen
}

/// A section's heading. `group` is [`crate::id::section_of`]'s answer, so a
/// package's group is its stored id and is read back with the stored-form
/// reader.
fn group_heading(thread: &Thread, group: &str) -> String {
  if group == crate::id::THREAD_GROUP {
    return "ST-level".to_string();
  }
  match crate::id::WpId::parse(group)
    .ok()
    .and_then(|seq| thread.wps.iter().find(|w| w.seq == seq))
  {
    Some(wp) => format!(
      "{} -- {} (status: {})",
      wp.seq.heading(),
      wp.title,
      wp.status.display()
    ),
    None => format!("Group {group}"),
  }
}

fn criterion_line(thread: &Thread, c: &Criterion) -> String {
  let mut line = format!("- {} ", c.id);
  if c.kind == crate::model::AcKind::NonTest {
    line.push_str("(non-test) ");
  }
  line.push_str(&c.text);
  if let Some(evidence) = c.state.evidence() {
    line.push_str(&format!(" -- evidence: {evidence}"));
  }
  match &c.state {
    AcState::Computed {} | AcState::Unsatisfied { .. } | AcState::Satisfied { .. } => {
      if c.kind == crate::model::AcKind::NonTest {
        line.push_str(&format!(
          " -- satisfied: {}",
          if matches!(c.state, AcState::Satisfied { .. }) {
            "yes"
          } else {
            "no"
          }
        ));
      } else {
        line.push_str(&format!(
          " -- satisfied: {} (computed)",
          if satisfied_by_tests(thread, &c.id) {
            "yes"
          } else {
            "no"
          }
        ));
      }
    }
    AcState::Descoped { to, by, reason } => {
      line.push_str(&format!(" -- DESCOPED to {}", to.shown()));
      if let Some(by) = by {
        line.push_str(&format!(" by {by}"));
      }
      if let Some(reason) = reason {
        line.push_str(&format!(": {reason}"));
      }
    }
    AcState::Withdrawn { reason, by } => {
      line.push_str(&format!(" -- WITHDRAWN: {reason}"));
      if let Some(by) = by {
        line.push_str(&format!(" (by {by})"));
      }
    }
    AcState::Fiat(record) => line.push_str(&crate::model::fiat_marker(record)),
  }
  line.push('\n');
  line
}

fn test_line(t: &AcceptanceTest) -> String {
  let mut line = format!("- {} ", t.id);
  match t.kind {
    AtKind::NonTest => {
      line.push_str("(non-test) ");
      line.push_str(t.prose.as_deref().unwrap_or(""));
    }
    AtKind::Test => match (&t.file, &t.legacy) {
      (Some(file), _) => line.push_str(&format!("`{file}`")),
      (None, Some(legacy)) => line.push_str(&format!("(legacy) {}", legacy.raw)),
      // **AN AT THAT NAMED NOTHING COULD NOT REACH THIS ARM FROM A v2 ROW
      // UNTIL THE GRAMMAR STOPPED REFUSING IT**, and rendering `(no reference)`
      // onto one puts words in the author's mouth: the row said nothing here,
      // so the view must say nothing here. The trailing space from the id
      // prefix goes with it, or the row gains a second one.
      (None, None) => {
        while line.ends_with(' ') {
          line.pop();
        }
      }
    },
  }
  // **`display()`, not `enum_str`, and this one was a live migration hazard**
  // (issue 0056). The wire form spells `Na` as `n-a`; every authored row in this
  // estate says `n/a`, and none says `n-a`. So the next
  // projection over a thread with a non-test AT would have rewritten each of those
  // rows into a spelling v2's own linter rejects at L1. A generated view is
  // supposed to reproduce the authored form, not introduce a second one.
  line.push_str(&format!(
    " -- covers {} -- status: {}",
    t.covers.join(", "),
    t.status.display()
  ));
  // **THE AT KIND NEEDS THIS LINE AND THE AC KIND DOES NOT**, which is the
  // whole cost of hv's beside-the-status shape: `AcState::Fiat` cannot be
  // matched without meeting its record, while `t.status` is a `Copy` unit enum
  // whose `display()` reads perfectly well while dropping the close entirely.
  // Same composer as the criterion line above, so the two kinds cannot drift.
  if let Some(record) = &t.fiat {
    line.push_str(&crate::model::fiat_marker(record));
  }
  if let Some(note) = &t.note {
    line.push_str(&format!(" -- {note}"));
  }
  if t.legacy.is_some() && t.file.is_some() {
    line.push_str(" -- (carried from v2; raw reference preserved in the model)");
  }
  line.push('\n');
  line
}

// ---------------------------------------------------------------------------
// steel_threads.md -- the thread index
// ---------------------------------------------------------------------------

/// Render the thread index.
///
/// Ordering matches v2's index exactly: in-flight threads first, then closed
/// ones, each block by id descending. Taken from the committed exemplar and
/// confirmed against `update_steel_threads_index` (`bin/intent_st:244`).
/// How many of an [`index_order`] run are still OPEN -- the index the closed
/// ones begin at, and so the boundary between the two groups.
///
/// **DECLARED HERE BECAUSE IT IS A FACT ABOUT THE ORDER, NOT ABOUT A SCREEN.**
/// `index_order` already sorts open-before-closed; that grouping is invisible
/// until something draws the seam, and every face that draws it must put it in
/// the same place. Computing it in a renderer would make the terminal and the
/// web agree by two people reading this function rather than by calling it.
///
/// **IT IS A COUNT, NOT A LINE.** Whether a boundary is worth drawing at all --
/// it is not, with nothing on one side of it -- is the renderer's call, because
/// that is a question about a picture.
pub fn open_run(ordered: &[&Thread]) -> usize {
  ordered.iter().take_while(|t| !t.status.is_closed()).count()
}

/// THE thread ordering: open threads first, then newest first.
///
/// **NEWEST IS THE ONE RECORD ORDER REVERSED** (issue 0743): ordinals by
/// number, hashed ids by when they were made, every hashed one above every
/// ordinal. Compared by id, a git-style id's place said nothing about its
/// age.
///
/// One function because `intent st list` and the generated index must agree --
/// `tests/unit/output_width.bats` asserts `st list --status all` and `st sync`
/// render byte-identically, and two sorts that happen to match today would
/// satisfy it until one of them changed.
pub fn index_order(threads: &[Thread]) -> Vec<&Thread> {
  open_then_newest(
    threads,
    |t| t.status.is_closed(),
    |a, b| crate::id::record_order(b, a),
  )
}

/// THE issue ordering for the explorer: open issues first, then newest first
/// (the one record order reversed, issue 0743), which is the thread rule applied one entity over (hv, 2026-09-14:
/// `/issues` listed oldest first with no seam, where `/threads` has both).
///
/// **NOT `Facade::issue_list`'s RECORD ORDER, WHICH STAYS AS IT IS.** That is
/// the order `intent issues list`, the MCP tool and the GraphQL face print;
/// this is the collection order [`issue_open_run`] marks the seam in.
pub fn issue_index_order(issues: &[Issue]) -> Vec<&Issue> {
  open_then_newest(
    issues,
    |i| i.status.is_closed(),
    |a, b| crate::id::record_order(b, a),
  )
}

/// How many of an [`issue_index_order`] run are still OPEN, for the reason
/// [`open_run`] gives for threads.
pub fn issue_open_run(ordered: &[&Issue]) -> usize {
  ordered.iter().take_while(|i| !i.status.is_closed()).count()
}

/// Open before closed, then `newest` within each group. **One sort for both
/// entities**, so threads and issues cannot come to disagree about what open
/// first means.
fn open_then_newest<T>(
  items: &[T],
  closed: impl Fn(&T) -> bool,
  newest: impl Fn(&T, &T) -> std::cmp::Ordering,
) -> Vec<&T> {
  let mut ordered: Vec<&T> = items.iter().collect();
  ordered.sort_by(|a, b| closed(a).cmp(&closed(b)).then_with(|| newest(a, b)));
  ordered
}

/// `WP/<NN>/info.md` -- a work package's cover.
///
/// **The last view v3 was missing, and the one D22 never got applied to.**
/// v2's `WP/<NN>/info.md` is the same mixed authored/generated file that D22
/// split at thread level: template sections beside prose a human wrote. D28
/// reified the prose into the thread canon as `objective` and `body`; this is the
/// other end of that, and without it AC-06.7's canon -> view -> canon has no
/// view to pass through.
///
/// `body` is emitted VERBATIM, and that is the whole point of D28's two-field
/// shape. Real work packages exceed the template freely -- ST0056's own WP-13
/// runs to hundreds of lines with sections the template never named -- so a
/// renderer that re-derived a fixed set of headings would silently drop
/// whatever it did not foresee, which is exactly what WP-10 would have done to
/// them.
///
/// `## Deliverables` is deliberately absent: D28 left it unmodelled, so it
/// arrives inside `body` like any other authored section rather than being
/// invented here from nothing.
pub fn wp_info(thread: &Thread, wp: &WorkPackage, ctx: &RenderContext<'_>) -> String {
  let mut out = String::new();
  out.push_str("---\n");
  out.push_str(&kv("wp_id", &wp.seq.heading()));
  out.push_str(&kv("title", &wp.title));
  out.push_str(&kv("scope", &wp.scope_display()));
  out.push_str(&kv("status", wp.status.display()));
  // Same rule as the thread view one level up: present only when set.
  if let Some(reason) = &wp.status_reason {
    out.push_str(&kv("status_reason", reason));
  }
  out.push_str("---\n\n");

  out.push_str(&format!("# {}: {}\n\n", wp.seq.heading(), wp.title));

  // Same slot one level down -- above the first generated heading, where its
  // author wrote it. 5 of the canary's 20 regions are work-package ones.
  if !wp.preamble.is_empty() {
    out.push_str(&wp.preamble);
    out.push_str("\n\n");
  }

  out.push_str("## Objective\n\n");
  out.push_str(&section_body(&wp.objective));

  if !wp.body.trim().is_empty() {
    out.push_str(wp.body.trim_end());
    out.push_str("\n\n");
  }

  // The acceptance pointer, not the acceptance. v2's template says the same
  // thing and it is load-bearing: ACs live in the thread's `acceptance.md`,
  // and a work package restating them is a second copy that goes stale.
  //
  // **AN AUTHORED ONE WINS, AND THE DEFAULT DEFERS TO IT.** `body` is a
  // catch-all, so a work package whose author wrote their own `## Acceptance`
  // renders two of them -- which shipped, on 40 views here and 104 across the
  // fleet. `27c4ec98` closed the SCAFFOLDING half by dropping sections nobody
  // wrote; **this is the other half, and they were always two problems.** On
  // Baize the fix took 53 doubled views to 20, and the 20 survivors are
  // authored prose that the drop rule is right to leave alone (vc measured it
  // on the estate that did NOT find the defect, which is why it was the
  // estate to verify on).
  //
  // **The deciding argument is not duplication, it is that the generated line
  // can be FALSE.** It asserts the criteria sit "under the `WP-NN` heading",
  // and `AC-NN.M`'s major number is an AC GROUP ordinal on some projects and a
  // work-package number on others -- vc's D47 ruling, after doctor had
  // silently picked one reading. Baize's own authored pointer says `AC-01`,
  // which is correct there and is precisely what the generated one contradicts.
  // **So the collision was the tool asserting a convention over the author who
  // had already stated the right one**, and deferring keeps the true copy.
  //
  // Dropping was never available for these: nobody can say "no author wrote
  // it" about them, and a project-specific fact would go with them. Renaming
  // the generated heading was the other option and is worse -- it changes
  // every view in the fleet to avoid a collision on a minority, and
  // `Acceptance` is the right name for what it is.
  if !carries_heading(&wp.body, "Acceptance") {
    out.push_str("## Acceptance\n\n");
    out.push_str(&format!(
      "{WP_ACCEPTANCE_RENDERED}{}/{ACCEPTANCE_VIEW}`, under the `{}` heading. THAT FILE IS A GENERATED VIEW -- a row authored there is discarded by the next sync. The contract is canon in the thread's model, and the verbs write it: {CONTRACT_VERBS}. This cover never restates them.\n\n",
      thread.id.shown(),
      wp.seq.heading()
    ));
  }

  finish(out, ctx, "the thread canon")
}

pub fn steel_threads(threads: &[Thread], ctx: &RenderContext<'_>) -> String {
  let ordered = index_order(threads);

  let mut out = String::new();
  out.push_str("# Steel Threads\n\n");
  out.push_str(
    "An index of every steel thread in the project. A steel thread is a self-contained unit of work focused on implementing one piece of functionality.\n\n",
  );
  // **THE TITLE, FOR THE SAME REASON `st list` SHOWS IT** (hv, 2026-08-27):
  // this index exists so a reader -- human or LLM -- can tell the threads apart
  // where a bare id is opaque. The stored slug served that badly: absent on 21
  // of the 64 threads, so those rows rendered EMPTY, and truncated at 48
  // characters on the rest, so they broke off mid-phrase.
  //
  // **No `--slug` counterpart here, deliberately.** That flag is a choice a
  // caller makes at a terminal; a generated view has no caller to make it, and
  // offering both would be a second rendering of one file with nothing to
  // select between them.
  let rows: Vec<Vec<String>> = ordered
    .iter()
    .map(|t| {
      vec![
        t.id.shown(),
        cell(&t.title),
        t.status.display().to_string(),
        t.created.clone(),
        t.completed.clone().unwrap_or_default(),
      ]
    })
    .collect();
  out.push_str(&table(
    &["ID", "Title", "Status", "Created", "Completed"],
    &rows,
    TableMode::Markdown,
  ));
  finish(out, ctx, "the thread canon")
}

// ---------------------------------------------------------------------------
// todo.md -- the flat DOING / TODO / DONE view
// ---------------------------------------------------------------------------

/// One row of the flat work view.
///
/// It carries the parts AND the rendered label rather than letting each
/// consumer re-join them: the markdown view and `intent todo --json` are two
/// renderings of one bucketing, and a second place that builds `"{id}: {title}"`
/// is a second place for the two to disagree about what an item is called.
///
/// **It did not carry the status, and that was the whole defect.** The bucket a
/// row lands in is three-valued and the status is six-valued, so bucketing
/// alone DESTROYS the distinction between the states that share a bucket --
/// `Completed` and `Cancelled` both land in DONE. The markdown renderer then
/// had nothing to compute a glyph from and emitted a constant; `--json` had
/// nothing to report and omitted it. **Both faces lost the same fact, so both
/// agreed, which is exactly the agreement this struct exists to guarantee** --
/// the doc above promises the two renderings cannot disagree about what an item
/// is called, and they did not: they were both wrong in the same way.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TodoItem {
  /// `ST0001`, or `ST0001/02` for a work package.
  pub id: String,
  /// The family, a thread or a work package. Its JSON is the row spelling,
  /// [`IdKind::row`](crate::id::IdKind::row): `thread` or `work-package`.
  pub kind: crate::id::IdKind,
  pub title: String,
  /// The state as a human reads it, from
  /// [`ThreadStatus::display`](crate::model::ThreadStatus::display) or
  /// [`WpStatus::display`](crate::model::WpStatus::display). **Carried because
  /// the bucket cannot be read back into it:** DONE means completed-or-cancelled
  /// and a `--json` consumer cannot recover which.
  pub status: &'static str,
  /// The checkbox glyph, from
  /// [`ThreadStatus::glyph`](crate::model::ThreadStatus::glyph) or
  /// [`WpStatus::glyph`](crate::model::WpStatus::glyph). Computed where the
  /// status is still in scope, which is the only place it can be computed.
  pub glyph: char,
  /// Exactly what the markdown view prints after the glyph.
  pub label: String,
  /// The work packages belonging to this thread, rendered INDENTED beneath it.
  ///
  /// **A thread and its work packages are a TREE, not a flat sibling list**
  /// (hv, 2026-08-18). Flat rows repeated the thread id on every line, split
  /// one thread's packages across DOING and TODO by their own status, and gave
  /// no way to see a thread's shape at a glance. Nesting says it once.
  ///
  /// **Every work package appears, whatever its status** -- a `done` package
  /// under a `wip` thread is exactly the progress a reader is looking for, and
  /// the old view dropped it. The BUCKET is chosen by the THREAD's status
  /// alone; a package's own status is carried by its glyph.
  ///
  /// Always empty for a work package: the tree is two levels deep because the
  /// model is.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub children: Vec<TodoItem>,
}

/// The three buckets.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TodoBuckets {
  pub doing: Vec<TodoItem>,
  pub todo: Vec<TodoItem>,
  pub done: Vec<TodoItem>,
  /// The DONE watermark in force, so a JSON consumer can tell an EMPTY done
  /// bucket from a FLUSHED one -- which is the question a reader of the plain
  /// view answers by reading the heading.
  pub watermark: Option<String>,
}

/// **THE bucketing.** Both renderings go through it.
///
/// Split out from [`todo`](fn@todo) when `--json` arrived: the alternative was a second
/// traversal applying the same status rules, and the rules are the whole
/// content of this view. Two copies would agree until someone changed one.
pub fn todo_buckets(threads: &[Thread], ctx: &RenderContext<'_>) -> TodoBuckets {
  let mut ordered: Vec<&Thread> = threads.iter().collect();
  // The one record order (issue Ib383ad5), as `steel_threads.md` and `st list`
  // read it, never `ThreadId`'s own, which puts a git-style id by its hex.
  ordered.sort_by(|a, b| crate::id::record_order(*a, *b));

  let mut doing = Vec::new();
  let mut todo_items = Vec::new();
  let mut done = Vec::new();

  for t in &ordered {
    // **The whole roster, in sequence order, whatever each one's status.** The
    // flat view showed a package only when it was `wip`, or `not-started`
    // under a `wip` thread, and dropped every `done` one -- so a thread's
    // finished work was invisible in the view whose job is showing progress.
    let children: Vec<TodoItem> = t
      .wps
      .iter()
      .map(|wp| TodoItem {
        id: crate::id::wp_address(&t.id, wp.seq),
        kind: crate::id::IdKind::WorkPackage,
        title: wp.title.clone(),
        status: wp.status.display(),
        glyph: wp.status.glyph(),
        // **The thread id is NOT repeated.** The row is already nested under
        // it, and saying it twice is what made the flat view unreadable.
        label: format!("{}: {}", wp.seq.shown(), wp.title),
        children: Vec::new(),
      })
      .collect();

    let item = TodoItem {
      id: t.id.stored(),
      kind: crate::id::IdKind::Thread,
      title: t.title.clone(),
      status: t.status.display(),
      glyph: t.status.glyph(),
      label: format!("{}: {}", t.id.shown(), t.title),
      children,
    };
    // **The THREAD's status alone chooses the bucket**, and it carries its
    // packages with it. A package cannot be filed apart from its thread, which
    // is what let one thread appear in two buckets at once.
    match t.status {
      ThreadStatus::Wip => doing.push(item),
      ThreadStatus::Triage | ThreadStatus::NotStarted | ThreadStatus::Hold => todo_items.push(item),
      ThreadStatus::Completed | ThreadStatus::Cancelled => {
        // **The watermark decides membership, not the status.** A finished
        // thread leaves this bucket when it is FLUSHED, which is the whole of
        // why v2's file never grew and v3's reached 2236 lines at Lamplight.
        if in_done_bucket(t, ctx.todo_watermark.as_deref()) {
          done.push(item);
        }
      }
    }
  }

  TodoBuckets {
    doing,
    todo: todo_items,
    done,
    watermark: ctx.todo_watermark.clone(),
  }
}

/// A `completed:` date as an instant the watermark can be compared against.
///
/// `Thread.completed` is a DATE (see [`crate::model::COMPLETED_RESOLUTION_HOURS`])
/// and the watermark is an INSTANT, so one of the two has to be widened before
/// a lexical compare means anything. v2 widens the date, in
/// `normalize_completed`: a bare `YYYY-MM-DD` becomes that day's `T00:00:00Z`.
///
/// **Widening to MIDNIGHT is the whole of the same-day semantics rather than a
/// detail of how it is spelled.** It places a completion recorded today BELOW a
/// flush run today, so `intent todo done --prune` clears the work finished this
/// morning. That is v2's behaviour and hv's ruling (2026-08-26).
///
/// **Comparing the raw strings would be very nearly right, and wrong in the one
/// place it matters.** A bare `2026-08-26` already sorts below
/// `2026-08-26T21:40:25Z`, because the shorter string loses at the first
/// position they differ -- so most of the time this function changes nothing.
/// It also sorts below `2026-08-26T00:00:00Z`, and that is v2's zero-flush
/// baseline, which would then exclude the very day it names. **An accident that
/// agrees with the rule almost everywhere is not the rule.**
fn completed_instant(completed: &str) -> String {
  // A value that already carries a time is passed through: the model says it
  // cannot happen, and a widener that silently rewrote one would be deciding
  // something it was not asked to decide.
  match completed.contains('T') {
    true => completed.to_string(),
    false => format!("{completed}T00:00:00Z"),
  }
}

/// Whether a finished thread is still in the DONE bucket.
///
/// **At or after the watermark stays; before it has been flushed.** The
/// watermark is the instant of the last `todo done --flush`/`--prune`, held in
/// project canon and carried into the store by `ingest::carry_project_state`;
/// `completed` is widened to an instant by
/// [`completed_instant`] first, so the two sides of the compare describe the
/// same kind of thing.
///
/// No watermark means nothing has ever been flushed, and every finished thread
/// is in DONE. **That is a state v2 could not represent** -- it read the
/// watermark back out of the generated file, so an absent file had to fall back
/// to a clock (start of today). v3 keeps the watermark in canon, so "never
/// flushed" is a fact rather than a gap to paper over, and the view stays a
/// function of the estate instead of of the day it was rendered. Driven by
/// `todo_watermark::an_absent_watermark_means_never_flushed_and_hides_nothing`,
/// which asserts the ancient completion rather than the absent value -- reading
/// absent as "now" sets no watermark either, so the value alone cannot tell the
/// two apart.
fn in_done_bucket(thread: &Thread, watermark: Option<&str>) -> bool {
  match (watermark, thread.completed.as_deref()) {
    (None, _) => true,
    (Some(_), None) => false,
    (Some(mark), Some(completed)) => completed_instant(completed).as_str() >= mark,
  }
}

/// Render the flat work view.
///
/// **DONE is currently every finished thread, and that is a stated gap rather
/// than the finished design.** v2 kept a watermark INSIDE this generated file
/// and read it back out, which made the view its own database -- deleting a
/// disposable file silently resurrected every flushed item. v3 replaced that
/// with an event-derived watermark, and hv then removed the concept entirely
/// (D44): with the whole estate in the database, a DONE bucket is a display
/// WINDOW computed at render time, and there is no durable state behind it to
/// keep anywhere.
///
/// **The window is a PARAMETER of this one generator, never a second
/// renderer.** vc ruled the surface (2026-08-16, under hv's standing "go with
/// your recs", raised because hv ruled the window and not which surface it
/// applies to): **the window applies to the TERMINAL render, and the committed
/// `todo.md` carries everything.** A window resolved against a clock makes a
/// file's content depend on when it was generated rather than on what
/// happened, and this repository commits `todo.md` -- so a windowed file would
/// diff with no cause in the estate, which is committed churn under D02. A
/// terminal render is a moment and may depend on now; a committed file is a
/// record and may not.
///
/// **THE DONE WATERMARK COMES FROM [`RenderContext::todo_watermark`]** -- never
/// from the previous render of this file, and never from a clock. v2 read its
/// own output back to find the watermark and defaulted to start-of-today when
/// it could not, which made the view both the input and the output.
pub fn todo(threads: &[Thread], ctx: &RenderContext<'_>) -> String {
  let buckets = todo_buckets(threads, ctx);

  let mut out = String::new();
  out.push_str(TODO_FRONTMATTER);
  out.push_str("# TODO\n\n");
  out.push_str("A DOING / TODO / DONE view, projected from steel-thread and work-package status: one row per steel thread, with its work packages nested beneath it. Generated -- change a status with the CLI, never by editing this file.\n\n");
  out.push_str(&bucket("DOING", &buckets.doing));
  out.push_str(&bucket("TODO", &buckets.todo));
  // **THE HEADING CARRIES THE WATERMARK, which is what makes a small DONE
  // bucket readable as FLUSHED rather than as empty.** `## DONE:<T>` verbatim
  // from v2 (`bin/intent_todo`'s `DONE_HEADING_PREFIX`), on hv's ruling of
  // 2026-08-26: <T> is the instant the last prune ran, so the line answers
  // "where is the cutoff" without needing anything else open.
  //
  // v3 never PARSES this line -- the watermark comes from canon, which is why
  // deleting this file does not undo a flush -- so the shape is owed to the
  // reader rather than to a grep. It is v2's shape because a person who has
  // read a v2 `todo.md` should not have to learn a second one.
  match ctx.todo_watermark.as_deref() {
    Some(mark) => out.push_str(&format!("## DONE:{mark}\n\n")),
    None => out.push_str("## DONE\n\n"),
  }
  out.push_str(&items(&buckets.done));
  finish(out, ctx, "the thread canon")
}

fn bucket(name: &str, rows: &[TodoItem]) -> String {
  format!("## {name}\n\n{}", items(rows))
}

/// **Takes the rows, not their labels.** It was handed `&[String]` and so could
/// only emit a constant glyph -- the status had been dropped one call earlier,
/// which is why no test of this function could have caught it.
fn items(rows: &[TodoItem]) -> String {
  if rows.is_empty() {
    return format!("{EMPTY_ITEMS}\n\n");
  }
  let mut out = String::new();
  for row in rows {
    write_row(&mut out, row, 0);
  }
  out.push('\n');
  out
}

/// One row and everything under it, two spaces per level.
///
/// Recursive rather than a two-level loop because the shape is a tree and a
/// hand-unrolled second level would have to be found and changed if the model
/// ever grows a third. Today `children` is empty below depth one.
fn write_row(out: &mut String, row: &TodoItem, depth: usize) {
  let indent = "  ".repeat(depth);
  out.push_str(&format!("{indent}- [{}] {}\n", row.glyph, row.label));
  for child in &row.children {
    write_row(out, child, depth + 1);
  }
}

/// The paragraph under the estate view's heading.
const ESTATE_TODO_INTRO: &str = "A DOING / TODO / DONE view of every Intent project in this host's registry: one row per steel thread, with its work packages nested beneath it, under its project. DONE is one count for each project, and `intent todo` in a project lists its own. Generated -- change a status with the CLI in its project, never by editing this view.\n\n";

/// The estate's todo view as text (STae4f787): one DOING, one TODO and one
/// DONE, with a heading for each project that has rows in a bucket, DONE as
/// one count for each project read (hv decision 124), then the projects that
/// were not read and the Intent projects that the registry lacks.
///
/// **ON THIS VIEW'S OWN ROW WRITER** (`items`, `write_row`), so a row in
/// the estate's view reads as it reads in its project's `todo.md`.
pub fn estate_todo(view: &crate::estate::todo::EstateTodo) -> String {
  use crate::estate::todo::ProjectState;
  let mut doing: Vec<(&str, &[TodoItem])> = Vec::new();
  let mut todo: Vec<(&str, &[TodoItem])> = Vec::new();
  let mut done: Vec<String> = Vec::new();
  let mut unread: Vec<String> = Vec::new();
  let mut unregistered: Vec<String> = Vec::new();
  for project in &view.projects {
    match &project.state {
      ProjectState::Read {
        watermark,
        doing: doing_rows,
        todo: todo_rows,
        done_count,
      } => {
        doing.push((project.name.as_str(), doing_rows.as_slice()));
        todo.push((project.name.as_str(), todo_rows.as_slice()));
        done.push(match watermark {
          Some(mark) => format!("- {}: {done_count} done since {mark}\n", project.name),
          None => format!("- {}: {done_count} done\n", project.name),
        });
      }
      ProjectState::Unread(why) => unread.push(format!(
        "- {} (`{}`): {} Remedy: {}\n",
        project.name, project.root, why.why, why.remedy
      )),
      ProjectState::Unregistered(how) => unregistered.push(format!(
        "- {} (`{}`): {}\n",
        project.name, project.root, how.remedy
      )),
    }
  }
  let mut out = String::from("# Estate TODO\n\n");
  out.push_str(ESTATE_TODO_INTRO);
  out.push_str(&estate_bucket("DOING", &doing));
  out.push_str(&estate_bucket("TODO", &todo));
  out.push_str(&estate_lines("DONE", &done));
  if !unread.is_empty() {
    out.push_str(&estate_lines("Not read", &unread));
  }
  if !unregistered.is_empty() {
    out.push_str(&estate_lines("Not registered", &unregistered));
  }
  if !view.unscanned.is_empty() {
    let lines: Vec<String> = view
      .unscanned
      .iter()
      .map(|why| format!("- {why}\n"))
      .collect();
    out.push_str(&estate_lines(
      "Not scanned for unregistered projects",
      &lines,
    ));
  }
  while out.ends_with('\n') {
    out.pop();
  }
  out.push('\n');
  out
}

/// One bucket of the estate's view: a heading for each project with rows in
/// it, each project's rows by [`items`], and [`EMPTY_ITEMS`] when no project
/// has any.
fn estate_bucket(name: &str, projects: &[(&str, &[TodoItem])]) -> String {
  let mut out = format!("## {name}\n\n");
  let mut any = false;
  for (project, rows) in projects {
    if rows.is_empty() {
      continue;
    }
    any = true;
    out.push_str(&format!("### {project}\n\n{}", items(rows)));
  }
  if !any {
    out.push_str(&format!("{EMPTY_ITEMS}\n\n"));
  }
  out
}

/// A section of the estate's view whose lines are written already, or
/// [`EMPTY_ITEMS`] when it has none.
fn estate_lines(name: &str, lines: &[String]) -> String {
  if lines.is_empty() {
    return format!("## {name}\n\n{EMPTY_ITEMS}\n\n");
  }
  format!("## {name}\n\n{}\n", lines.concat())
}

// ---------------------------------------------------------------------------
// Rendering the whole estate, and the skew check
// ---------------------------------------------------------------------------

/// Render one issue's `intent/issues/<nnnn>.md` (AC-01.1).
///
/// **THE BODY IS EMITTED VERBATIM AND NOTHING PARSES IT.** `Issue::body` is
/// the authored prose whole -- its own `# <nnnn>: <title>` heading included,
/// which is CARRIED rather than reconstructed because on this estate three
/// issues of forty do not reconstruct from `number` + `title`. So this
/// function does not write a heading: doing so would put a second, sometimes
/// contradictory, title above the author's own.
///
/// **The optional fields are present only when set, which is the same rule the
/// thread view one level up uses.** An issue migrated from v2 carries no
/// `closed` and often no `severity`, and rendering `closed:` with an empty
/// value would assert a field the record does not have.
pub fn issue(issue: &Issue, ctx: &RenderContext<'_>) -> String {
  let mut out = String::new();
  out.push_str("---\n");
  out.push_str(&kv("issue", &issue.number.shown()));
  out.push_str(&kv("title", &issue.title));
  out.push_str(&kv("status", issue.status.display()));
  if let Some(severity) = &issue.severity {
    out.push_str(&kv("severity", severity));
  }
  out.push_str(&kv("created", &issue.created));
  if let Some(closed) = &issue.closed {
    out.push_str(&kv("closed", closed));
  }
  if let Some(reporter) = &issue.reporter {
    out.push_str(&kv("reporter", reporter));
  }
  out.push_str("---\n\n");

  if !issue.body.trim().is_empty() {
    out.push_str(issue.body.trim_end());
    out.push_str("\n\n");
  }

  finish(out, ctx, "the issue canon")
}

/// Which thread or issue in canon owns a path, if any.
///
/// **The single answer, consulted by the write path and the diagnostic path
/// alike.** `Facade::projection` uses it to decide what to WRITE and
/// [`skew_against`] uses it to decide what a missing file MEANS; two copies
/// would let those two disagree about whether a view should exist, which is
/// exactly the divergence `.intentfiles` exists to settle.
///
/// **THE PATH IS READ BY [`Project::owner_of`], AND CANON SAYS WHETHER THE
/// RECORD IT NAMES EXISTS.** Neither half spells the layout or an id's pattern,
/// so the answer moves with the directory and with the id's form.
///
/// `None` is a real answer and not a failure: `steel_threads.md` and `todo.md`
/// are project-level, belong to no artefact, and so are never subject to the
/// manifest.
pub fn owner(project: &Project, path: &std::path::Path, canon: &Canon) -> Option<Named> {
  project.owner_of(path).filter(|owner| match owner {
    Named::Thread(id) => canon.threads.iter().any(|t| t.id == *id),
    Named::Issue(number) => canon.issues.iter().any(|i| i.number == *number),
  })
}

/// The artefact a view realises, when the manifest says that artefact is NOT
/// realised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undeclared {
  /// A thread, as [`owner`] names it.
  Thread(crate::id::ThreadId),
  /// An issue, as [`owner`] names it, with its record's status: the owner was
  /// found in canon, so the status is the record's own and a reader never
  /// looks it up a second time (the ST0095 close critic's W1).
  Issue {
    number: crate::id::IssueId,
    status: crate::model::IssueStatus,
  },
  /// A board or inbox view whose node has no migrated `wb_node` row.
  Board(String),
}

/// The artefact this view realises, WHEN the manifest says it is not realised --
/// so an absent file is the design working rather than a loss, and a written one
/// is the projection disobeying the manifest.
///
/// **ONE PREDICATE OVER BOTH ARTEFACT KINDS, AND IT RETURNS THE OWNER RATHER
/// THAN A BOOLEAN, because every caller needs the id for its own remedy** -- and
/// a caller that re-derives the id has re-derived the rule with it. Three
/// callers: this file's skew check, both arms, and the projection in `facade`.
///
/// **The question was spelled three ways and two of them were wrong.**
/// A thread-only owner answered `None` for `intent/issues/<nnnn>.md`, and `None`
/// inside an `is_some_and` or an `&&` is `false` -- which reads as *this view's
/// owner is declared*, the one answer that is never safe to assume. The
/// projection carried that sentence and wrote 284 views against a manifest
/// declaring none; the skew check's absent-view arm carried it and reported
/// all 284 as missing, at rc=1, on a tree `organize` had just made correct.
/// **Neither was found by a fixture**: every arm that reaches an issue does so
/// through `issues add`, which declares it, so no fixture built that way can
/// hold an undeclared issue -- and every one of the estate's was.
///
/// `None` here means nothing is undeclared: either the artefact is declared, or
/// the path is a project-level view -- `todo.md`, `steel_threads.md` -- which
/// belongs to no artefact, so no manifest entry can excuse its absence.
pub fn undeclared_owner(
  project: &Project,
  path: &std::path::Path,
  canon: &Canon,
  realised: &crate::intentfiles::Realised,
) -> Option<Undeclared> {
  if let Some(record) = owner(project, path, canon) {
    return match record {
      Named::Thread(id) => (!realised.declares(&id)).then_some(Undeclared::Thread(id)),
      Named::Issue(number)
        if realised.declares_artefact(crate::intentfiles::Sigil::Issue, &number.stored()) =>
      {
        None
      }
      // `owner` found the issue in canon, so this finds it too.
      Named::Issue(number) => {
        canon
          .issues
          .iter()
          .find(|i| i.number == number)
          .map(|i| Undeclared::Issue {
            number,
            status: i.status,
          })
      }
    };
  }
  // **A WHITEBOARD VIEW EXISTS FOR EXACTLY THE NODES THE STORE HOLDS** (vc,
  // 2026-09-13), and the manifest has no word for a board: there is no
  // `.intentfiles` grammar for one, deliberately. So the owner of a board or
  // inbox view is its node, and it is unrealised when that node has no row --
  // an estate whose `intent/whiteboard/` is hand-authored and unregistered
  // sees no view, no skew and no manifest line.
  if let Some(node) = whiteboard_owner(project, path) {
    // **REGISTERED IS NOT ENOUGH; MIGRATED IS** (0317). A node read off its
    // header holds a row and none of its markdown, so a render of that row is an
    // empty board, and projecting it would write over the board the migration
    // exists to carry.
    return (!canon
      .boards
      .iter()
      .any(|b| b.node.moniker == node && b.node.migrated_at.is_some()))
    .then_some(Undeclared::Board(node));
  }
  None
}

/// The node a path under `intent/whiteboard/<node>/` belongs to, when the path
/// is that node's board view or one of its inbox views.
fn whiteboard_owner(project: &Project, path: &std::path::Path) -> Option<String> {
  let rest = path.strip_prefix(project.whiteboard_dir()).ok()?;
  let mut parts = rest.components();
  let node = parts.next()?.as_os_str().to_str()?.to_string();
  let file = parts.next()?.as_os_str().to_str()?;
  if parts.next().is_some() {
    return None;
  }
  let is_view = file == "wip.md" || (file.starts_with("inbox.") && file.ends_with(".md"));
  is_view.then_some(node)
}

/// The node whose verbs write a whiteboard file (issue 0612): a node's
/// `board.json` and `wip.md` are its own, and an inbox view
/// `<recipient>/inbox.<sender>.md` is its SENDER's, because the view renders
/// from the sender's board alone. `None` for anything else.
pub(crate) fn whiteboard_writer(project: &Project, path: &std::path::Path) -> Option<String> {
  let rest = path.strip_prefix(project.whiteboard_dir()).ok()?;
  let mut parts = rest.components();
  let node = parts.next()?.as_os_str().to_str()?;
  let file = parts.next()?.as_os_str().to_str()?;
  if parts.next().is_some() {
    return None;
  }
  match file {
    "board.json" | "wip.md" => Some(node.to_string()),
    _ => file
      .strip_prefix("inbox.")
      .and_then(|f| f.strip_suffix(".md"))
      .map(str::to_string),
  }
}

/// A stored instant as a board renders it: minute granularity, `Z`-marked.
///
/// **IT TRUNCATES A STORED VALUE AND READS NO CLOCK**: no door takes a
/// timestamp and no view reads one either. The store holds `2026-09-12T19:02:38.616Z` because a
/// stamp is written once and compared; a board is read by people and has always
/// carried `2026-09-12 19:02Z`. Converting one to the other is a pure function
/// of the input, so the view stays byte-identical across renders.
///
/// A value it cannot read is emitted VERBATIM rather than repaired. `authored_at`
/// carries what a migrated board's markdown claimed, including stamps known to
/// be invented, and a renderer that silently normalised those would be laundering
/// them into a form indistinguishable from a real reading.
///
/// **IT IS ALSO A MESSAGE'S ANCHOR** (issue 0523): `wb edit message` finds a
/// message by the stamp its inbox heading shows, so it asks this function
/// rather than spelling the format a second time. Public since issue 0627, so
/// the CLI names what `wb archive message --handled` moved by the same stamp.
pub fn board_stamp(iso: &str) -> String {
  match (iso.find('T'), iso.len() >= 16) {
    (Some(10), true) => format!("{} {}Z", &iso[..10], &iso[11..16]),
    _ => iso.to_string(),
  }
}

/// The header block, which is NOT YAML and is written the way it is read: one
/// line per key, the value everything after the first `: `, no escaping.
///
/// **`focus` IS THE ONE VALUE THAT GETS DELIMITERS, and they are display rather
/// than syntax.** The reader strips one pair of surrounding double quotes; a
/// quote INSIDE the value is literal and must not be escaped, which is exactly
/// what a node hand-writing prose does naturally and what a node that knows YAML
/// gets wrong. The renderer emitting the un-escaped form is what makes the
/// round trip through a line-oriented reader ([`crate::wbmigrate::read_board`])
/// byte-identical. The launcher's `fm_get` was the other such reader until
/// issue 0609, when the launcher stopped reading boards at all.
fn board_header(node: &crate::model::WbNode) -> String {
  let mut out = String::from("---\n");
  out.push_str(&kv("node", &node.moniker));
  out.push_str(&kv("name", &node.name));
  out.push_str(&kv("role", &node.role));
  out.push_str(&kv(
    "session_id",
    node.session_id.as_deref().unwrap_or("none"),
  ));
  out.push_str(&kv("heartbeat_at", &board_stamp(&node.heartbeat_at)));
  out.push_str(&kv("status", &crate::model::enum_str(&node.status)));
  out.push_str(&format!("focus: \"{}\"\n", node.focus));
  out.push_str(&format!("claims: [{}]\n", node.claims.join(", ")));
  out.push_str("---\n\n");
  out
}

// ST0069 AT-14.2: the two renderers below are its unit half; `render_all`
// names their live paths, and tests/wb_views_are_generated.rs is its skew half.
/// One node's board as `intent/whiteboard/<node>/wip.md`.
///
/// **EVERY SECTION IS EMITTED, INCLUDING THE EMPTY ONES.** A board with no
/// `## TODO` heading cannot be told from a build that does not carry TODO items,
/// which is the reason `index status` names its unfired reasons -- and on a
/// board it is worse, because a reader concludes a peer has nothing queued when
/// the truth is that nobody can see. Empty sections carry `_(none)_`, the same
/// sentinel shape the inboxes already use for the same reason.
///
/// **ONE SECTION BELONGS TO ONE BOARD.** `## Standing directives` is `hv`'s, so
/// every other board omits it rather than printing it empty (issue 0375).
///
/// **ARCHIVED ITEMS DO NOT RENDER.** The extract carries them because the round
/// trip is lossless, and a board that only ever grew would defeat the bound this
/// model exists to enforce. What they said stays in the store and in the
/// extract; the view is the LIVE board.
pub fn wb_board(board: &crate::model::Board, ctx: &RenderContext<'_>) -> String {
  finish(wb_board_body(board), ctx, "the whiteboard model")
}

/// A board's item sections, in the order the view renders them, with each
/// heading. **ONE ORDER**: `wb pickup` counts a peer's unshown items in it, so
/// the counts read in the order the board they point at does.
pub const BOARD_SECTIONS: [(crate::model::WbItemKind, &str); 6] = [
  (crate::model::WbItemKind::Doing, "DOING"),
  (crate::model::WbItemKind::Todo, "TODO"),
  (crate::model::WbItemKind::Hold, "Holds"),
  (crate::model::WbItemKind::Directive, "Standing directives"),
  (crate::model::WbItemKind::Watchout, "Watch-outs"),
  (crate::model::WbItemKind::Decision, "Decisions"),
];

/// The mark an edited item or message carries wherever it renders (issue
/// 0525), so the views and the CLI spell it once. It says that the text
/// changed, and never what it said before.
pub fn edited_mark(edited_at: Option<&String>) -> &'static str {
  if edited_at.is_some() { " (edited)" } else { "" }
}

/// The mark a message its recipient has cleared carries on the CLI's line
/// under `--all` (issue 0531). **NOT IN THE INBOX VIEW** since issue 0612: the
/// view is the sender's, and the mark is the recipient's.
pub fn handled_mark(state: &crate::model::WbMessageState) -> &'static str {
  if *state == crate::model::WbMessageState::Handled {
    " (handled)"
  } else {
    ""
  }
}

/// The mark a message its sender has archived carries wherever it is still
/// listed (issue 0627): after `(handled)` on the CLI's line under `--all`, and
/// beside an address a message refusal lists. **NOT IN THE INBOX VIEW**, which
/// leaves an archived message out altogether.
pub fn archived_mark(archived_at: Option<&String>) -> &'static str {
  if archived_at.is_some() {
    " (archived)"
  } else {
    ""
  }
}

/// An item's text with [`edited_mark`] at the end of its FIRST line (ic's
/// review of 0525). After the last line, the mark turned a closing fence into
/// text, so everything below the item read as code, and on an item ending in a
/// list it read as the last sub-bullet's. A one-line item is unchanged.
pub fn edited_item_text(text: &str, edited_at: Option<&String>) -> String {
  let end = text.find(['\r', '\n']).unwrap_or(text.len());
  format!("{}{}{}", &text[..end], edited_mark(edited_at), &text[end..])
}

/// How far a board view sets an item's continuation lines in: the width of
/// its `- `, which is what keeps them inside the list item (issue 0532).
pub const ITEM_INDENT: &str = "  ";

/// An item's text with every line after its first set in by `indent`, so a
/// multi-line item stays ONE item wherever it is printed (issue 0532).
///
/// **AT COLUMN 0 A CONTINUATION LINE LEFT ITS LIST ITEM.** A sub-bullet read as
/// a sibling item, and a fenced block's closing fence, outside the item, opened
/// a new block that ran to the end of the board, so every section below it
/// rendered as code. An empty line stays empty, so no trailing whitespace is
/// left for a formatter to strip; a one-line text comes back unchanged.
pub fn item_lines(text: &str, indent: &str) -> String {
  let mut lines = text.split('\n');
  let mut out = lines.next().unwrap_or_default().to_string();
  for line in lines {
    out.push('\n');
    if !line.is_empty() {
      out.push_str(indent);
      out.push_str(line);
    }
  }
  out
}

/// [`wb_board`] without the generated footer: the bytes the prose index splits.
///
/// **ONE LAYOUT, TWO READERS.** The index takes a board's sections from the
/// same function the view is rendered from, so a search hit and the file it
/// names cannot disagree about where a line sits.
pub fn wb_board_body(board: &crate::model::Board) -> String {
  let mut out = board_header(&board.node);
  out.push_str(&format!(
    "# {} ({})\n\n",
    board.node.name, board.node.moniker
  ));
  for (kind, heading) in BOARD_SECTIONS {
    let live: Vec<&crate::model::WbItem> = board
      .items
      .iter()
      .filter(|i| i.kind == kind && i.state == crate::model::WbItemState::Live)
      .collect();
    // `hv`'s board carries the section empty or not; any other board carries it
    // only if it holds a live directive no door could have written, which is then
    // shown rather than hidden.
    if kind == crate::model::WbItemKind::Directive
      && board.node.moniker != crate::model::HYPERVISOR
      && live.is_empty()
    {
      continue;
    }
    out.push_str(&format!("## {heading}\n\n"));
    if live.is_empty() {
      out.push_str(&format!("{EMPTY_ITEMS}\n\n"));
      continue;
    }
    for item in live {
      out.push_str(&format!(
        "- {}\n",
        item_lines(
          &edited_item_text(&item.text, item.edited_at.as_ref()),
          ITEM_INDENT
        )
      ));
    }
    out.push('\n');
  }
  out
}

/// One ordered (sender, recipient) pair as
/// `intent/whiteboard/<recipient>/inbox.<sender>.md`.
///
/// **THE HEADER RESTATES THE ROUTING THE PATH ALREADY ENCODES**, so the file is
/// self-describing when it is read alone -- which is how a board is usually
/// read, one file at a time, by somebody who did not open the directory.
///
/// **EVERY MESSAGE THE SENDER SENT RENDERS, HANDLED OR NOT, AND THE VIEW SAYS
/// NOTHING ABOUT HANDLING** (issue 0612). `sent` is the sender's board and the
/// view is the sender's to write, so a recipient's clear changes no file but its
/// own `board.json`; handled state shows in `wb pickup` and `wb show --all`,
/// which read the store.
///
/// **EXCEPT WHAT ITS SENDER HAS ARCHIVED** (issue 0627): the sender's own act,
/// on the sender's own board, so the view still has one writer. An archived
/// message is left out with no count, as if it had never been rendered there,
/// and `wb show --all` and the JSON still carry it.
pub fn wb_inbox(
  sender: &str,
  recipient: &str,
  sent: &[crate::model::WbSent],
  ctx: &RenderContext<'_>,
) -> String {
  finish(
    wb_inbox_body(sender, recipient, sent),
    ctx,
    "the whiteboard model",
  )
}

/// [`wb_inbox`] without the generated footer, for the prose index. `sent` is
/// the sender's board's, in its own order, which is send order.
pub fn wb_inbox_body(sender: &str, recipient: &str, sent: &[crate::model::WbSent]) -> String {
  let mut out = format!("# inbox: {sender} -> {recipient}\n\n");
  let mine: Vec<&crate::model::WbSent> = sent
    .iter()
    .filter(|m| m.recipient == recipient && m.archived_at.is_none())
    .collect();
  if mine.is_empty() {
    out.push_str(&format!("{EMPTY_INBOX}\n"));
    return out;
  }
  for m in mine {
    out.push_str(&format!("## ({})", board_stamp(&m.recorded_at)));
    // **A CARRIED ENTRY SHOWS THE STAMP IT WAS WRITTEN WITH, AS CLAIMED TEXT**
    // (vc, ruled 2026-09-14). A migration stamps every entry it carries with one
    // `recorded_at`, so the heading alone loses the inbox's order. The written
    // stamp rides beside it verbatim and is never parsed (D33), after the
    // heading's own stamp, where nothing reads a time.
    // Issue 0382: a carried entry rendered only the moment of the carry.
    if let Some(claimed) = &m.authored_at {
      out.push_str(&format!(" claimed {claimed}"));
    }
    if let Some(re) = &m.re {
      out.push_str(&format!(" Re: {re}"));
    }
    if m.fyi {
      out.push_str(" FYI only -- no response needed.");
    }
    out.push_str(edited_mark(m.edited_at.as_ref()));
    out.push_str("\n\n");
    out.push_str(&m.body);
    out.push_str("\n\n");
  }
  out
}

/// Every view the model implies, in a stable order.
/// Which of a thread's generated files a view is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadView {
  Info,
  Acceptance,
  WpInfo(crate::id::WpId),
}

/// One of a thread's views with the record it renders from: a work package's
/// cover carries its package, so no reader pairs a view with a package by
/// position (close sweep, critic W5).
#[derive(Clone, Copy)]
enum ViewSource<'t> {
  Info,
  Acceptance,
  WpInfo(&'t WorkPackage),
}

impl ViewSource<'_> {
  fn view(self) -> ThreadView {
    match self {
      ViewSource::Info => ThreadView::Info,
      ViewSource::Acceptance => ThreadView::Acceptance,
      ViewSource::WpInfo(wp) => ThreadView::WpInfo(wp.seq),
    }
  }
}

/// **WHICH VIEWS A THREAD HAS, SAID ONCE** (ST1c2db93 close sweep, A 1.10):
/// its cover, its acceptance view, and each work package's cover in the
/// thread's own package order. [`ThreadView::of`] lists them, [`thread_views`]
/// renders each of them, and `organize` declares each one's path.
fn view_sources(thread: &Thread) -> impl Iterator<Item = ViewSource<'_>> {
  [ViewSource::Info, ViewSource::Acceptance]
    .into_iter()
    .chain(thread.wps.iter().map(ViewSource::WpInfo))
}

impl ThreadView {
  /// The views `thread` has, in `view_sources`' order.
  pub fn of(thread: &Thread) -> Vec<ThreadView> {
    view_sources(thread).map(ViewSource::view).collect()
  }

  /// The file's path within the thread's own directory.
  pub fn file(self) -> String {
    match self {
      ThreadView::Info => crate::project::INFO_VIEW.to_string(),
      ThreadView::Acceptance => crate::project::ACCEPTANCE_VIEW.to_string(),
      ThreadView::WpInfo(seq) => Project::wp_rel(seq)
        .join(crate::project::INFO_VIEW)
        .to_string_lossy()
        .into_owned(),
    }
  }

  /// Where the file lives in `project`.
  pub fn path(self, project: &Project, id: &str) -> std::path::PathBuf {
    match self {
      ThreadView::Info => project.info_view(id),
      ThreadView::Acceptance => project.acceptance_view(id),
      ThreadView::WpInfo(seq) => project.wp_info_view(id, seq),
    }
  }
}

/// Every file one thread renders, with its text.
///
/// **ONE LIST, TWO READERS** (issue 0399): [`render_all`] writes these to their
/// paths and [`read_thread_file`] reads one back by name, so which views a
/// thread has is said once rather than in the walk and again in the explorer.
pub fn thread_views(thread: &Thread, ctx: &RenderContext<'_>) -> Vec<(ThreadView, String)> {
  view_sources(thread)
    .map(|source| {
      let text = match source {
        ViewSource::Info => info(thread, ctx),
        ViewSource::Acceptance => acceptance(thread, ctx),
        ViewSource::WpInfo(wp) => wp_info(thread, wp, ctx),
      };
      (source.view(), text)
    })
    .collect()
}

/// What one of a thread's files holds, read from the model with nothing written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadFileRead {
  /// A generated view as it renders, or an attachment's text as the store holds it.
  Text(String),
  /// An attachment the thread carries whose content is not text.
  Opaque,
  /// A file the thread does not carry.
  Absent,
  /// A case variant of the thread's own `of` (issue 0719), which no door
  /// carries or reads.
  CaseVariant { of: std::path::PathBuf },
}

/// The file `file` of `thread`, relative to its directory (issue 0399).
///
/// **WHAT KIND OF FILE IT IS IS `Project::classify`'s TO SAY** -- the one
/// classifier ingest, doctor and the renderer already ask -- and this only reads
/// what that answer names. **Absence is said**: a pane showing nothing for
/// `impl.md` would read as an empty file on a thread that has no such file.
pub fn read_thread_file(thread: &Thread, file: &str, ctx: &RenderContext<'_>) -> ThreadFileRead {
  use crate::project::ThreadFile;
  match Project::classify(std::path::Path::new(file)) {
    ThreadFile::GeneratedView => thread_views(thread, ctx)
      .into_iter()
      .find(|(view, _)| view.file() == file)
      .map_or(ThreadFileRead::Absent, |(_, text)| {
        ThreadFileRead::Text(text)
      }),
    ThreadFile::Canon => match serde_json::to_string_pretty(thread) {
      Ok(json) => ThreadFileRead::Text(json),
      Err(e) => ThreadFileRead::Text(format!("error: the thread would not serialise: {e}")),
    },
    ThreadFile::Attachment => match thread.attachments.iter().find(|a| a.path == file) {
      Some(attachment) => attachment
        .text
        .clone()
        .map_or(ThreadFileRead::Opaque, ThreadFileRead::Text),
      None => ThreadFileRead::Absent,
    },
    ThreadFile::CaseVariant { of } => ThreadFileRead::CaseVariant { of },
  }
}

/// The views these records own: each thread's, then each issue's.
///
/// **EACH IS RENDERED FROM ITS OWN RECORD AND THE CONTEXT, AND NO OTHER
/// RECORD**, so an entity verb's write renders the records it changed and
/// leaves every other record's views alone (issue I6a03b0f). The two views that
/// read every thread are [`index_views`].
pub fn record_views<'a>(
  project: &Project,
  threads: impl IntoIterator<Item = &'a Thread>,
  issues: impl IntoIterator<Item = &'a Issue>,
  ctx: &RenderContext<'_>,
) -> Vec<View> {
  let mut views = Vec::new();
  for thread in threads {
    for (view, content) in thread_views(thread, ctx) {
      views.push(View {
        path: view.path(project, &thread.id),
        content,
      });
    }
  }
  // **EVERY ISSUE RENDERS, OPEN OR CLOSED, AND THE OPEN FILTER LIVES IN THE
  // DECLARATION** (`intentfiles::default_declaration`). This is exactly how
  // threads above already work: all of them render, the manifest names the
  // ones being worked on, and anything undeclared is dehydrated by the path
  // that already exists. Teaching this loop about status would put the
  // open/closed rule in two places, and the second copy is the one that goes
  // stale -- so AC-01.3's "a closed issue is undeclared and its file is
  // dehydrated on apply" is satisfied without this function knowing what
  // closed means.
  for issue in issues {
    views.push(View {
      path: project.issue_view(issue.number),
      content: self::issue(issue, ctx),
    });
  }
  views
}

/// Every view the model implies: each record's, each board's and the two index
/// views.
pub fn render_all(project: &Project, canon: &Canon, ctx: &RenderContext<'_>) -> Vec<View> {
  let mut views = record_views(project, &canon.threads, &canon.issues, ctx);
  // **EVERY BOARD, AND AN INBOX FOR EACH ORDERED PAIR `inbox_renders` OPENS**,
  // an empty one included: an inbox that exists and says `_(empty)_` reads
  // differently from one that is missing, and only the first is true.
  // **AN INBOX RENDERS FROM ITS SENDER'S BOARD ALONE** (issue 0612), so the
  // view's one writer is the sender, and a fresh checkout of what the sender
  // committed reads it clean whatever the recipient has handled.
  for board in &canon.boards {
    let node = &board.node.moniker;
    views.push(View {
      path: project.wb_board_view(node),
      content: wb_board(board, ctx),
    });
    for peer in &canon.boards {
      let sender = &peer.node.moniker;
      if !inbox_renders(canon, peer, board) {
        continue;
      }
      views.push(View {
        path: project.wb_inbox_view(node, sender),
        content: wb_inbox(sender, node, &peer.sent, ctx),
      });
    }
  }
  views.extend(index_views(project, &canon.threads, ctx));
  views
}

/// Whether the generator renders `recipient`'s inbox from `sender`: the one
/// rule for which ordered pairs of boards have an inbox view, read by
/// `render_all` and by whatever must account for every view it renders.
pub fn inbox_renders(
  canon: &Canon,
  sender: &crate::model::Board,
  recipient: &crate::model::Board,
) -> bool {
  let (from, to) = (&sender.node.moniker, &recipient.node.moniker);
  // A board that declares a team renders the human seat's one pair, with the
  // mediator, and no other pair of its (ST0092 WP-05).
  if from == to || !crate::model::pair_open(canon.declaration.as_ref(), from, to) {
    return false;
  }
  // **A RETIRED NODE'S PAIR VIEWS GO WHEN THEY HOLD NOTHING LIVE** (ST0092
  // WP-04): a message stays in its recipient's inbox until that recipient
  // handles it, so the view stays while one is live and is removed after.
  let retired = recipient.node.retired.is_some() || sender.node.retired.is_some();
  !retired || holds_live(sender, recipient)
}

/// Whether `sender` sent `recipient` a message the sender has not archived and
/// the recipient has not handled: what keeps a retired node's pair view.
pub fn holds_live(sender: &crate::model::Board, recipient: &crate::model::Board) -> bool {
  live_to(sender, recipient).next().is_some()
}

/// Each message `sender` sent `recipient` that the sender has not archived and
/// the recipient has not handled, in send order: the one reading of a live
/// message that a retirement's report, a retired pair's view and a sender's
/// pickup share.
pub fn live_to<'a>(
  sender: &'a crate::model::Board,
  recipient: &'a crate::model::Board,
) -> impl Iterator<Item = &'a crate::model::WbSent> + 'a {
  sender.sent.iter().filter(move |m| {
    m.recipient == recipient.node.moniker
      && m.archived_at.is_none()
      && !recipient
        .handled
        .iter()
        .any(|h| h.id == m.id && h.sender == sender.node.moniker)
  })
}

/// The two index views, `intent/st/steel_threads.md` and `intent/todo.md`
/// ([`crate::project::INDEX_VIEWS`]), each rendered from every thread.
///
/// **ONE HOME FOR THE PAIR, BECAUSE `init` WRITES IT TOO** (issue 0448). A
/// project `init` created had neither file, and `doctor` counted an absent one
/// as skew even with no thread to render, so the first commit of every new
/// project was refused by the gate `claude upgrade --apply` had just wired.
/// `init` writes exactly what [`render_all`] would, from this function, so the
/// two cannot come to disagree about what a fresh estate's index views say.
pub fn index_views(project: &Project, threads: &[Thread], ctx: &RenderContext<'_>) -> [View; 2] {
  [
    View {
      path: project.steel_threads_view(),
      content: steel_threads(threads, ctx),
    },
    todo_view(project, threads, ctx),
  ]
}

/// The flat DOING / TODO / DONE view, one of [`index_views`], which
/// `intent todo update` writes on its own.
pub fn todo_view(project: &Project, threads: &[Thread], ctx: &RenderContext<'_>) -> View {
  View {
    path: project.todo_view(),
    // **`All`, and it is not a default reached for want of a window.** This is
    // the rendered file, and D44's window is ruled terminal-only precisely so
    // that a generated file stays a function of the model and nothing else.
    content: todo(threads, ctx),
  }
}

/// Render every view and write it through a [`WriteSet`].
///
/// **THIS FUNCTION HAS NO PRODUCTION CALLER AND IS NOT A SECOND WRITE PATH.**
/// Every caller is a test. It once wrote views itself with a bare `fs::write`
/// loop, which made it a divergent expression of the db -> disk direction that
/// `crate::facade::Facade::projection` already declares it owns -- and the
/// consequence was not theoretical. A skip-when-unchanged guard was added
/// HERE, was correct, and reached nothing; `view_determinism.rs` drove it
/// directly and stayed green while every real verb churned the estate.
///
/// So it now BUILDS A WRITE SET AND COMMITS IT: one write mechanism, and the
/// tests that use this exercise the one the estate runs. Deleting it instead
/// would have left the concern with no test at all.
///
/// **The mtime skip is NOT here.** It lives in [`WriteSet::commit`], which is
/// where every production write already goes.
///
/// The returned `Vec<View>` is still every view the model implies, not the
/// subset written. Callers ask this function what the views ARE; what it had
/// to touch to get there is its own business.
pub fn write_all(
  project: &Project,
  canon: &Canon,
  ctx: &RenderContext<'_>,
) -> Result<Vec<View>, std::io::Error> {
  let views = render_all(project, canon, ctx);
  let mut set = WriteSet::new();
  for view in &views {
    set.add(view.path.clone(), view.content.clone());
  }
  // `WriteError` is flattened into `io::Error` rather than widening this
  // signature across six test files. The Display chain is preserved, so a
  // torn-rollback still says so in the message it carries.
  set.commit().map_err(std::io::Error::other)?.keep();
  Ok(views)
}

/// The skew check (AC-03.4): regenerate every view and name any that differs
/// from what is on disk. doctor runs it.
///
/// A hand-edited view is CAUGHT, never silently outvoted. The distinction
/// matters: `write_all` would overwrite the edit without a word, and the
/// person who made it would have no way to know their change was discarded.
///
/// **GIVEN A WAY TO ASK WHETHER A VIEW'S BYTES ARE THE STORE'S LAST RENDER OF
/// IT**: `last_render(path, sha256)`, the path project-relative (issue 0630). A
/// view on disk that is that render, byte for byte, is a write still landing,
/// and it is reported as store-stale rather than counted as a hand edit. A
/// caller with no record of what the store last rendered answers false, and
/// then every difference is counted.
///
/// **AND GIVEN WHICH VIEWS NO COMMIT CARRIES**: `own_render(path)`, the path
/// project-relative, is true for an aggregate view git does not track (ST0096,
/// AC-02.3; cc's meaning, 2026-11-20). Such a view is this clone's own render
/// of its store, as `intent/.cache/` is, and a fresh clone has none, so it is
/// shown when it is missing or differs from the render, with the verb that
/// renders it, and never counted: the commit gate refuses what a commit
/// carries, and a commit carries it neither way. A caller that knows of no such
/// view answers false, and then every view is one a commit carries.
///
/// **`format` IS THE CANON FORMAT THE CALLER READ `realised` IN** (ST1c2db93
/// 8a88), so the realisation set and the words that name its realiser come
/// from one read. The check does not read the format itself.
pub fn skew_against(
  project: &Project,
  canon: &Canon,
  ctx: &RenderContext<'_>,
  format: crate::canon_format::CanonFormat,
  realised: &crate::intentfiles::Realised,
  last_render: &dyn Fn(&str, &str) -> bool,
  own_render: &dyn Fn(&str) -> bool,
) -> Vec<Finding> {
  let words = crate::intentfiles::words(project, format);
  let realised_by = words.realiser();
  let earlier = EarlierRenders::new(project, canon, ctx);
  let mut findings = Vec::new();
  for view in render_all(project, canon, ctx) {
    let rel = project.relative(&view.path);
    let owner = undeclared_owner(project, &view.path, canon, realised);
    if own_render(&rel) {
      findings.extend(own_render_finding(&view, &rel, owner.as_ref()));
      continue;
    }
    let board_node = node_board_view(project, &view.path);
    let kind = view_kind(project, &view.path);
    // **A REGISTERED, UNMIGRATED BOARD IS NOT A GENERATED VIEW AND IS NEVER
    // COMPARED AGAINST ONE** (issue 0412). Its markdown stays hand-authored and
    // authoritative until `wb migrate` carries it, the projection writes nothing
    // over it, and so no sync could clear a skew reported against it: devbin's
    // commit gate was refused on exactly that, under a remedy that exits 0 and
    // leaves the file byte-identical. It is reported as what it is, ONCE per
    // node at its board, and as an advisory: a cutover not yet made is an estate
    // that is early rather than one that is broken.
    if let Some(Undeclared::Board(node)) = &owner {
      if view.path == project.wb_board_view(node) && view.path.exists() {
        // The node is in the remedy because the verb cannot run without it,
        // as hydrate's thread is (issue 0740's follow-up).
        findings.push(
          Finding::new(
            &rel,
            FindingClass::Advisory,
            format!(
              "`{node}` is registered and not migrated: this board and its inboxes are still hand-authored markdown, and nothing renders over them or compares them against the model"
            ),
          )
          .with_remedy(format!(
            "`intent wb migrate {node}` carries this board and its inboxes into the model, after which they are generated views"
          )),
        );
      }
      continue;
    }
    match std::fs::read_to_string(&view.path) {
      // **A VIEW NOTHING REALISES, KEPT ON DISK, IS NAMED** (issue 0707). It
      // matches the store, so it is no skew, but every clone's sync removes it
      // and every merge request carries that deletion until one commit on main
      // makes it. No id in the detail, so `doctor` lists a directory's worth
      // on one line.
      Ok(on_disk) if on_disk == view.content => {
        if let Some(Undeclared::Thread(_) | Undeclared::Issue { .. }) = &owner {
          findings.push(Finding::new(
            &rel,
            FindingClass::UnrealisedView,
            UNREALISED_VIEW_KEPT,
          ));
        }
      }
      // **TWO CAUSES, AND THE REMEDY THAT CLEARS THIS FINDING DEPENDS ON THE
      // THREAD** (issue `0283`). A hand edit is one; the other is the store
      // moving on after the view was last rendered -- until 0283's half B, a
      // change to a thread `.intentfiles` does not list left its views behind,
      // and that was reported as a hand edit to someone who made none. Half B
      // stops new ones forming; an estate can still carry one from before, and
      // no check here can tell it from a hand edit without the prior render,
      // so both causes are named. `sync --to-disk`
      // does not rewrite an unlisted thread's views (driven: extract written,
      // view unchanged, finding standing), so for one of those the verb named
      // is `st hydrate`, which does -- and which pins the thread, so it says
      // so.
      // **THE FOOTER QUESTION IS ASKED FIRST** (issue `0309`). A view that
      // differs only in the version its banner names was not edited and its
      // store did not move: an older Intent rendered it. Deciding this after
      // the skew arm would leave a label on a blocking finding, and with
      // `doctor` on the pre-commit gate (issue `0308`) that is a commit outage
      // in every estate on the day it upgrades. A view in an earlier canon
      // format's shape is the same case, one renderer further back (ST1c2db93
      // P22), and the same verb clears it.
      Ok(on_disk)
        if matches!(
          rendered_by_an_older_intent(kind, &on_disk, &view.content, earlier.of(&view.path)),
          Some(OlderRender::RendererOwnedText | OlderRender::EarlierCanonFormat)
        ) =>
      {
        // **THE VERB DEPENDS ON WHETHER THE VIEW IS REALISED** (by
        // `.intentfiles` in 3.4.0's format, by its record in an upgraded
        // project, ST0096 WP-01), the
        // question the skew arm below asks for the same reason. `sync --to-disk`
        // re-renders a realised view and leaves an unrealised one as it found
        // it, so naming it for every view sent the operator to a verb that
        // repaired nothing; `sync --apply` is the one that clears an
        // unrealised view, and it does so by removing it.
        //
        // **NO ID IN IT, so every view one verb clears in one directory reads
        // the same**, and `doctor -v` lists them on one line rather than one
        // line each (`finding::members_by_directory`).
        // An unrealised view's remedy says why no sync re-renders it before
        // the verb that clears it (WP-10's sentence, kept whole by issue 0740):
        // the reason is what tells the operator the removal loses nothing.
        let clears = match &owner {
          Some(Undeclared::Thread(_) | Undeclared::Issue { .. }) => format!(
            "{realised_by} does not realise it, so no sync re-renders it: `intent sync --apply` removes it, and the store keeps the record"
          ),
          Some(Undeclared::Board(_)) | None => "`intent sync --to-disk` re-renders it".to_string(),
        };
        findings.push(
          Finding::new(
            &rel,
            FindingClass::StaleRender,
            format!(
              "rendered by Intent v{} and this binary renders v{}",
              declared_version(&on_disk).unwrap_or("<none>"),
              declared_version(&view.content).unwrap_or("<none>"),
            ),
          )
          .with_remedy(clears),
        );
      }
      // **A BOARD AN OLDER INTENT WROTE IS STALE, NOT SKEWED** (issue 0532),
      // asked here for the footer question's reason: an estate whose boards
      // hold a multi-line item would otherwise be refused commits the day it
      // upgrades. Asked of a node's board and of no other view, so an
      // indentation change anywhere else still reads as the hand edit it may be.
      Ok(on_disk)
        if rendered_by_an_older_intent(kind, &on_disk, &view.content, earlier.of(&view.path))
          == Some(OlderRender::BoardBefore0532) =>
      {
        findings.push(
          Finding::new(
            &rel,
            FindingClass::StaleRender,
            format!(
              "rendered by an older Intent (v{}; this binary renders v{}): only the indentation of a multi-line item's continuation lines differs, and any text the renderer owns",
              declared_version(&on_disk).unwrap_or("<none>"),
              declared_version(&view.content).unwrap_or("<none>"),
            ),
          )
          .with_remedy(
            "the node's next board write re-renders it, and `intent sync --to-disk` re-renders every board at once",
          ),
        );
      }
      // **AN INBOX AN OLDER INTENT WROTE IS STALE, NOT SKEWED** (issue 0612),
      // for 0532's reason: the view stopped showing handled state when the
      // message moved to its sender's board, so every estate whose inboxes
      // hold a handled message would be refused commits the day it upgrades.
      // Asked of an inbox and of no other view, and only of the `(handled)`
      // marks and text the renderer owns.
      Ok(on_disk)
        if rendered_by_an_older_intent(kind, &on_disk, &view.content, earlier.of(&view.path))
          == Some(OlderRender::InboxBefore0612) =>
      {
        findings.push(
          Finding::new(
            &rel,
            FindingClass::StaleRender,
            format!(
              "rendered by an older Intent (v{}; this binary renders v{}): only the `(handled)` marks on its headings differ, which an inbox no longer shows, and any text the renderer owns",
              declared_version(&on_disk).unwrap_or("<none>"),
              declared_version(&view.content).unwrap_or("<none>"),
            ),
          )
          .with_remedy(
            "its sender's next board write re-renders it, and `intent sync --to-disk` re-renders every view at once",
          ),
        );
      }
      // **A HAND EDIT THE STORE CAN CARRY BACK IS NAMED WITH THE VERB THAT
      // KEEPS IT** (issue 0556). The arm below names only regeneration, which
      // discards the edit, and its finding is counted, so the next commit was
      // refused with discarding as the only way out named.
      // A formatter's rewrite is not asked: it changes the same sections, is
      // no author's edit, and the arm below names the formatter (issue 0378).
      Ok(on_disk)
        if !differs_as_a_formatter_would(&on_disk, &view.content)
          && cover_thread(project, canon, &view.path)
            .is_some_and(|thread| carriable_cover(thread, ctx, &on_disk)) =>
      {
        findings.push(
          Finding::new(
            &rel,
            FindingClass::ViewSkew,
            format!(
              "generated view differs from the model ({} bytes on disk, {} rendered, first difference at byte {}) in its Objective or Context, which a hand edit changes and the store carries back",
              on_disk.len(),
              view.content.len(),
              first_difference(&on_disk, &view.content),
            ),
          )
          .with_remedy(
            "`intent sync --to-store` carries the edit into the store and keeps it; `intent sync --to-disk` would regenerate the cover from the store and discard it",
          ),
        );
      }
      // **A VIEW THE STORE ITSELF LAST RENDERED IS A WRITE STILL LANDING, NOT A
      // HAND EDIT** (issue 0630). A write set lands one file at a time, a
      // board's `board.json` before its `wip.md`, and the file index records
      // what landed only once the whole set has, so between the renames a
      // peer's old view is still, byte for byte, the store's last render of it.
      // A view's row is its renderer's alone, because a scan never writes one,
      // so a hand edit matches no row and falls through, counted.
      Ok(on_disk) if last_render(&rel, &crate::model::sha256_hex(on_disk.as_bytes())) => {
        // **THE NODE IS IN THE REMEDY BECAUSE THE VERB CANNOT RUN WITHOUT IT**,
        // as hydrate's thread is (issue 0740 keeps this remedy as written):
        // `wb touch` writes one node's board.
        let remedy = match &board_node {
          Some(node) => format!(
            "`intent wb touch --node {node}` re-renders it, and `intent sync --to-disk` re-renders every view"
          ),
          None => "`intent sync --to-disk` re-renders it".to_string(),
        };
        findings.push(
          Finding::new(
            &rel,
            FindingClass::StoreStale,
            "generated view differs from the model and is, byte for byte, the store's last render of it: a write is still landing, or landed without its views",
          )
          .with_remedy(remedy),
        );
      }
      Ok(on_disk) => {
        // **THE SAME PREDICATE, NOT A SECOND READING OF THE MANIFEST.** This
        // arm additionally needs the id, because `st hydrate` is a thread's
        // verb; an undeclared ISSUE's stale view gets the generic remedy, since
        // there is no thread to pin.
        let unlisted = match &owner {
          Some(Undeclared::Thread(id)) => Some(id.stored()),
          Some(Undeclared::Issue { .. }) | Some(Undeclared::Board(_)) | None => None,
        };
        // **WHAT IS TRUE GOES IN THE DETAIL, WHAT TO DO IN THE REMEDY** (issue
        // 0740, on 0738's `Finding::with_remedy`): each arm below says a fact
        // about the view, which the detail carries, and a verb, which is the
        // finding's one remedy. No id in a remedy but hydrate's, which needs
        // the thread to run.
        let (fact, verb) = match (&unlisted, &owner) {
          // **THE FLAG IS IN THE REMEDY BECAUSE THE VERB NOW REFUSES WITHOUT
          // IT** (hv, 2026-09-12: silent deletion). `st hydrate` will not write
          // over a view whose bytes differ from the render -- which is this
          // finding's exact signature -- so a remedy naming the bare verb would
          // send the operator to a refusal. **And the refusal is right**: this
          // finding's own paragraph says the difference has two causes and
          // nothing here can tell them apart, so the remedy names the discard
          // it performs rather than implying a regeneration that loses nothing.
          (Some(id), _) => (
            String::new(),
            format!(
              "`intent st hydrate {id} --overwrite` regenerates it from the store and {}",
              words.hydrate_sets(id)
            ),
          ),
          // **AN UNDECLARED ISSUE'S VIEW HAS NO VERB THAT REWRITES IT** (issue
          // 0412). `sync --to-disk` skips it because nothing realises it (the
          // manifest in 3.4.0's format, its record once upgraded), and `organize --apply` refuses to remove it because it
          // cannot tell a stale render from a hand edit -- so the remedy this
          // arm used to name exited 0 and left the finding standing. The two
          // routes that DO clear it are removing the file or declaring it.
          (None, Some(Undeclared::Issue { number, status })) => match format {
            crate::canon_format::CanonFormat::V3 => (
              format!(
                "; issue {} is not declared in {manifest} (its key is `{}`), so no sync rewrites this file and `intent organize --apply` will not remove it",
                number.shown(),
                crate::intentfiles::declared_key(
                  crate::intentfiles::Sigil::Issue,
                  &number.stored()
                ),
                manifest = realised_by
              ),
              format!(
                "if nobody edited it, delete it; to have it regenerated from the store instead, add the issue's key to {realised_by} and run `intent organize --apply`, which rewrites it"
              ),
            ),
            // **IN AN UPGRADED PROJECT THE RECORD SAYS, AND NO VERB REALISES
            // ONE ISSUE** (cc's meaning, ST0096 WP-01). Closing an issue
            // unrealises it, and an open one is unrealised only by a choice:
            // a 3.4.0 manifest that left it out, folded by the upgrade, or a
            // dehydrate. Either way the one remedy is the delete; reopening
            // is a status change, and `organize --default --force` resets
            // every record's choice, so neither is named for one file.
            //
            // The status is the record's own, carried by the owner from where
            // it was found (the ST0095 close critic's W1).
            crate::canon_format::CanonFormat::V4 => {
              let why = match status {
                crate::model::IssueStatus::Closed => "is closed, so its record does not realise it",
                crate::model::IssueStatus::Open => "is open, but its record does not realise it",
              };
              (
                format!(
                  "; issue {} {why}, and no sync rewrites this file",
                  number.shown()
                ),
                "if nobody edited it, delete it: the store keeps the issue in full".to_string(),
              )
            }
          },
          _ => (
            String::new(),
            "`intent sync --to-disk` regenerates it from the store".to_string(),
          ),
        };
        // Issue 0378: a formatter's rewrite read as a hand edit, with nothing
        // naming the second writer. The shape is a fact; the cure is a verb.
        let formatter = differs_as_a_formatter_would(&on_disk, &view.content);
        findings.push(
          Finding::new(
            &rel,
            FindingClass::ViewSkew,
            format!(
              "generated view differs from the model ({} bytes on disk, {} rendered, first difference at byte {}): either it was edited by hand, or the store changed after it was last rendered{}{fact}{}",
              on_disk.len(),
              view.content.len(),
              first_difference(&on_disk, &view.content),
              if unlisted.is_some() {
                " (before v3.0.1, a change to a thread `.intentfiles` does not list left its views behind)"
              } else {
                ""
              },
              if formatter {
                "; the difference is one a formatter makes (a collapsed blank-line run, or `*x*` become `_x_`)"
              } else {
                ""
              }
            ),
          )
          .with_remedy(format!(
            "{verb}, DISCARDING a hand edit if there is one; to keep an edit, make the change through the CLI so it lands in the model{}",
            if formatter {
              ". A formatter is the likely second writer: `intent claude upgrade --apply` adds the generated views to `.prettierignore`"
            } else {
              ""
            }
          )),
        );
      }
      // **ABSENT IS SILENCE ONLY WHERE THE MANIFEST SAYS THE ARTEFACT IS NOT
      // REALISED, and that silence is bounded rather than blanket.** Under
      // `.intentfiles` a dehydrated thread's views are legitimately gone -- that
      // is the feature -- so reporting their absence made `doctor` unhealthy for
      // every dehydrated thread in the estate: 234 findings at rc=1 on a healthy
      // tree, every one instructing the operator to regenerate a file the design
      // says should not exist, and the remedy it printed would have been answered
      // by `organize` re-hydrating nothing.
      //
      // **A view absent for a DECLARED artefact is still a real finding.** That
      // is a genuine loss, and a blanket `Err(_) => {}` would have traded 234
      // false findings for one silent real one -- which is the trade this arm
      // exists to refuse. `Realised::declares` is fail-open, so a missing or
      // unreadable manifest keeps every view in scope and this check keeps its
      // old behaviour exactly.
      //
      // The argument was already written down one file over, at
      // `doctor::attachment_drift`, and applied to attachments and not to views
      // -- a prediction of this exact defect by the author of the sibling path.
      // The two paths now answer the same question the same way.
      Err(_) => {
        if owner.is_none() {
          findings.push(
            Finding::new(&rel, FindingClass::ViewSkew, "generated view is missing")
              .with_remedy("`intent sync --to-disk` regenerates it from the store"),
          );
        }
      }
    }
  }
  findings
}

/// What doctor says of a view that a project's record no longer realises and
/// that is still on disk, byte for byte its render (issue 0707). No id in it,
/// so `doctor` lists a directory's worth on one line.
const UNREALISED_VIEW_KEPT: &str = "its record is not realised, eg it is closed, so every clone's `intent sync --apply` removes the view and the store keeps the record";

/// What [`skew_against`] says of a view no commit carries (ST0096, AC-02.3):
/// shown when it is not this clone's current render, and never counted.
///
/// **THE OWNER DECIDES THE VERB**, as it does for a view a commit carries: a
/// view the project realises is rendered by `intent sync --to-disk`, a kept
/// view of a record it does not realise is removed by `intent sync --apply`,
/// and an absent one of those is the design working. No id in a detail, so a
/// directory's worth reads the same.
fn own_render_finding(view: &View, rel: &str, owner: Option<&Undeclared>) -> Option<Finding> {
  let realised = owner.is_none();
  // The detail says what is true of the view and the remedy what clears it
  // (issue 0740, on 0738's `Finding::with_remedy`).
  let stale = |detail: String, remedy: &str| {
    Some(Finding::new(rel, FindingClass::AggregateViewStale, detail).with_remedy(remedy))
  };
  match std::fs::read_to_string(&view.path) {
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => realised.then(|| {
      Finding::new(
        rel,
        FindingClass::AggregateViewStale,
        "missing: this clone has not rendered it from its store",
      )
      .with_remedy("`intent sync --to-disk` renders it")
    }),
    Err(e) => stale(
      format!(
        "could not be read ({e}), so whether it is this clone's current render is not known"
      ),
      "`intent sync --to-disk` renders it again",
    ),
    Ok(on_disk) if on_disk == view.content => (!realised)
      .then(|| Finding::new(rel, FindingClass::UnrealisedView, UNREALISED_VIEW_KEPT)),
    Ok(_) if realised => stale(
      "differs from what the store renders, so this clone's render is behind its store".to_string(),
      "`intent sync --to-disk` re-renders it",
    ),
    Ok(_) => stale(
      "differs from what the store renders, for a record the project does not realise, so no sync re-renders or removes it"
        .to_string(),
      "delete it: git does not carry it, so deleting it loses nothing the store holds",
    ),
  }
}

// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
  /// Issue 0378: the formatter hint answers for the two rewrites and nothing
  /// else.
  #[test]
  fn a_formatter_shaped_difference_is_told_from_an_edit() {
    use super::differs_as_a_formatter_would as formatter;
    assert!(
      formatter("a\n\nb\n", "a\n\n\nb\n"),
      "a collapsed blank-line run"
    );
    assert!(
      formatter("keep _this_\n", "keep *this*\n"),
      "emphasis rewritten"
    );
    assert!(
      !formatter("keep this\n", "keep *this*\n"),
      "removed emphasis is an edit"
    );
    assert!(
      !formatter("a\n\nb\n", "a\n\nb\n"),
      "identical texts are not skew at all"
    );
    assert!(
      !formatter("__bold__\n", "**bold**\n"),
      "strong emphasis is not the rewrite asked about"
    );
  }

  /// **`open_run` MARKS THE SEAM `index_order` ALREADY SORTS TO**, so the two
  /// cannot disagree about where the open threads stop.
  ///
  /// Driven over the WHOLE status enum rather than over WIP and Completed:
  /// `is_closed` covers Completed AND Cancelled, and Triage / NotStarted / Hold
  /// are all open -- a test naming two of the six would pass while treating
  /// four of them as unexamined, and would go stale by being right.
  #[test]
  fn the_open_run_ends_exactly_where_the_closed_threads_begin() {
    let threads: Vec<Thread> = crate::model::ThreadStatus::ALL
      .iter()
      .enumerate()
      .map(|(i, &status)| {
        // The WIRE spelling, taken from the type rather than typed out -- the
        // serde name is the one `thread()` parses, and hand-copying six of them
        // is how a fixture starts disagreeing with the model it fixtures.
        let spelling = serde_json::to_value(status).expect("a status serialises");
        let n = u32::try_from(i + 1).expect("a fixture index fits");
        thread(
          &crate::id::ThreadId::from_ordinal(n)
            .expect("an ordinal that fits")
            .stored(),
          spelling.as_str().expect("a status is a JSON string"),
        )
      })
      .collect();
    let ordered = index_order(&threads);
    let open = open_run(&ordered);

    assert!(
      ordered[..open].iter().all(|t| !t.status.is_closed()),
      "a closed thread sits above the seam"
    );
    assert!(
      ordered[open..].iter().all(|t| t.status.is_closed()),
      "an open thread sits below the seam"
    );
    assert_eq!(
      open,
      threads.iter().filter(|t| !t.status.is_closed()).count(),
      "the seam does not account for every open thread"
    );
  }

  /// **`/issues` ORDERS AND DRAWS ITS SEAM AS `/threads` DOES** (hv,
  /// 2026-09-14): open issues newest first, then closed issues newest first,
  /// and the open run ends at the first closed one. The statuses interleave by
  /// number, so number order and collection order differ at every position and
  /// the old order cannot pass.
  #[test]
  fn issues_list_open_newest_first_then_closed_newest_first() {
    let issues: Vec<Issue> = [
      (1, "open"),
      (2, "closed"),
      (3, "open"),
      (4, "closed"),
      (5, "open"),
      (6, "closed"),
    ]
    .iter()
    .map(|(number, status)| {
      serde_json::from_value(serde_json::json!({
        "schema": crate::model::ISSUE_SCHEMA,
        "id": crate::id::IssueId::from_ordinal(*number).expect("an ordinal that fits").stored(),
        "slug": format!("issue-{number}"),
        "title": format!("issue {number}"),
        "status": status,
        "created": "2026-09-14",
      }))
      .expect("issue fixture")
    })
    .collect();

    let ordered = issue_index_order(&issues);
    assert_eq!(
      ordered
        .iter()
        .map(|i| i.number.stored())
        .collect::<Vec<_>>(),
      ["0005", "0003", "0001", "0006", "0004", "0002"],
      "the collection is not open newest first, then closed newest first"
    );
    assert_eq!(
      issue_open_run(&ordered),
      3,
      "the seam is not where the closed issues begin"
    );
  }

  use super::*;
  use crate::model::{THREAD_SCHEMA, ThreadStatus, WpStatus};

  /// The wire spelling is kebab-case (`#[serde(rename_all)]`), so these are the
  /// status values as the thread canon carries them.
  fn thread(id: &str, status: &str) -> Thread {
    serde_json::from_value(serde_json::json!({
      "schema": THREAD_SCHEMA,
      "id": id,
      "title": format!("{id} title"),
      "status": status,
      "created": "2026-08-18",
    }))
    .expect("thread fixture")
  }

  fn with_wp(id: &str, status: &str, wp_status: &str) -> Thread {
    serde_json::from_value(serde_json::json!({
      "schema": THREAD_SCHEMA,
      "id": id,
      "title": format!("{id} title"),
      "status": status,
      "created": "2026-08-18",
      "wps": [{ "id": "01", "title": "the work package", "status": wp_status }],
    }))
    .expect("thread-with-wp fixture")
  }

  fn ctx() -> RenderContext<'static> {
    RenderContext {
      version: "3.0.0-test",
      todo_watermark: None,
      devbin: false,
      canon_format: crate::canon_format::CanonFormat::V3,
    }
  }

  /// A rendered view cut at each `## ` heading: the text before the first, then
  /// each section with its heading, in order.
  fn sections(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![(String::new(), String::new())];
    for line in text.split_inclusive('\n') {
      if let Some(heading) = line.strip_prefix("## ") {
        out.push((heading.trim_end().to_string(), String::new()));
      }
      if let Some(last) = out.last_mut() {
        last.1.push_str(line);
      }
    }
    out
  }

  /// ST0096 WP-05 (AC-05.3): in the release's format a cover differs from
  /// 3.4.0's by its two generated sections alone, each replaced by its pointer;
  /// every other byte, the authored ones and the frame, is the same.
  // ST0096 AT-05.4: the arm below.
  #[test]
  fn the_cover_changes_only_by_its_two_sections_in_the_releases_format() {
    let t = with_wp("ST0075", "wip", "not-started");
    let ordinal = info(&t, &ctx());
    let release = info(
      &t,
      &RenderContext {
        canon_format: crate::canon_format::CanonFormat::V4,
        ..ctx()
      },
    );

    // The trailing banner sits inside the last section's chunk, so it is cut
    // off first and kept as it is: it is the frame, not a section.
    let cut = ordinal
      .rfind(BANNER_MARKER)
      .map(|at| at + "\n\n".len())
      .expect("a rendered cover ends with its banner");
    let (body, banner) = ordinal.split_at(cut);
    let ordinal_sections = sections(body);
    let table = ordinal_sections
      .iter()
      .find(|(h, _)| h == "Work Packages")
      .expect("3.4.0's cover renders the work package table");
    for wp in &t.wps {
      assert!(
        table.1.contains(&wp.title),
        "3.4.0's table does not list {}",
        wp.title
      );
    }

    let st = t.id.shown();
    let expected: String = ordinal_sections
      .iter()
      .map(|(heading, text)| match heading.as_str() {
        "Work Packages" => work_packages_pointer(&st),
        "Acceptance" => acceptance_pointer(&st),
        _ => text.clone(),
      })
      .collect();
    let expected = expected + banner;
    assert_eq!(
      release, expected,
      "the release's cover differs from 3.4.0's by more than its two sections"
    );
  }

  /// hv, 2026-09-25: a view's footer names the major alone, so a patch or a
  /// minor release rewrites no view for its version.
  #[test]
  fn a_views_footer_names_the_major_alone() {
    let t = thread("ST0075", "wip");
    let at_patch = info(
      &t,
      &RenderContext {
        version: "3.2.1",
        todo_watermark: None,
        devbin: false,
        canon_format: crate::canon_format::CanonFormat::V3,
      },
    );
    let at_minor = info(
      &t,
      &RenderContext {
        version: "3.3.0",
        todo_watermark: None,
        devbin: false,
        canon_format: crate::canon_format::CanonFormat::V3,
      },
    );
    assert!(
      at_patch.contains("\n_Generated by Intent v3 from "),
      "{at_patch}"
    );
    assert_eq!(at_patch, at_minor);
  }

  /// **ISSUE 0399: A THREAD'S FILE IS READ FROM THE MODEL, AND ABSENCE IS SAID.**
  /// A generated view reads as it renders, an attachment as the store holds it,
  /// an opaque one says so, and a file the thread does not carry is absent.
  #[test]
  fn a_threads_file_is_read_from_the_model_and_absence_is_said() {
    let mut t = thread("ST0075", "wip");
    t.attachments
      .push(crate::model::Attachment::new("design.md", "# the design"));
    t.attachments.push(crate::model::Attachment::opaque(
      "diagram.png",
      vec![0u8, 1, 2],
    ));
    let c = ctx();
    assert_eq!(
      read_thread_file(&t, "info.md", &c),
      ThreadFileRead::Text(info(&t, &c))
    );
    assert_eq!(
      read_thread_file(&t, "acceptance.md", &c),
      ThreadFileRead::Text(acceptance(&t, &c))
    );
    assert_eq!(
      read_thread_file(&t, "design.md", &c),
      ThreadFileRead::Text("# the design".to_string())
    );
    assert_eq!(
      read_thread_file(&t, "diagram.png", &c),
      ThreadFileRead::Opaque
    );
    assert_eq!(read_thread_file(&t, "impl.md", &c), ThreadFileRead::Absent);
  }

  /// A board as the store hands it over: a live item of four kinds, one
  /// archived item, TODO left empty, a message it sent and its mark on the
  /// message [`vc_sent`] sent it.
  fn board() -> crate::model::Board {
    let item = |kind: &str, seq: u32, text: &str, state: &str| {
      serde_json::json!({
        "node": "cc", "kind": kind, "seq": seq, "text": text, "state": state,
        "recorded_at": "2026-09-12T20:30:00.000Z",
      })
    };
    serde_json::from_value(serde_json::json!({
      "schema": crate::model::BOARD_SCHEMA,
      "node": {
        "moniker": "cc", "name": "Control Claude", "role": "control",
        "heartbeat_at": "2026-09-12T20:30:12.345Z", "status": "active",
        "focus": "the \"counted\" body is the sent body",
        "claims": ["ST0069/14"], "recorded_at": "2026-09-12T20:00:00.000Z",
      },
      "items": [
        item("decision", 1, "the decision", "live"),
        item("hold", 1, "held until the pair is rebuilt", "live"),
        item("doing", 1, "the renderers", "live"),
        item("doing", 2, "the retired line", "archived"),
        item("watchout", 1, "the watch-out", "live"),
      ],
      "sent": [{
        "id": "01K5Z0000000000000000000CC", "recipient": "vc", "body": "the reply",
        "fyi": false, "recorded_at": "2026-09-12T19:10:00.000Z",
      }],
      "handled": [{
        "id": "01K5Z0000000000000000000V1", "sender": "vc",
        "handled_at": "2026-09-12T19:20:00.000Z",
      }],
    }))
    .expect("board fixture")
  }

  /// What vc's board carries as sent: the order to cc, which [`board`] has
  /// marked handled, and one message to ic.
  fn vc_sent() -> Vec<crate::model::WbSent> {
    serde_json::from_value(serde_json::json!([
      {
        "id": "01K5Z0000000000000000000V1", "recipient": "cc", "body": "the order",
        "fyi": false, "recorded_at": "2026-09-12T19:02:38.616Z",
      },
      {
        "id": "01K5Z0000000000000000000V2", "recipient": "ic", "body": "not this pair",
        "fyi": true, "recorded_at": "2026-09-12T19:03:00.000Z",
      },
    ]))
    .expect("sent fixture")
  }

  #[test]
  fn a_board_renders_five_sections_in_protocol_order_with_live_items_only() {
    let b = board();
    let out = wb_board(&b, &ctx());
    assert_eq!(
      out,
      wb_board(&b, &ctx()),
      "two renders of one board are one set of bytes"
    );
    let at = |needle: &str| {
      out
        .find(needle)
        .unwrap_or_else(|| panic!("`{needle}` is missing from:\n{out}"))
    };
    let order = [
      at("## DOING"),
      at("## TODO"),
      at("## Holds"),
      at("## Watch-outs"),
      at("## Decisions"),
    ];
    assert!(
      order.windows(2).all(|w| w[0] < w[1]),
      "protocol order:\n{out}"
    );
    assert!(
      out.contains("- held until the pair is rebuilt\n"),
      "the hold is carried"
    );
    assert!(
      out.contains("## TODO\n\n_(none)_\n"),
      "an empty section says so"
    );
    assert!(
      !out.contains("the retired line"),
      "an archived item does not render"
    );
    assert!(
      out.contains("heartbeat_at: 2026-09-12 20:30Z\n")
        && out.contains("focus: \"the \"counted\" body is the sent body\"\n"),
      "minute stamps, and a quote inside focus is literal:\n{out}"
    );
  }

  #[test]
  fn an_inbox_renders_only_its_own_pair_and_never_its_handled_state() {
    // Issue 0612: the view is the sender's, so the mark cc's board holds on
    // the order shows nowhere in it.
    let sent = vc_sent();
    assert_eq!(
      board().handled[0].id,
      sent[0].id,
      "precondition: cc handled it"
    );
    let out = wb_inbox("vc", "cc", &sent, &ctx());
    assert_eq!(out, wb_inbox("vc", "cc", &sent, &ctx()));
    assert!(
      out.starts_with("# inbox: vc -> cc\n\n## (2026-09-12 19:02Z)\n\nthe order\n"),
      "{out}"
    );
    assert!(
      !out.contains("not this pair"),
      "a message to another recipient is another file"
    );
    let empty = wb_inbox("vc", "dc", &sent, &ctx());
    assert!(
      empty.starts_with("# inbox: vc -> dc\n\n_(empty)_\n"),
      "{empty}"
    );
  }

  #[test]
  fn a_carried_entry_shows_the_stamp_it_was_written_with_as_claimed_text() {
    // Issue 0382: a carried entry rendered only the carry's recorded_at, so a migrated inbox lost its order.
    let mut sent = vc_sent();
    sent[0].authored_at = Some("2026-09-12 08:59Z".to_string());
    let out = wb_inbox("vc", "cc", &sent, &ctx());
    assert!(
      out.starts_with(
        "# inbox: vc -> cc\n\n## (2026-09-12 19:02Z) claimed 2026-09-12 08:59Z\n\nthe order\n"
      ),
      "{out}"
    );
  }

  #[test]
  fn an_edited_item_and_an_edited_message_say_so_and_show_only_the_new_text() {
    // Issue 0525: the mark is an edit's one trace on a board, and it names no
    // old text. It sits at the end of a heading, and at the end of an item's
    // first line.
    let mut b = board();
    b.items[0].edited_at = Some("2026-09-23T10:00:00.000Z".to_string());
    let mut sent = vc_sent();
    sent[0].edited_at = Some("2026-09-23T10:00:01.000Z".to_string());
    let board_view = wb_board(&b, &ctx());
    assert!(
      board_view.contains("- the decision (edited)\n"),
      "{board_view}"
    );
    assert!(
      board_view.contains("- the watch-out\n"),
      "an item never edited carries no mark: {board_view}"
    );
    let inbox = wb_inbox("vc", "cc", &sent, &ctx());
    assert!(
      inbox.starts_with("# inbox: vc -> cc\n\n## (2026-09-12 19:02Z) (edited)\n\nthe order\n"),
      "{inbox}"
    );
  }

  #[test]
  fn the_mark_on_a_multi_line_item_ends_its_first_line_and_leaves_a_closing_fence_alone() {
    // ic's review of 0525: after the last line, `(edited)` turned a closing
    // fence into text and every section below the item read as code.
    let mut b = board();
    b.items[0].text = "run this:\n```\ngit log -1\n```".to_string();
    b.items[0].edited_at = Some("2026-09-23T10:00:00.000Z".to_string());
    let board_view = wb_board(&b, &ctx());
    assert!(
      board_view.contains("- run this: (edited)\n  ```\n  git log -1\n  ```\n"),
      "{board_view}"
    );
  }

  /// One live doing item for each shape an item's text can take (issue 0532),
  /// every other one edited, so the `(edited)` mark rides the arms too.
  fn board_with_every_item_shape() -> crate::model::Board {
    let shapes = [
      "one line",
      "two steps:\n- first\n- second",
      "run this:\n```\ngit log -1\n```",
      "a paragraph\n\nand another after a blank line",
      "a line\n   \nwith a whitespace-only line in it",
      "a line\n  that was already indented",
      "carriage returns\r\nend these lines\r\n",
      "a trailing newline\n",
    ];
    let mut b = board();
    let template = b.items[2].clone();
    for (n, text) in shapes.iter().enumerate() {
      let mut item = template.clone();
      item.seq = 10 + n as u32;
      item.text = (*text).to_string();
      item.edited_at = (n % 2 == 1).then(|| "2026-09-23T10:00:00.000Z".to_string());
      b.items.push(item);
    }
    b
  }

  #[test]
  fn an_items_continuation_lines_stay_inside_it() {
    // Issue 0532: at column 0 a continuation line left its list item, so a
    // sub-bullet read as a sibling and a fence swallowed the rest of the board.
    assert_eq!(item_lines("one line", ITEM_INDENT), "one line");
    assert_eq!(
      item_lines("two steps:\n- first\n- second", ITEM_INDENT),
      "two steps:\n  - first\n  - second"
    );
    assert_eq!(
      item_lines("run this:\n```\ngit log -1\n```", ITEM_INDENT),
      "run this:\n  ```\n  git log -1\n  ```"
    );
    assert_eq!(
      item_lines("a paragraph\n\nand another", ITEM_INDENT),
      "a paragraph\n\n  and another",
      "an empty line stays empty, leaving no trailing whitespace for a formatter"
    );
    assert_eq!(
      item_lines("a trailing newline\n", ITEM_INDENT),
      "a trailing newline\n"
    );
    let view = wb_board(&board(), &ctx());
    assert!(
      view.contains("- the renderers\n") && view.contains("- held until the pair is rebuilt\n"),
      "a one-line item renders as it always did: {view}"
    );
  }

  #[test]
  fn board_lines_outside_an_item_start_at_column_0() {
    // vc's rider on 0532: `board_before_0532` is exact only while the render
    // indents nothing but an item's continuation lines. So: every section,
    // every header field, an empty section and the footer, with one-line items
    // only -- any indented line here is one indented outside an item.
    let mut peer = board();
    peer.node.session_id = Some("0f3c9a1e-5b2d-4c1e-9d7a-2e8f6b4a1c3d".to_string());
    let mut hv = peer.clone();
    hv.node.moniker = crate::model::HYPERVISOR.to_string();
    let mut directive = hv.items[0].clone();
    directive.kind = crate::model::WbItemKind::Directive;
    directive.text = "the standing directive".to_string();
    hv.items.push(directive);
    for b in [&peer, &hv] {
      let out = wb_board(b, &ctx());
      assert!(
        out.contains(EMPTY_ITEMS)
          && out.contains(BANNER_MARKER)
          && out.contains("session_id: 0f3c"),
        "the fixture must render an empty section, the footer and every header field: {out}"
      );
      let indented: Vec<&str> = out.lines().filter(|l| l.starts_with([' ', '\t'])).collect();
      assert!(
        indented.is_empty(),
        "a line outside an item's continuation is indented: {indented:?}\n{out}"
      );
    }
    assert!(
      wb_board(&hv, &ctx()).contains("## Standing directives\n\n- the standing directive\n"),
      "hv's board carries the one section no other board does"
    );
  }

  #[test]
  fn the_shape_before_0532_is_what_the_older_renderer_wrote() {
    // The doctor arm rests on this: taking the indent back off a render gives
    // the older render of the same board byte for byte, for every shape an
    // item's text takes, `(edited)` mark included. The older render is the
    // one-line formula every item was written with before 0532.
    let b = board_with_every_item_shape();
    let now = wb_board(&b, &ctx());
    let mut older = now.clone();
    for item in b
      .items
      .iter()
      .filter(|i| i.state == crate::model::WbItemState::Live)
    {
      let text = edited_item_text(&item.text, item.edited_at.as_ref());
      older = older.replacen(
        &format!("- {}\n", item_lines(&text, ITEM_INDENT)),
        &format!("- {text}\n"),
        1,
      );
    }
    assert_ne!(
      older, now,
      "the fixture must hold a multi-line item, or this proves nothing"
    );
    assert_eq!(board_before_0532(&now), older);
  }

  #[test]
  fn a_board_the_older_renderer_wrote_is_excused_and_nothing_else_is() {
    let b = board_with_every_item_shape();
    let now = wb_board(&b, &ctx());
    let older = board_before_0532(&now);
    assert!(
      board_rendered_before_0532(&older, &now),
      "the older render is a stale render"
    );
    let older_footer = board_before_0532(&wb_board(
      &b,
      &RenderContext {
        version: "2.9.9-test",
        todo_watermark: None,
        devbin: false,
        canon_format: crate::canon_format::CanonFormat::V3,
      },
    ));
    assert!(
      board_rendered_before_0532(&older_footer, &now),
      "and so is the older render under an older footer"
    );
    assert!(
      !board_rendered_before_0532(&older.replacen("git log -1", "git log -2", 1), &now),
      "a hand edit in an older-shaped board still differs"
    );
    assert!(
      !board_rendered_before_0532(&now.replacen("\n  - first", "\n   - first", 1), &now),
      "an indentation that is neither shape still differs"
    );
    let one_line = wb_board(&board(), &ctx());
    assert!(
      !board_rendered_before_0532(&one_line, &one_line),
      "a board holding no multi-line item has no older shape"
    );
  }

  /// Issue 0539: doctor, a write and organize's gate ask one question, and
  /// the 0532 shape answers it only for a view its caller says is a board.
  #[test]
  fn the_one_older_render_question_excuses_the_0532_shape_on_a_board_and_nowhere_else() {
    let b = board_with_every_item_shape();
    let now = wb_board(&b, &ctx());
    let older = board_before_0532(&now);
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Board, &older, &now, &[]),
      Some(OlderRender::BoardBefore0532),
      "a node's board in the older shape"
    );
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Other, &older, &now, &[]),
      None,
      "the same bytes in any other view are an edit"
    );
    let older_footer = wb_board(
      &b,
      &RenderContext {
        version: "2.9.9-test",
        todo_watermark: None,
        devbin: false,
        canon_format: crate::canon_format::CanonFormat::V3,
      },
    );
    for kind in [ViewKind::Board, ViewKind::Inbox, ViewKind::Other] {
      assert_eq!(
        rendered_by_an_older_intent(kind, &older_footer, &now, &[]),
        Some(OlderRender::RendererOwnedText),
        "text the renderer owns is excused in every view, {kind:?}"
      );
    }
    assert_eq!(
      rendered_by_an_older_intent(
        ViewKind::Board,
        &older.replacen("git log -1", "git log -2", 1),
        &now,
        &[]
      ),
      None,
      "a hand edit in an older-shaped board is not an older render"
    );
  }

  /// Issue 0612: an inbox an Intent before 0612 wrote carries `(handled)` at
  /// the end of a heading, and the one older-render question excuses exactly
  /// that, on an inbox and nowhere else.
  #[test]
  fn the_one_older_render_question_excuses_the_0612_marks_on_an_inbox_and_nowhere_else() {
    let mut sent = vc_sent();
    sent[0].edited_at = Some("2026-09-23T10:00:01.000Z".to_string());
    let heading = "## (2026-09-12 19:02Z) (edited)";
    let marked = "## (2026-09-12 19:02Z) (handled) (edited)";
    let now = wb_inbox("vc", "cc", &sent, &ctx());
    let older = now.replacen(heading, marked, 1);
    assert_ne!(
      older, now,
      "precondition: the older render carries the mark"
    );
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Inbox, &older, &now, &[]),
      Some(OlderRender::InboxBefore0612),
      "an inbox carrying the marks an older Intent wrote"
    );
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Board, &older, &now, &[]),
      None,
      "the same bytes in a board view are an edit"
    );
    let older_footer = wb_inbox(
      "vc",
      "cc",
      &sent,
      &RenderContext {
        version: "3.2.4-test",
        todo_watermark: None,
        devbin: false,
        canon_format: crate::canon_format::CanonFormat::V3,
      },
    )
    .replacen(heading, marked, 1);
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Inbox, &older_footer, &now, &[]),
      Some(OlderRender::InboxBefore0612),
      "and under an older footer"
    );
    assert_eq!(
      rendered_by_an_older_intent(
        ViewKind::Inbox,
        &older.replacen("the order", "the 0rder", 1),
        &now,
        &[]
      ),
      None,
      "a hand edit in an older-shaped inbox still differs"
    );
    assert_eq!(
      rendered_by_an_older_intent(
        ViewKind::Inbox,
        &now.replacen("\nthe order\n", "\nthe order (handled)\n", 1),
        &now,
        &[]
      ),
      None,
      "a mark anywhere but the end of a heading is an edit"
    );
  }

  /// ST1c2db93 P22: the one older-render question takes a view's render in
  /// each earlier canon format, so a cover the old renderer wrote is an older
  /// render at every door, and a hand edit in it is still an edit.
  #[test]
  fn the_one_older_render_question_excuses_an_earlier_canon_formats_render_and_nothing_wider() {
    let t = with_wp("ST0075", "wip", "not-started");
    let release = RenderContext {
      canon_format: crate::canon_format::CanonFormat::CURRENT,
      ..ctx()
    };
    let now = info(&t, &release);
    let then: Vec<String> = crate::canon_format::CanonFormat::EARLIER
      .iter()
      .map(|&canon_format| {
        info(
          &t,
          &RenderContext {
            canon_format,
            ..ctx()
          },
        )
      })
      .collect();
    let older = then.first().expect("an earlier canon format").clone();
    assert_ne!(
      older, now,
      "precondition: the formats render the cover apart"
    );
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Other, &older, &now, &then),
      Some(OlderRender::EarlierCanonFormat),
      "the cover an earlier format renders"
    );
    assert_eq!(
      rendered_by_an_older_intent(ViewKind::Other, &older, &now, &[]),
      None,
      "without the earlier render, the same bytes read as an edit"
    );
    assert_eq!(
      rendered_by_an_older_intent(
        ViewKind::Other,
        &older.replacen("the work package", "the work packages", 1),
        &now,
        &then
      ),
      None,
      "a hand edit in an earlier format's cover is still an edit"
    );
  }

  fn ctx_at(mark: &'static str) -> RenderContext<'static> {
    RenderContext {
      version: "3.0.0-test",
      todo_watermark: Some(mark.to_string()),
      devbin: false,
      canon_format: crate::canon_format::CanonFormat::V3,
    }
  }

  /// A completed thread carrying a completion date.
  fn done_on(id: &str, completed: &str) -> Thread {
    serde_json::from_value(serde_json::json!({
      "schema": THREAD_SCHEMA,
      "id": id,
      "title": format!("{id} title"),
      "status": "completed",
      "created": "2026-08-18",
      "completed": completed,
    }))
    .expect("completed-thread fixture")
  }

  /// **The heading is `## DONE:<T>`, verbatim v2, and hv asked for it by
  /// shape** (2026-08-26). It is asserted here rather than left to a reader,
  /// because the previous spelling -- `## DONE (completed at or after <T>)` --
  /// was also perfectly descriptive and was still the wrong answer.
  #[test]
  fn the_done_heading_carries_the_watermark_in_v2s_shape() {
    let threads = vec![done_on("ST0001", "2026-08-26")];

    let flushed = todo(&threads, &ctx_at("2026-08-26T21:40:25Z"));
    assert!(
      flushed.contains("## DONE:2026-08-26T21:40:25Z\n"),
      "the cutoff instant belongs in the heading, colon-joined and alone on the line:\n{flushed}"
    );

    // **The control, and it is the arm that says the line is not a constant.**
    // Never flushed means there is no cutoff, so there is none to print -- and
    // a build that always appended something would pass the assertion above.
    let never = todo(&threads, &ctx());
    assert!(
      never.contains("## DONE\n"),
      "with no flush recorded the heading carries no cutoff:\n{never}"
    );
  }

  /// **A completion is widened to MIDNIGHT before it meets the watermark, and
  /// the case that proves it is a watermark AT midnight.**
  ///
  /// Every other case comes out right by accident: a bare `2026-08-26` already
  /// sorts below `2026-08-26T21:40:25Z` because the shorter string loses at the
  /// first differing position, so dropping the widening changes nothing an
  /// ordinary flush can see. **At exactly `T00:00:00Z` the accident inverts** --
  /// the raw compare excludes the very day the watermark names. That is v2's
  /// zero-flush baseline (`read_done_watermark` defaults to the start of
  /// today), so it is a real value and not a contrived one.
  #[test]
  fn a_completion_on_the_watermarks_own_day_is_widened_to_midnight() {
    let threads = vec![
      done_on("ST0001", "2026-08-26"),
      done_on("ST0002", "2026-08-25"),
    ];

    let at_midnight = todo(&threads, &ctx_at("2026-08-26T00:00:00Z"));
    assert!(
      at_midnight.contains("ST0001"),
      "a thread completed on the watermark's own day is AT the watermark once widened to \
       midnight, so it stays in DONE:\n{at_midnight}"
    );
    assert!(
      !at_midnight.contains("ST0002"),
      "the control: the day before is still below the watermark, so a build that simply kept \
       everything cannot pass the line above:\n{at_midnight}"
    );

    // **And the same day, later: a flush run this evening takes this morning's
    // work.** This is the behaviour hv reversed the day-granular watermark to
    // get back, expressed at the one place the comparison happens.
    let after_a_flush = todo(&threads, &ctx_at("2026-08-26T21:40:25Z"));
    assert!(
      !after_a_flush.contains("ST0001"),
      "a flush later the same day clears work completed that day:\n{after_a_flush}"
    );
  }

  /// **THE test, and it drives the real renderer over a fixture carrying both
  /// states.** `Completed` and `Cancelled` share the DONE bucket, so the glyph
  /// is the ONLY thing in the rendered file that distinguishes them -- which is
  /// why a constant glyph presented cancelled work as completed rather than
  /// merely looking plain. Re-constant the glyph and this fails.
  #[test]
  fn cancelled_and_completed_share_the_done_bucket_and_still_render_differently() {
    let threads = vec![thread("ST0001", "completed"), thread("ST0002", "cancelled")];
    let out = todo(&threads, &ctx());
    let done = out.split("## DONE").nth(1).expect("a DONE section");

    assert!(done.contains("- [x] ST0001"), "completed row in:{done}");
    assert!(done.contains("- [~] ST0002"), "cancelled row in:{done}");
  }

  /// The anti-collapse canary: six states, six glyphs, pairwise distinct.
  ///
  /// A vocabulary that reuses a glyph re-creates the defect one state at a
  /// time, and the renderer above would still look correct on any fixture that
  /// happened to omit the colliding pair.
  #[test]
  fn the_six_thread_states_have_six_distinct_glyphs() {
    let all = [
      ThreadStatus::Triage,
      ThreadStatus::NotStarted,
      ThreadStatus::Wip,
      ThreadStatus::Hold,
      ThreadStatus::Completed,
      ThreadStatus::Cancelled,
    ];
    let glyphs: Vec<char> = all.iter().map(|s| s.glyph()).collect();
    let mut distinct = glyphs.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
      distinct.len(),
      all.len(),
      "two states share a glyph: {glyphs:?}"
    );

    let wp: Vec<char> = [WpStatus::NotStarted, WpStatus::Wip, WpStatus::Done]
      .iter()
      .map(|s| s.glyph())
      .collect();
    let mut wp_distinct = wp.clone();
    wp_distinct.sort_unstable();
    wp_distinct.dedup();
    assert_eq!(wp_distinct.len(), 3, "two wp states share a glyph: {wp:?}");
  }

  /// `items` renders all three buckets, so the defect spanned all three and the
  /// fix has to as well. DONE is covered above; this is DOING and TODO.
  #[test]
  fn every_bucket_computes_its_glyph_because_one_function_renders_all_three() {
    let threads = vec![
      thread("ST0001", "wip"),
      thread("ST0002", "not-started"),
      thread("ST0003", "triage"),
      thread("ST0004", "hold"),
    ];
    let out = todo(&threads, &ctx());

    assert!(out.contains("- [-] ST0001"), "wip in:\n{out}");
    assert!(out.contains("- [ ] ST0002"), "not-started in:\n{out}");
    assert!(out.contains("- [?] ST0003"), "triage in:\n{out}");
    assert!(out.contains("- [!] ST0004"), "hold in:\n{out}");
  }

  /// Work packages go through the same renderer and lost the same fact.
  ///
  /// **The row shape changed on 2026-08-18 (hv) and the glyph fact did not:**
  /// a package is NESTED under its thread and no longer repeats the thread id,
  /// but it still carries its OWN status glyph rather than its thread's, which
  /// is what this test has always been for.
  #[test]
  fn work_package_rows_carry_their_own_glyph_not_their_threads() {
    let out = todo(&[with_wp("ST0001", "wip", "not-started")], &ctx());
    assert!(
      out.contains("- [-] ST0001: ST0001 title"),
      "thread in:\n{out}"
    );
    assert!(
      out.contains("\n  - [ ] 01: the work package"),
      "wp nested under its thread, own glyph, no repeated id, in:\n{out}"
    );
  }

  /// **A thread carries its packages into whichever bucket its OWN status
  /// picks, and every package comes along.**
  ///
  /// The flat view filed each package by its own status, so one thread could
  /// appear in DOING and TODO at once, and a `done` package was dropped
  /// entirely -- the finished work was invisible in the view whose job is
  /// showing progress.
  #[test]
  fn a_thread_carries_every_work_package_into_its_own_bucket() {
    let mut t = with_wp("ST0001", "not-started", "done");
    t.wps.push(
      serde_json::from_value(serde_json::json!({
        "id": "02", "title": "the second", "status": "wip"
      }))
      .expect("wp"),
    );
    let buckets = todo_buckets(&[t], &ctx());

    assert!(buckets.doing.is_empty(), "the THREAD is not-started");
    assert_eq!(buckets.todo.len(), 1, "one row for the thread, not three");
    let rows: Vec<(&str, char)> = buckets.todo[0]
      .children
      .iter()
      .map(|c| (c.label.as_str(), c.glyph))
      .collect();
    assert_eq!(
      rows,
      vec![("01: the work package", 'x'), ("02: the second", '-')],
      "every package, in sequence order, each with its own glyph"
    );
  }

  /// **The `--json` face lost the same fact and nobody had reported it.** The
  /// bucket is three-valued and the status is six, so `done` alone cannot be
  /// read back into a status -- a machine consumer could not tell cancelled
  /// from completed either.
  #[test]
  fn the_json_face_carries_the_status_the_bucket_cannot_recover() {
    let buckets = todo_buckets(
      &[thread("ST0001", "completed"), thread("ST0002", "cancelled")],
      &ctx(),
    );
    let rows: Vec<(&str, &str, char)> = buckets
      .done
      .iter()
      .map(|i| (i.id.as_str(), i.status, i.glyph))
      .collect();
    assert_eq!(
      rows,
      vec![("ST0001", "Completed", 'x'), ("ST0002", "Cancelled", '~')]
    );
  }

  /// The control: an empty bucket is still a sentinel, not a stray glyph.
  #[test]
  fn an_empty_bucket_renders_the_sentinel() {
    assert_eq!(items(&[]), "_(none)_\n\n");
  }

  /// **`status_reason` reached no human face at all.** Four verbs REQUIRE one
  /// and refuse without it; it was written to the entity, stored, and exposed
  /// on the GraphQL SDL -- and rendered by nothing a person reads. Reported by
  /// ic, who round-tripped `st hold` and then `wp reopen` to prove it.
  ///
  /// The negative half is the one that keeps the view quiet: the key appears
  /// only when there IS a reason, so a thread that never took a guarded
  /// transition renders exactly as before.
  #[test]
  fn a_thread_with_a_status_reason_renders_it_and_one_without_stays_silent() {
    let mut held = thread("ST0001", "hold");
    held.status_reason = Some("waiting on the schema ruling".to_string());
    let with = info(&held, &ctx());
    assert!(
      with.contains("status_reason: waiting on the schema ruling"),
      "the view must show the reason the verb demanded:\n{with}"
    );

    let plain = info(&thread("ST0002", "wip"), &ctx());
    assert!(
      !plain.contains("status_reason"),
      "no reason means no key, so nothing churns:\n{plain}"
    );
  }

  /// The work-package half, which `wp reopen` guards the same way and which a
  /// fix scoped to threads would have left open (ic).
  #[test]
  fn a_work_package_with_a_status_reason_renders_it_too() {
    let mut t = with_wp("ST0001", "wip", "wip");
    t.wps[0].status_reason = Some("reopened: the gate was wrong".to_string());
    let rendered = wp_info(&t, &t.wps[0], &ctx());
    assert!(
      rendered.contains("status_reason: reopened: the gate was wrong"),
      "the wp view must show it:\n{rendered}"
    );
  }

  /// Issue Ib383ad5: `todo.md` listed git-style threads by their hex, where
  /// `steel_threads.md` and `st list` list them by when they were made.
  #[test]
  fn todo_lists_git_style_threads_by_creation_not_by_hex() {
    use crate::id::ThreadId;
    let (early, late) = testkit::against_creation(ThreadId::from_origin);
    let hashed = |origin: &str| {
      let mut t = thread("ST0001", "not-started");
      t.id = ThreadId::from_origin(origin);
      t.origin = Some(origin.to_string());
      t
    };
    let ordinal = thread("ST0001", "not-started");
    let threads = [hashed(late), ordinal.clone(), hashed(early)];
    let listed: Vec<String> = todo_buckets(&threads, &ctx())
      .todo
      .iter()
      .map(|i| i.id.clone())
      .collect();
    let want: Vec<String> = [
      ordinal.id,
      ThreadId::from_origin(early),
      ThreadId::from_origin(late),
    ]
    .iter()
    .map(|id| id.stored())
    .collect();
    assert_eq!(
      listed, want,
      "the ordinal, then each hashed thread by creation"
    );
  }

  /// Issue Ib383ad5: `acceptance.md` placed a git-style package's section by
  /// its hex, where the package list places the package by when it was made.
  /// The thread's packages are in record order, as every loader gives them;
  /// a group naming no package of the thread goes last.
  #[test]
  fn acceptance_sections_follow_the_package_list_not_the_hex() {
    use crate::id::WpId;
    use crate::model::{AcKind, AcState};
    let (early, late) = testkit::against_creation(WpId::from_origin);
    let mut t = with_wp("ST0001", "wip", "wip");
    let first = t.wps[0].clone();
    for origin in [early, late] {
      let mut wp = first.clone();
      wp.seq = WpId::from_origin(origin);
      wp.origin = Some(origin.to_string());
      t.wps.push(wp);
    }
    let unknown = "banana";
    let want: Vec<String> = std::iter::once(crate::id::THREAD_GROUP.to_string())
      .chain(t.wps.iter().map(|wp| wp.seq.stored()))
      .chain(std::iter::once(unknown.to_string()))
      .collect();
    // One criterion per section, written against the wanted order.
    t.criteria = want
      .iter()
      .rev()
      .map(|group| Criterion {
        id: format!("AC-{group}.1"),
        text: format!("{group}'s criterion"),
        kind: AcKind::Test,
        state: AcState::Computed {},
      })
      .collect();
    assert_eq!(
      groups(&t),
      want,
      "ST-level, then the packages as the package list orders them, then a group naming none"
    );
  }
}
