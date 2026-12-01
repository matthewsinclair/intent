//! **A CREATE REPORTS THE LABEL IT STORED, NEVER THE LABEL THAT WAS TYPED**
//! (issue I0bbeadf).
//!
//! A package prefix in a label's group is made whole before the write (ST0095
//! WP-07), so `AT-87d6.1` is stored as `AT-87d66d23.1`. `at new` then read the
//! row back by the typed label, found no row, and exited 1 after a write that
//! had worked. The exit code and the printed label are the surface the fault
//! was on, so this drives the binary.

use crate::common::level_three::run;

#[test]
fn at_new_with_a_package_prefix_label_exits_0_and_prints_the_stored_label() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  run(&["init", "labels"], root);
  let st = crate::common::created(&run(&["st", "new", "A thread"], root).0);
  // `created:` carries the package's whole id, and a label's group names a
  // package by a prefix of it, as an operator types the short form.
  let wp = crate::common::created(&run(&["wp", "new", st.as_str(), "A package"], root).0);
  let (_, whole) = wp
    .rsplit_once('/')
    .expect("a package's id is its thread's id, a slash and its own");
  let prefix = whole
    .get(..4)
    .expect("a package's whole id is longer than the prefix typed for it");
  assert_ne!(prefix, whole, "the premise: the typed group is a prefix");
  let ac = format!("AC-{prefix}.1");

  let (out, err, code) = run(
    &[
      "ac",
      "new",
      st.as_str(),
      ac.as_str(),
      "--text",
      "a criterion",
      "--kind",
      "test",
    ],
    root,
  );
  assert_eq!(code, 0, "the criterion must be created: {out} {err}");
  assert!(
    out.contains(&format!("ok: AC-{whole}.1 created")),
    "`ac new` names the label it stored: {out}"
  );

  let at = format!("AT-{prefix}.1");
  let (out, err, code) = run(
    &[
      "at",
      "new",
      st.as_str(),
      at.as_str(),
      "--covers",
      ac.as_str(),
    ],
    root,
  );
  assert_eq!(code, 0, "a create that wrote its row exits 0: {out} {err}");
  assert!(
    out.contains(&format!("ok: AT-{whole}.1 created")) && out.contains("state: "),
    "`at new` names the label it stored and reads the row back by it: {out}"
  );
}
