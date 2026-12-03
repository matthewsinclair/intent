//! Prose ingest (data-model.md `doc_section`).
//!
//! Authored markdown bodies are stored VERBATIM and never modelled. The
//! splitter's only job is to give full-text search an address to return: a
//! section per heading, in document order, each carrying the bytes that sat
//! under that heading. Nothing here interprets, normalises or reflows -- a
//! body that goes in comes out identical, which is the property AC-03.6 pins.
//!
//! Fenced code blocks are respected: a `#` inside a fence is content, not a
//! heading. That is not a nicety -- Intent's own prose is full of shell and
//! markdown samples, and a splitter that broke on them would silently shred
//! the bodies it exists to preserve.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One addressable chunk of authored prose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocSection {
  /// The entity the file belongs to, eg `thread`, `issue`, `project`.
  pub owner_type: String,
  /// That entity's natural id, eg `ST0000`.
  pub owner_id: String,
  /// Project-relative path.
  pub file: String,
  /// 0-indexed position in the file; `0` is the preamble above the first
  /// heading, which exists whether or not it has content.
  pub seq: u32,
  /// The heading text, without its `#` marks. Absent for the preamble.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub heading: Option<String>,
  /// Heading depth, 1-6. `0` for the preamble.
  pub level: u8,
  /// The bytes under this heading, verbatim, excluding the heading line.
  pub body: String,
}

impl DocSection {
  /// Whose this section is.
  pub fn owner(&self) -> Owner {
    (self.owner_type.clone(), self.owner_id.clone())
  }
}

/// One search result: the section, and the 1-indexed line of its FILE where
/// the engine first matched, when there is a line to state (issue 0195).
///
/// **`line` IS `None` UNLESS THE INDEXED BODY IS THE FILE ON DISK, BYTE FOR
/// BYTE**, and `Facade::search` checks that per hit rather than assuming it.
/// `seq` was printed where a line belongs and was never one: 0 for every
/// attachment, a WP's sequence, an issue section's ordinal. A work package,
/// an issue body or a thread's objective lives inside canon JSON, where no
/// prose line exists, and a match in the heading alone has no body line. A
/// wrong line is worse than none, because it is believed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchHit {
  #[serde(flatten)]
  pub section: DocSection,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub line: Option<u32>,
}

/// The `owner_type` of a section that belongs to a FILE rather than to an
/// entity.
///
/// **ONE SPELLING, BECAUSE TWO WRITERS AND EVERY READER KEY ON IT.** The canon
/// ingest deletes every section that is not this; the search index deletes
/// every section that is. A second spelling anywhere would make one of those
/// deletes miss, and the symptom would be duplicated hits rather than an error.
pub const FILE_OWNER: &str = "file";

/// The `owner_type` of a section that belongs to a WHITEBOARD NODE: the
/// `.history/` snapshots a board's folds left behind, carried as documents.
///
/// **A THIRD HALF RATHER THAN A THIRD MEANING FOR AN EXISTING ONE, for the
/// reason stated one constant up.** Each writer names its own rows in SQL and
/// knows nothing about the others', so the canon ingest's wholesale replace
/// cannot reach these and the file indexer's cannot either. Whiteboard prose is
/// store-owned in exactly the way the boards themselves are -- the daemon's
/// pass does not carry either of them from disk -- and giving it the canon
/// half's `owner_type` would have put a node's history on the wrong side of a
/// `DELETE` that runs on every ingest.
pub const WB_OWNER: &str = "wb_node";

/// Whether a section belongs to the CANON half: neither a file's nor a
/// whiteboard node's.
///
/// **ONE PREDICATE FOR THE CANON WRITER'S DELETE AND ITS INSERT** (issue 0605).
/// The delete spared the other two halves and the insert took whatever it was
/// handed, so a caller that handed it rows it had read back from the store
/// inserted those two halves again beside themselves, doubling them on every
/// scoped ingest.
pub fn is_canon_owned(owner_type: &str) -> bool {
  owner_type != FILE_OWNER && owner_type != WB_OWNER
}

/// The owner of a board's and its inboxes' sections: the node's board.
pub const BOARD_OWNER: &str = "board";

/// Whose a section is, as the index spells it: its `owner_type` and its
/// `owner_id`.
pub type Owner = (String, String);

/// What one act did to the prose index: the owners whose sections it changed,
/// and the sections those owners have after it (issue Ic29ed93).
///
/// **THE OWNERS ARE READ OFF THE EMITTER'S SECTIONS, BEFORE THE ACT AND AFTER
/// IT, AND ARE NEVER NAMED BY HAND.** A partial write that named the rows it
/// replaces with a filter kept rows the emitter also gave (issue 0234), and a
/// delete and an insert that each held their own predicate came apart (0605).
/// Here both come from one value, whose one constructor keeps them together:
/// a removed record, package or attachment takes its sections with it, and an
/// owner the act left as it was is not named at all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProseChange {
  owners: BTreeSet<Owner>,
  sections: Vec<DocSection>,
}

impl ProseChange {
  /// The change from the sections an act's records had to the sections they
  /// have, each list as the emitter gives it.
  pub fn between(before: &[DocSection], after: Vec<DocSection>) -> Self {
    let held = by_owner(before);
    let given = by_owner(&after);
    let owners: BTreeSet<Owner> = held
      .keys()
      .chain(given.keys())
      .filter(|owner| held.get(*owner) != given.get(*owner))
      .map(|(owner_type, owner_id)| (owner_type.to_string(), owner_id.to_string()))
      .collect();
    let sections = after
      .into_iter()
      .filter(|s| owners.contains(&s.owner()))
      .collect();
    Self { owners, sections }
  }

