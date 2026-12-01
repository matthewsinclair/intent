//! STae4f787 ic-3: **each estate page's form carries its path line, and its
//! last segment links to the other page.** The page draws that segment and
//! its link from the answer, so it learns no address grammar and holds no
//! address written by hand. The op answer is no page, so it carries none.

use std::path::PathBuf;

use crate::common::{RunningDaemon, short_dir};
use intentsvcs::nav::{PathLine, PathLink};
use intentsvcs::wire::{Op, Request, Response};

fn line(item: &str, next: &str, path: &str) -> Option<Box<PathLine>> {
  Some(Box::new(PathLine {
    item: item.to_string(),
    next: PathLink {
      item: next.to_string(),
      path: path.to_string(),
    },
  }))
}

// STae4f787 AT-2b4e2742.2: the arm below.
#[test]
fn each_estate_page_carries_its_path_line_and_the_op_answer_carries_none() {
  let claude = short_dir("estate-path-claude");
  std::fs::create_dir_all(claude.join("sessions")).expect("sessions dir");
  let daemon = RunningDaemon::start_with(&[("CLAUDE_CONFIG_DIR", &claude)]);
  let nowhere = PathBuf::from("/nonexistent/estate-path-root");
  let ask = |op: Op| {
    daemon.ask(Request {
      root: nowhere.clone(),
      op,
    })
  };
  let form = |view: &str| Op::Form {
    view: view.to_string(),
  };

  match ask(form("/estate/status")) {
    Response::EstateStatus { path_line, .. } => assert_eq!(
      path_line,
      line("status", "todo", "/estate/todo"),
      "the status page's last segment links to the todo page"
    ),
    other => panic!("expected the estate's status, got {other:?}"),
  }
  match ask(Op::EstateStatus) {
    Response::EstateStatus { path_line, .. } => {
      assert_eq!(path_line, None, "the op answer is no page")
    }
    other => panic!("expected the estate's status, got {other:?}"),
  }

  let file = intentsvcs::estate::todo::file(&intentsvcs::userstate::Dirs::at_home(daemon.home()));
  std::fs::create_dir_all(file.parent().expect("the estate directory")).expect("mkdir");
  std::fs::write(
    &file,
    format!(
      "{{\"schema\": \"{}\", \"written_by\": \"desk-test\", \"projects\": []}}\n",
      intentsvcs::estate::todo::SCHEMA
    ),
  )
  .expect("write the view file");
  match ask(form("/estate/todo")) {
    Response::EstateTodo { path_line, .. } => assert_eq!(
      path_line,
      line("todo", "status", "/estate/status"),
      "the todo page's last segment links to the status page"
    ),
    other => panic!("expected the estate's todo view, got {other:?}"),
  }
}