  /// The owners whose sections the act changed.
  pub fn owners(&self) -> &BTreeSet<Owner> {
    &self.owners
  }

  /// Every section those owners have after the act. An owner the act removed
  /// has none.
  pub fn sections(&self) -> &[DocSection] {
    &self.sections
  }

  /// Whether the act left every section as it was.
  pub fn is_empty(&self) -> bool {
    self.owners.is_empty()
  }
}

/// A section list by owner, each owner's sections in the order given.
fn by_owner(sections: &[DocSection]) -> BTreeMap<(&str, &str), Vec<&DocSection>> {
  let mut groups: BTreeMap<(&str, &str), Vec<&DocSection>> = BTreeMap::new();
  for s in sections {
    groups
      .entry((s.owner_type.as_str(), s.owner_id.as_str()))
      .or_default()
      .push(s);
  }
  groups
}

/// Split one markdown document into sections.
///
/// The concatenation law, which the round-trip test pins: rebuilding the file
/// by emitting each section's heading line followed by its body reproduces the
/// input byte for byte.
pub fn split(owner_type: &str, owner_id: &str, file: &str, text: &str) -> Vec<DocSection> {
  let mut sections = Vec::new();
  let mut heading: Option<(String, u8)> = None;
  let mut body = String::new();
  let mut in_fence: Option<String> = None;

  for line in text.split_inclusive('\n') {
    let trimmed = line.trim_end_matches(['\n', '\r']);

    // Fence tracking first: a heading inside a fence is content.
    match &in_fence {
      Some(marker) if trimmed.trim_start().starts_with(marker.as_str()) => in_fence = None,
      Some(_) => {}
      None => {
        let lead = trimmed.trim_start();
        if lead.starts_with("```") || lead.starts_with("~~~") {
          in_fence = Some(lead.chars().take(3).collect());
        }
      }
    }

    if in_fence.is_none()
      && let Some((text, level)) = parse_heading(trimmed)
    {
      sections.push(build(
        owner_type,
        owner_id,
        file,
        sections.len() as u32,
        heading.take(),
        std::mem::take(&mut body),
      ));
      heading = Some((text, level));
      continue;
    }
    body.push_str(line);
  }
  sections.push(build(
    owner_type,
    owner_id,
    file,
    sections.len() as u32,
    heading,
    body,
  ));
  sections
}

/// Rebuild a document from its sections -- the inverse of [`split`], and the
/// half that makes "verbatim" checkable rather than merely claimed.
pub fn join(sections: &[DocSection]) -> String {
  let mut out = String::new();
  for s in sections {
    if let Some(heading) = &s.heading {
      out.push_str(&"#".repeat(s.level as usize));
      out.push(' ');
      out.push_str(heading);
      out.push('\n');
    }
    out.push_str(&s.body);
  }
  out
}

/// An ATX heading: 1-6 `#` then a space. `#hashtag` is not a heading, and
/// neither is a seventh `#`.
fn parse_heading(line: &str) -> Option<(String, u8)> {
  let hashes = line.len() - line.trim_start_matches('#').len();
  if hashes == 0 || hashes > 6 {
    return None;
  }
  let rest = &line[hashes..];
  let text = rest.strip_prefix(' ')?;
  Some((text.to_string(), hashes as u8))
}

fn build(
  owner_type: &str,
  owner_id: &str,
  file: &str,
  seq: u32,
  heading: Option<(String, u8)>,
  body: String,
) -> DocSection {
  let (heading, level) = match heading {
    Some((text, level)) => (Some(text), level),
    None => (None, 0),
  };
  DocSection {
    owner_type: owner_type.to_string(),
    owner_id: owner_id.to_string(),
    file: file.to_string(),
    seq,
    heading,
    level,
    body,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn split_then_join_is_identity() {
    let text = "preamble\n\n# Title\n\nbody one\n\n## Sub\n\nbody two\n";
    let sections = split("thread", "ST0056", "design.md", text);
    assert_eq!(join(&sections), text);
    assert_eq!(sections.len(), 3);
    assert_eq!(sections[0].heading, None);
    assert_eq!(sections[1].heading.as_deref(), Some("Title"));
    assert_eq!(sections[2].level, 2);
  }

  #[test]
  fn a_hash_inside_a_fence_is_content_not_a_heading() {
    let text = "# Real\n\n```sh\n# not a heading\n```\n\nafter\n";
    let sections = split("thread", "ST0056", "design.md", text);
    assert_eq!(join(&sections), text);
    assert_eq!(
      sections.len(),
      2,
      "the fenced comment must not open a section"
    );
  }

  #[test]
  fn a_file_with_no_trailing_newline_round_trips() {
    let text = "# Title\nno trailing newline";
    let sections = split("thread", "ST0056", "impl.md", text);
    assert_eq!(join(&sections), text);
  }

  #[test]
  fn seven_hashes_is_not_a_heading() {
    let text = "####### seven\n";
    let sections = split("thread", "ST0056", "impl.md", text);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].heading, None);
    assert_eq!(join(&sections), text);
  }
}
