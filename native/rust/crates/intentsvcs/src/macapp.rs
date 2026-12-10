//! The macOS menubar app's lifecycle: where it is, whether it runs, start and
//! stop.
//!
//! **THE SPLIT FROM `daemon.rs` IS THE SAME ONE `launchagent.rs` RECORDS.**
//! `daemon.rs` answers whether a daemon is reachable and where; this answers
//! whether a GUI application is running and where its bundle is. A machine can
//! have either without the other -- the app is a client of `daemon status` and
//! runs perfectly well with no daemon at all -- so folding them would put two
//! questions with different answers behind one predicate.
//!
//! **PORTED FROM `geodica app` (../Gtools) RATHER THAN INVENTED**, on hv's
//! standing directive. Three things came across because they are the parts that
//! were paid for: `lsappinfo` over `pgrep`, a graceful quit that is then
//! VERIFIED, and a three-state status whose exit code carries the state.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// Fixed at `project.yml:50` (`PRODUCT_BUNDLE_IDENTIFIER`). LaunchServices keys
/// on this, so it is the address for every question below.
pub const BUNDLE_ID: &str = "com.matthewsinclair.intent.macos";

/// How often [`start`] and [`stop`] look for the app while it settles.
///
/// **BOTH DIRECTIONS ARE REQUESTS, NOT ACTS.** `osascript` returns as soon as
/// the quit is delivered and `open` returns as soon as LaunchServices accepts the
/// launch; in neither case has the app finished doing what was asked. Reporting
/// on delivery is IN-AG-NO-SILENT-001 at its most literal, and it was a live
/// defect in the launch half until the dual-path harness caught `app restart`
/// answering 1 and 0 on timing alone.
const SETTLE_POLL_INTERVAL: Duration = Duration::from_millis(200);

/// How long a quit may take before [`stop`] reports the app still running.
const QUIT_DEADLINE: Duration = Duration::from_secs(2);

/// How long a launch may take to register with LaunchServices before [`start`]
/// says it did not (issue 0423).
///
/// **A DEADLINE, NOT A COUNT OF POLLS, AND GENEROUS ON PURPOSE.** It was ten
/// polls at 200 ms, and a relaunch straight after a quit took longer than those
/// 2 s to register: `app start` and `app restart` then reported a launch that
/// had succeeded as a failure (hv, 2026-09-16). The wait returns the moment the
/// app appears, so the length costs only a launch that is genuinely slow.
pub const LAUNCH_DEADLINE: Duration = Duration::from_secs(15);

/// The first reading that shows what is awaited, among the readings taken
/// inside `deadline` at `interval`, or `None` when the deadline passes first
/// (issue 0423).
///
/// **PURE OVER THE READINGS**, so the verdict can be driven without an app: the
/// callers hand it a lazy sequence that polls and sleeps, and it takes no more
/// of that sequence than the deadline allows.
pub fn awaited<T>(
  readings: impl IntoIterator<Item = Option<T>>,
  deadline: Duration,
  interval: Duration,
) -> Option<T> {
  let polls = deadline.as_millis() / interval.as_millis().max(1);
  readings
    .into_iter()
    .take(usize::try_from(polls).unwrap_or(usize::MAX))
    .flatten()
    .next()
}

/// What an operator is shown, and what the exit code says.
///
/// **THREE STATES, NOT TWO, AND THE THIRD IS THE ONE A BOOLEAN LOSES.** `not
/// installed` and `installed but not running` have different remedies -- build
/// it versus start it -- and a bare `running: no` sends the operator to the
/// wrong one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
  /// Answering, with the bundle LaunchServices says it launched from.
  Running { pid: u32, bundle: PathBuf },
  /// A bundle exists on disk and no process is holding it.
  Installed { bundle: PathBuf },
  /// No bundle in any location this machine builds or installs to.
  NotInstalled,
  /// This machine runs `os`, and Intent.app runs on macOS only (issue
  /// I3c24d2a). Nothing is missing, so nothing is to be done.
  NotApplicable { os: &'static str },
}

impl State {
  /// `0` running, `1` installed and not running, `2` not installed -- geodica's
  /// convention, kept so a script written against one tool reads the other.
  /// Not applicable is `0`: the operator has nothing to start or install.
  pub fn code(&self) -> i32 {
    match self {
      Self::Running { .. } | Self::NotApplicable { .. } => 0,
      Self::Installed { .. } => 1,
      Self::NotInstalled => 2,
    }
  }
}

/// The OS that Intent.app is built for and runs on.
const APP_OS: &str = "macos";

/// `os` when Intent.app does not apply to it, else `None` (issue I3c24d2a).
///
/// **THE ONE PLATFORM CHECK OF THIS MODULE.** [`status`] and [`start`] read it,
/// and [`restart`] reads it through [`start`]. It takes the OS as a parameter
/// so a test on macOS can drive the other answer; the one ambient read is
/// `std::env::consts::OS`, at each call.
fn foreign_os(os: &'static str) -> Option<&'static str> {
  (os != APP_OS).then_some(os)
}

/// Every bundle location this machine can produce, in the order a running app
/// would most likely have come from.
///
/// **INSTALLED BEATS BUILT, AND Release BEATS Debug.** A developer with both
/// means the installed one when they say `start`; the dev builds are here so the
/// verb works at all on a machine that has never run `app-install`, which is the
/// ordinary state of this repository.
///
/// **NOT ONE ENVIRONMENT VARIABLE IS READ HERE** (`AC-11.3`, enforced by
/// `no_intent_home.rs`). This function read `$INTENT_MACOS_STATE_DIR`,
/// `$XDG_STATE_HOME` and `$HOME` to find the build output; the guard refused all
/// three and its remedy was to route through [`crate::userstate`], which is the
/// one module allowed the ambient read. **The guard was right on its own stated
/// ground:** every machine in this estate sets those variables, so nothing here
/// would have failed, and the first report would have come from a brew install
/// on a machine with no clone.
fn candidates() -> Vec<PathBuf> {
  let mut out = vec![PathBuf::from("/Applications/Intent.app")];
  if let Ok(products) = crate::userstate::macos_app_build_dir() {
    out.push(products.join("Release/Intent.app"));
    out.push(products.join("Debug/Intent.app"));
  }
  out
}

/// The first candidate bundle that exists, if any.
pub fn installed_bundle() -> Option<PathBuf> {
  candidates().into_iter().find(|p| p.is_dir())
}

/// What `lsappinfo` printed for `args`, or `None` when it could not be run or
/// refused.
///
/// **`lsappinfo`, NEVER `pgrep`, AND THE REASON IS NOT STYLE** (geodica's, paid
/// for there): a hardened-runtime app is not visible in the process table to its
/// own children, so a `pgrep` shelled from inside `Intent.app` reports the app
/// dead while it is plainly running. LaunchServices answers the same for every
/// caller, inside the bundle or out.
fn lsappinfo(args: &[&str]) -> Option<String> {
  let out = Command::new("/usr/bin/lsappinfo")
    .args(args)
    .output()
    .ok()?;
  if !out.status.success() {
    return None;
  }
  Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Ask LaunchServices for one field of one record, by the record's ASN.
fn ls_field(asn: &str, field: LsField) -> Option<String> {
  parse_ls_field(field, &lsappinfo(&["info", "-only", field.query(), asn])?)
}

/// The ASN of every record LaunchServices holds for the bundle id.
fn records() -> Vec<String> {
  let query = format!("bundleid={BUNDLE_ID}");
  lsappinfo(&["find", query.as_str()])
    .map(|printed| parse_asns(&printed))
    .unwrap_or_default()
}

/// The two fields this module asks LaunchServices for.
#[derive(Debug, Clone, Copy)]
enum LsField {
  Pid,
  BundlePath,
}

impl LsField {
  /// The name `lsappinfo info -only` takes.
  fn query(self) -> &'static str {
    match self {
      Self::Pid => "pid",
      Self::BundlePath => "bundlepath",
    }
  }

  /// **EVERY SPELLING OF THE FIELD `lsappinfo` HAS BEEN SEEN TO PRINT.** Up to
  /// macOS 26 it printed the one field, quoted: `"pid"=8329`. macOS 27 (26A428)
  /// prints the whole record template with every other field `[ NULL ]`, and the
  /// asked one in the record's own spelling: `pid = 96907`,
  /// `bundle path="/Applications/Intent.app"`. Issue 0423's deadline waited on a
  /// parse that took the first `=` in that template, so it could never see the
  /// app it had launched.
  fn keys(self) -> &'static [&'static str] {
    match self {
      Self::Pid => &["\"pid\"", "pid"],
      Self::BundlePath => &["\"LSBundlePath\"", "bundle path"],
    }
  }
}

/// The parse, split from the call so it can be driven without a running app.
///
/// **THE NAMED FIELD, NEVER THE FIRST `=`.** `lsappinfo` prints an empty line
/// rather than failing when nothing holds the bundle id, and on macOS 27 it
/// prints `[ NULL ]` for a field it has no value for -- both are absent, because
/// a parse that returned `Some("")` or `Some("[ NULL ]")` would read as a running
/// app with a blank path.
fn parse_ls_field(field: LsField, text: &str) -> Option<String> {
  field.keys().iter().find_map(|key| value_of(text, key))
}

/// The value after `key =` in `text`, where `key` starts a token.
fn value_of(text: &str, key: &str) -> Option<String> {
  let mut from = 0;
  while let Some(at) = text[from..].find(key) {
    let start = from + at;
    from = start + key.len();
    let starts_a_token = text[..start]
      .chars()
      .next_back()
      .is_none_or(char::is_whitespace);
    let Some(rest) = text[from..].trim_start_matches(' ').strip_prefix('=') else {
      continue;
    };
    if !starts_a_token {
      continue;
    }
    let rest = rest.trim_start_matches(' ');
    let value = match rest.strip_prefix('"') {
      Some(quoted) => quoted.split('"').next().unwrap_or_default(),
      None => rest.split_whitespace().next().unwrap_or_default(),
    };
    return (!value.is_empty() && !value.starts_with('[')).then(|| value.to_string());
  }
  None
}

/// Every record `lsappinfo find` printed, as the ASN `lsappinfo info` takes.
///
/// It prints `ASN:0x0-0x4b96b92-"Intent":` for each record, separated by a
/// space and with the name's own spaces written as `_`, and a lone newline
/// when no app holds the id.
fn parse_asns(printed: &str) -> Vec<String> {
  let hex = |half: &str| {
    half
      .strip_prefix("0x")
      .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit()))
  };
  printed
    .split_whitespace()
    .filter_map(|token| {
      let mut halves = token.strip_prefix("ASN:")?.splitn(3, '-');
      let high = halves.next()?;
      let low = halves.next()?.trim_end_matches(':');
      (hex(high) && hex(low)).then(|| format!("ASN:{high}-{low}"))
    })
    .collect()
}

/// Whether a process holds `pid`, as `kill(pid, 0)` answers.
///
/// **ONLY `ESRCH` IS GONE** (issue 0689). `EPERM` is a process this caller may
/// not signal, which is still a process, so the hardened-runtime reason for
/// asking LaunchServices rather than the process table stands. `0`, and a pid
/// past `pid_t`, hold none: `kill(0, 0)` would ask about the caller's own
/// process group.
fn holds_a_process(pid: u32) -> bool {
  let Ok(pid) = libc::pid_t::try_from(pid) else {
    return false;
  };
  if pid == 0 {
    return false;
  }
  // SAFETY: signal 0 delivers nothing. `kill` only reports whether `pid` could
  // be signalled, and touches no memory of this process.
  if unsafe { libc::kill(pid, 0) } == 0 {
    return true;
  }
  std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// The first of `records` whose pid holds a process: that pid, and the bundle
/// path the record names.
///
/// **A RECORD IS NOT A PROCESS** (issue 0689). LaunchServices keeps the record
/// of an app that has exited while processes it started live on, marked
/// `exited-with-subordinates` in `lsappinfo list`, and asked by bundle id it
/// answered from that record: an exited Debug build's pid read as running, and
/// beside that record the running app read as nothing at all. So each record
/// is read by its own ASN, and its pid is put to the kernel. **PURE OVER ITS
/// READERS**, so the verdict is driven by what one machine printed rather than
/// by whatever runs where the test does.
fn running_in(
  records: impl IntoIterator<Item = String>,
  read: impl Fn(&str, LsField) -> Option<String>,
  holds: impl Fn(u32) -> bool,
) -> Option<(u32, Option<PathBuf>)> {
  records.into_iter().find_map(|asn| {
    let pid = read(&asn, LsField::Pid)?
      .parse::<u32>()
      .ok()
      .filter(|&pid| holds(pid))?;
    Some((pid, read(&asn, LsField::BundlePath).map(PathBuf::from)))
  })
}

/// The running app's pid and the bundle its record names, or `None` when no
/// record LaunchServices holds for the bundle id has a process.
fn running() -> Option<(u32, Option<PathBuf>)> {
  running_in(records(), ls_field, holds_a_process)
}

/// The running app's pid, or `None` when no process holds the bundle id.
pub fn pid() -> Option<u32> {
  running().map(|(pid, _)| pid)
}

/// Where the app is, what it is doing, and nothing derived beyond that.
pub fn status() -> State {
  status_on(std::env::consts::OS)
}

/// [`status`] on a machine that runs `os`.
fn status_on(os: &'static str) -> State {
  if let Some(os) = foreign_os(os) {
    return State::NotApplicable { os };
  }
  match running() {
    Some((pid, bundle)) => {
      // **THE RUNNING BUNDLE IS AUTHORITATIVE OVER THE CANDIDATE LIST.** An app
      // launched from a path this function would not have guessed is still the
      // app that is running, and reporting the guess would name a bundle the
      // operator is not looking at.
      let bundle = bundle
        .or_else(installed_bundle)
        .unwrap_or_else(|| PathBuf::from("(unknown)"));
      State::Running { pid, bundle }
    }
    None => match installed_bundle() {
      Some(bundle) => State::Installed { bundle },
      None => State::NotInstalled,
    },
  }
}

/// Errors this module can produce. Each names what to do next, because every
/// one of them is reached by an operator typing a lifecycle verb.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
  #[error(
    "Intent.app is not built or installed on this machine -- looked in /Applications and in the build output"
  )]
  NotInstalled,
  /// This machine runs `os`, and Intent.app runs on macOS only (issue
  /// I3c24d2a).
  #[error("Intent.app is macOS only (for now), and this machine runs {os}")]
  NotApplicable { os: &'static str },
  #[error("could not launch {}: {source}", bundle.display())]
  Launch {
    bundle: PathBuf,
    source: std::io::Error,
  },
  #[error("could not ask Intent.app to quit: {source}")]
  Quit { source: std::io::Error },
  /// `osascript` ran and ended in failure, so the quit did not take (issue
  /// I47c94cf): eg macOS withheld the Automation permission (-1743), the app
  /// did not answer in time (-1712), or a dialog cancelled the quit (-128).
  /// **A FAILED QUIT, NOT A WAIT.** [`stop`] returns this at once and never
  /// polls for the app to go.
  #[error("the quit sent to Intent.app (pid {pid}) failed: osascript ended with {status}")]
  QuitFailed {
    pid: u32,
    status: std::process::ExitStatus,
  },
  #[error(
    "a quit was delivered to Intent.app (pid {pid}) and it is still running after {waited:?}"
  )]
  StillRunning { pid: u32, waited: Duration },
  /// The launch was accepted and the app had not registered when the wait ran
  /// out (issue 0423). **WHAT WAS MEASURED, NOT A VERDICT**: an app that
  /// registers a moment later is running, so this never says it did not start.
  #[error(
    "asked LaunchServices to open {} and Intent.app did not register with it within {}s",
    bundle.display(),
    waited.as_secs()
  )]
  NotRegistered { bundle: PathBuf, waited: Duration },
}

/// What to run when no bundle is found, given the install root this binary
/// resolved.
///
/// **NOT "install it" AS A BARE INSTRUCTION.** Two different commands produce a
/// bundle and they are not interchangeable: one builds a Debug app for this
/// tree, the other installs a Release one for the machine. Issue 0327:
/// `bin/devbin` exists only in a source tree, so an installed Intent is sent to
/// the release's own bundle instead, through the tap's cask first, so `brew
/// upgrade` keeps it on the release, and by hand without Homebrew. The root is
/// a parameter so both branches can be driven; [`crate::install::home`] is the
/// one ambient read, at the call.
fn not_installed_remedy(root: Option<&std::path::Path>) -> String {
  if root.is_some_and(|root| root.join("bin/devbin").is_file()) {
    "`bin/devbin macos app-build` builds the app for this tree; `bin/devbin macos app-install` builds Release and installs it to /Applications. `intent app status` will then say where it found it.".to_string()
  } else {
    format!(
      "`brew install --cask builtwith-intent/intent/intent-app` installs it, and `brew upgrade` keeps it on the release. Without Homebrew, download `Intent.app.zip` from the v{v} release (https://github.com/builtwith-intent/intent/releases/tag/v{v}), unzip it and move `Intent.app` to /Applications. `intent app status` will then say where it found it.",
      v = env!("CARGO_PKG_VERSION")
    )
  }
}

impl crate::remedy::Remedy for AppError {
  fn remedy(&self) -> String {
    match self {
      Self::NotInstalled => not_installed_remedy(crate::install::home().ok().as_deref()),
      // **NEVER AN INSTALL.** No install of Intent.app works on this OS.
      Self::NotApplicable { .. } => "Intent.app runs on macOS only. On this OS, use the `intent` CLI, which does everything the app shows.".to_string(),
      Self::Launch { bundle, .. } => format!(
        "LaunchServices refused to open `{}`. Check the bundle is complete -- `bin/devbin macos app-verify` reports a missing executable or Info.plist -- and rebuild it with `bin/devbin macos app-build` if it is not.",
        bundle.display()
      ),
      Self::Quit { .. } => "`osascript` could not deliver the quit. It ships with macOS, so its absence means this is not a macOS machine; otherwise quit the app from its menubar.".to_string(),
      // **osascript's OWN ERROR SAYS WHY, AND IT IS ALREADY ON THE SCREEN**
      // (issue I47c94cf): its stderr is inherited, so it prints above this
      // line. -1743 is the failure an operator can act on.
      Self::QuitFailed { .. } => "`osascript`'s error above says why. Error -1743 means macOS has not let the app you run this from (eg your terminal) control Intent.app: allow it in System Settings > Privacy & Security > Automation, then run this again. For any other error, quit Intent.app from its menubar.".to_string(),
      // **THE PID IS THE REMEDY, AND `kill` IS OFFERED LAST DELIBERATELY.** The
      // app was ASKED to quit and declined, which is usually an app doing
      // something rather than an app stuck; killing it discards whatever that
      // was.
      Self::StillRunning { pid, .. } => format!(
        "Intent.app was asked to quit and has not gone. Look at it -- it may be showing a dialog. If it is genuinely wedged, `kill {pid}`, and `kill -9 {pid}` only after that fails."
      ),
      Self::NotRegistered { .. } => "it may still be starting: `intent app status` says whether it is running now, so look for a failure only if that says it is not".to_string(),
    }
  }
}

/// Launch the app, or say so if it is already up.
///
/// **`open` RATHER THAN EXECUTING THE BINARY.** `open` goes through
/// LaunchServices, which is what registers the app as a GUI session owner and
/// gives it a menubar. Executing `Contents/MacOS/Intent` directly starts a
/// process with no such registration -- which is why `app-run` exists as a
/// separate developer verb and is deliberately not what this does.
pub fn start() -> Result<(u32, PathBuf), AppError> {
  start_on(std::env::consts::OS)
}

/// [`start`] on a machine that runs `os`.
fn start_on(os: &'static str) -> Result<(u32, PathBuf), AppError> {
  if let Some(os) = foreign_os(os) {
    return Err(AppError::NotApplicable { os });
  }
  if let Some((pid, bundle)) = running() {
    return Ok((pid, bundle.unwrap_or_else(|| PathBuf::from("(unknown)"))));
  }
  let bundle = installed_bundle().ok_or(AppError::NotInstalled)?;
  Command::new("/usr/bin/open")
    .arg(&bundle)
    .status()
    .map_err(|source| AppError::Launch {
      bundle: bundle.clone(),
      source,
    })?;
  // **A LAUNCH IS A REQUEST, EXACTLY AS A QUIT IS, AND THIS POLLS FOR THE SAME
  // REASON [`stop`] DOES.** `open` returns once LaunchServices has accepted the
  // request, not once the app has registered -- so reading `status()` on the next
  // line is a race, and it loses often enough to be caught: the dual-path
  // conformance harness found `app restart` exiting 1 down one route and 0 down
  // the other, on nothing but timing. **The asymmetry was the defect** -- this
  // module already knew a quit had to be verified, and applied it to only one of
  // the two directions.
  let readings = std::iter::from_fn(|| {
    let reading = running();
    if reading.is_none() {
      std::thread::sleep(SETTLE_POLL_INTERVAL);
    }
    Some(reading)
  });
  match awaited(readings, LAUNCH_DEADLINE, SETTLE_POLL_INTERVAL) {
    Some((pid, launched)) => Ok((pid, launched.unwrap_or(bundle))),
    None => Err(AppError::NotRegistered {
      bundle,
      waited: LAUNCH_DEADLINE,
    }),
  }
}

/// Ask the app to quit, then CONFIRM it went.
///
/// Returns the pid it stopped, or `None` when nothing was running -- the caller
/// needs the difference to avoid reporting an act it did not perform.
pub fn stop() -> Result<Option<u32>, AppError> {
  stop_with(
    pid,
    || {
      Command::new("/usr/bin/osascript")
        .args([
          "-e",
          &format!("tell application id \"{BUNDLE_ID}\" to quit"),
        ])
        .status()
    },
    std::iter::from_fn(|| {
      std::thread::sleep(SETTLE_POLL_INTERVAL);
      Some(crate::macapp::pid().is_none().then_some(()))
    }),
  )
}

/// `stop` over its readers: the running pid, the quit, and the readings taken
/// while the app goes.
///
/// **A QUIT `osascript` FAILED RETURNS AT ONCE** (issue I47c94cf). Its exit
/// status was discarded, so a failed quit, eg one macOS refused, was polled to
/// `QUIT_DEADLINE` and then reported as an app that had not gone, which names
/// the wrong cause. **PURE
/// OVER ITS READERS**, as `running_in` is, so the verdict is driven without an
/// app.
fn stop_with(
  running_pid: impl FnOnce() -> Option<u32>,
  quit: impl FnOnce() -> std::io::Result<std::process::ExitStatus>,
  readings: impl IntoIterator<Item = Option<()>>,
) -> Result<Option<u32>, AppError> {
  let Some(pid) = running_pid() else {
    return Ok(None);
  };
  let status = quit().map_err(|source| AppError::Quit { source })?;
  if !status.success() {
    return Err(AppError::QuitFailed { pid, status });
  }
  match awaited(readings, QUIT_DEADLINE, SETTLE_POLL_INTERVAL) {
    Some(()) => Ok(Some(pid)),
    None => Err(AppError::StillRunning {
      pid,
      waited: QUIT_DEADLINE,
    }),
  }
}

/// Stop then start, and **a stopped app restarts rather than refusing**.
///
/// Someone typing `restart` at an app that is not running means start; refusing
/// would be correct about the word and useless about the intent. It goes through
/// both halves rather than signalling the app to relaunch itself, so a wedged
/// app is still recovered.
pub fn restart() -> Result<(u32, PathBuf), AppError> {
  stop()?;
  start()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_pid_and_the_bundle_path_parse_out_of_what_lsappinfo_actually_prints() {
    // Both forms taken verbatim from a live run against pid 8329 rather than
    // composed from the man page.
    assert_eq!(
      parse_ls_field(LsField::Pid, "\"pid\"=8329\n").as_deref(),
      Some("8329")
    );
    assert_eq!(
      parse_ls_field(
        LsField::BundlePath,
        "\"LSBundlePath\"=\"/Applications/Intent.app\"\n"
      )
      .as_deref(),
      Some("/Applications/Intent.app")
    );
  }

  /// macOS 27 (26A428) prints the whole record template for `-only`, every
  /// other field `[ NULL ]`, and the pid unquoted with spaces round the `=`.
  /// Taken verbatim from a live run against pid 96907.
  const MACOS27_PID: &str = "[ NULL ]  [ NULL ]  \n    bundleID=[ NULL ] \n    bundle path=[ NULL ] \n    executable path=[ NULL ] \n    pid = 96907 !cgsConnection !signalled type=[ NULL ]  flavor=[ NULL ]  Version=[ NULL ]  Arch=!!none \n\n";
  const MACOS27_BUNDLEPATH: &str = "[ NULL ]  ASN:0x0-0x11689678: \n    bundleID=[ NULL ] \n    bundle path=\"/Applications/Intent.app\"\n    executable path=[ NULL ] \n !cgsConnection !signalled type=[ NULL ]  flavor=[ NULL ]  Version=[ NULL ]  Arch=!!none \n\n";

  #[test]
  fn the_pid_and_the_bundle_path_parse_out_of_what_macos_27_prints() {
    assert_eq!(
      parse_ls_field(LsField::Pid, MACOS27_PID).as_deref(),
      Some("96907")
    );
    assert_eq!(
      parse_ls_field(LsField::BundlePath, MACOS27_BUNDLEPATH).as_deref(),
      Some("/Applications/Intent.app")
    );
  }

  #[test]
  fn nothing_running_is_none_and_never_an_empty_string() {
    // **THE CASE THAT MATTERS, AND IT IS THE ORDINARY ONE.** `lsappinfo` exits 0
    // and prints an empty value when no process holds the bundle id, so a parse
    // that kept `Some("")` would report a running app with a blank path -- and
    // `pid()` would then fail to parse and mask it, which is the accident that
    // looks like it works.
    for empty in ["", "\n", "\"pid\"=\n", "\"LSBundlePath\"=\"\"\n"] {
      assert_eq!(
        parse_ls_field(LsField::Pid, empty),
        None,
        "input: {empty:?}"
      );
      assert_eq!(
        parse_ls_field(LsField::BundlePath, empty),
        None,
        "input: {empty:?}"
      );
    }
  }

  #[test]
  fn the_exit_code_carries_the_state_and_the_three_are_distinct() {
    // A boolean loses the middle one, and the middle one has its own remedy.
    let running = State::Running {
      pid: 1,
      bundle: PathBuf::from("/Applications/Intent.app"),
    };
    let installed = State::Installed {
      bundle: PathBuf::from("/Applications/Intent.app"),
    };
    assert_eq!(running.code(), 0);
    assert_eq!(installed.code(), 1);
    assert_eq!(State::NotInstalled.code(), 2);
  }

  #[test]
  fn status_off_macos_is_not_applicable_and_exits_0() {
    // Issue I3c24d2a: on Linux this said "not installed", with a cask remedy.
    let state = status_on("linux");
    assert_eq!(state, State::NotApplicable { os: "linux" });
    assert_eq!(state.code(), 0);
  }

  #[test]
  fn start_off_macos_refuses_as_not_applicable_and_never_names_an_install() {
    // restart runs start, so this arm covers restart too.
    let Err(e) = start_on("linux") else {
      panic!("start on linux must refuse");
    };
    assert!(
      matches!(e, AppError::NotApplicable { os: "linux" }),
      "{e:?}"
    );
    let remedy = crate::remedy::Remedy::remedy(&e);
    assert!(!remedy.contains("install"), "{remedy}");
  }

  #[test]
  fn a_source_tree_is_sent_to_devbin_and_an_install_to_the_release_bundle() {
    let tree = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(tree.path().join("bin")).expect("bin");
    std::fs::write(tree.path().join("bin/devbin"), "").expect("devbin");
    let dev = not_installed_remedy(Some(tree.path()));
    assert!(dev.contains("`bin/devbin macos app-build`"), "{dev}");

    let keg = tempfile::tempdir().expect("tempdir");
    let installed = not_installed_remedy(Some(keg.path()));
    let release = format!(
      "https://github.com/builtwith-intent/intent/releases/tag/v{}",
      env!("CARGO_PKG_VERSION")
    );
    assert!(installed.contains(&release), "{installed}");
    assert!(
      installed.contains("`brew install --cask builtwith-intent/intent/intent-app`"),
      "{installed}"
    );
    assert!(!installed.contains("matthewsinclair"), "{installed}");
    assert!(!installed.contains("devbin"), "{installed}");
    assert_eq!(not_installed_remedy(None), installed);
  }

  /// Issue 0423: a launch that registers after the old 2 s is reported as
  /// started, as soon as it appears, and one that never appears inside the
  /// deadline is not.
  #[test]
  fn a_launch_that_registers_late_inside_the_deadline_is_started() {
    let late = |n: usize| (0..n).map(|_| None).chain(std::iter::once(Some(42u32)));
    let polls_in_the_old_wait = 10;
    assert_eq!(
      awaited(
        late(polls_in_the_old_wait + 5),
        LAUNCH_DEADLINE,
        SETTLE_POLL_INTERVAL
      ),
      Some(42),
      "a launch that registered after 2 s was not reported as started"
    );
    assert_eq!(
      awaited(
        late(polls_in_the_old_wait + 5),
        QUIT_DEADLINE,
        SETTLE_POLL_INTERVAL
      ),
      None,
      "the old 2 s budget should not have seen it, so this arm cannot tell the two apart"
    );
    let within = usize::try_from(LAUNCH_DEADLINE.as_millis() / SETTLE_POLL_INTERVAL.as_millis())
      .expect("a poll count fits");
    assert_eq!(
      awaited(late(within), LAUNCH_DEADLINE, SETTLE_POLL_INTERVAL),
      None,
      "a reading after the deadline was counted"
    );
    assert_eq!(
      awaited([Some(7u32)], LAUNCH_DEADLINE, SETTLE_POLL_INTERVAL),
      Some(7),
      "an app already registered was not taken at once"
    );
  }

  /// Issue 0423: when the wait runs out, the message says what was measured
  /// and the remedy sends the operator to `intent app status` first.
  #[test]
  fn a_launch_that_does_not_register_says_what_was_measured_not_that_it_failed() {
    use crate::remedy::Remedy;
    let e = AppError::NotRegistered {
      bundle: PathBuf::from("/Applications/Intent.app"),
      waited: LAUNCH_DEADLINE,
    };
    let said = e.to_string();
    assert!(said.contains("did not register with it within"), "{said}");
    assert!(!said.contains("did not start"), "{said}");
    assert!(e.remedy().contains("`intent app status`"), "{}", e.remedy());
  }

  /// What `osascript` ends with: exit 0 when the quit is delivered, and exit 1
  /// when it fails, with its own error on stderr (eg -1743 when macOS withholds
  /// the Automation permission).
  fn osascript_ended(code: i32) -> std::process::ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    std::process::ExitStatus::from_raw(code << 8)
  }

  /// Issue I47c94cf: a quit `osascript` failed came back only after the whole
  /// QUIT_DEADLINE, as an app that had not gone. It now comes back at once, and
  /// names the failed quit.
  #[test]
  fn a_quit_osascript_fails_returns_at_once_and_names_the_failure() {
    use crate::remedy::Remedy;
    // A reading taken after the failure is the defect: the wait to the deadline.
    let readings = std::iter::from_fn(|| -> Option<Option<()>> {
      panic!("stop polled for the app to go after osascript failed the quit")
    });
    let Err(e) = stop_with(|| Some(4242), || Ok(osascript_ended(1)), readings) else {
      panic!("a failed quit must be an error");
    };
    assert!(
      matches!(e, AppError::QuitFailed { pid: 4242, status } if status.code() == Some(1)),
      "{e:?}"
    );
    assert_eq!(
      e.to_string(),
      "the quit sent to Intent.app (pid 4242) failed: osascript ended with exit status: 1"
    );
    assert!(
      e.remedy()
        .contains("System Settings > Privacy & Security > Automation"),
      "{}",
      e.remedy()
    );
  }

  /// The path a delivered quit still takes: the app going confirms it, and the
  /// pid it stopped is reported.
  #[test]
  fn a_delivered_quit_is_confirmed_once_the_app_has_gone() {
    let gone_on_the_third_reading = [None, None, Some(())];
    let stopped = stop_with(
      || Some(4242),
      || Ok(osascript_ended(0)),
      gone_on_the_third_reading,
    );
    assert!(matches!(stopped, Ok(Some(4242))), "{stopped:?}");
  }

  #[test]
  fn installed_beats_built_and_release_beats_debug() {
    // The ORDER is the contract: a developer with both means the installed one.
    let c = candidates();
    let at = |needle: &str| c.iter().position(|p| p.to_string_lossy().contains(needle));
    assert_eq!(at("/Applications/"), Some(0), "candidates: {c:?}");
    let (rel, dbg) = (at("Products/Release"), at("Products/Debug"));
    if let (Some(r), Some(d)) = (rel, dbg) {
      assert!(r < d, "Release must precede Debug: {c:?}");
    }
  }

  /// Issue 0689: what LaunchServices printed on rhadamanth (macOS 27.2.1) on
  /// 2026-11-12 between 10:22Z and 10:24Z, while it held the record of the
  /// 3.2.6 Debug build's exited pid 1734, marked `exited-with-subordinates` in
  /// `lsappinfo list`, beside the running /Applications/Intent.app at pid 12497.
  /// Asked by bundle id, `lsappinfo info -only pid` printed nothing; `find`
  /// listed the live record alone, and each record answered `info` by its own
  /// ASN. Every string is verbatim.
  const RHADAMANTH_FIND: &str = "ASN:0x0-0x4b96b92-\"Intent\":\n";
  const RHADAMANTH_LIVE: &str = "ASN:0x0-0x4b96b92";
  const RHADAMANTH_EXITED: &str = "ASN:0x0-0x82082";
  const RHADAMANTH_LIVE_PID: &str = "[ NULL ]  [ NULL ]  \n    bundleID=[ NULL ] \n    bundle path=[ NULL ] \n    executable path=[ NULL ] \n    pid = 12497 !cgsConnection !signalled type=[ NULL ]  flavor=[ NULL ]  Version=[ NULL ]  Arch=!!none \n\n";
  const RHADAMANTH_LIVE_BUNDLEPATH: &str = "[ NULL ]  ASN:0x0-0x4b96b92: \n    bundleID=[ NULL ] \n    bundle path=\"/Applications/Intent.app\"\n    executable path=[ NULL ] \n !cgsConnection !signalled type=[ NULL ]  flavor=[ NULL ]  Version=[ NULL ]  Arch=!!none \n\n";
  const RHADAMANTH_EXITED_PID: &str = "[ NULL ]  [ NULL ]  \n    bundleID=[ NULL ] \n    bundle path=[ NULL ] \n    executable path=[ NULL ] \n    pid = 1734 !cgsConnection !signalled type=[ NULL ]  flavor=[ NULL ]  Version=[ NULL ]  Arch=!!none \n\n";

  /// Each record's answer there to `lsappinfo info -only <field> <ASN>`.
  fn rhadamanth(asn: &str, field: LsField) -> Option<String> {
    let printed = match (asn, field) {
      (RHADAMANTH_LIVE, LsField::Pid) => RHADAMANTH_LIVE_PID,
      (RHADAMANTH_LIVE, LsField::BundlePath) => RHADAMANTH_LIVE_BUNDLEPATH,
      (RHADAMANTH_EXITED, LsField::Pid) => RHADAMANTH_EXITED_PID,
      _ => return None,
    };
    parse_ls_field(field, printed)
  }

  /// `kill -0` there: 12497 answered, and 1734 was "No such process".
  fn rhadamanth_holds(pid: u32) -> bool {
    pid == 12497
  }

  /// Issue 0689: a record whose process has gone is never the running app,
  /// and the running app's record beside it is.
  #[test]
  fn a_record_whose_process_has_gone_is_passed_over_for_the_running_app() {
    let live = Some((12497, Some(PathBuf::from("/Applications/Intent.app"))));
    assert_eq!(
      running_in(parse_asns(RHADAMANTH_FIND), rhadamanth, rhadamanth_holds),
      live,
      "the one record `find` listed"
    );
    assert_eq!(
      running_in(
        [RHADAMANTH_EXITED.to_string(), RHADAMANTH_LIVE.to_string()],
        rhadamanth,
        rhadamanth_holds
      ),
      live,
      "both records, the exited one first, as `lsappinfo list` ordered them"
    );
    assert_eq!(
      running_in(
        [RHADAMANTH_EXITED.to_string()],
        rhadamanth,
        rhadamanth_holds
      ),
      None,
      "the exited app's record alone, as hv met it: `app start` must launch"
    );
  }

  /// Issue 0689: `find` prints one record per app, separated by a space, and a
  /// lone newline when no app holds the id. The two records here are the first
  /// two of the four `lsappinfo find bundleid=com.apple.quicklook.QuickLookUIService`
  /// printed on rhadamanth, verbatim: a name with parentheses in it, and one
  /// with `PID_` in it, are still one record each.
  #[test]
  fn find_names_each_record_by_its_asn_and_none_when_no_app_holds_the_id() {
    assert_eq!(parse_asns(RHADAMANTH_FIND), [RHADAMANTH_LIVE]);
    assert_eq!(
      parse_asns(
        "ASN:0x0-0xac0ac-\"QuickLookUIService_(Open_and_Save_Panel_Service_(Safari))\": ASN:0x0-0xa6ba6b-\"QuickLookUIService_(PID_55209)\":\n"
      ),
      ["ASN:0x0-0xac0ac", "ASN:0x0-0xa6ba6b"]
    );
    assert_eq!(parse_asns("\n"), Vec::<String>::new());
  }

  /// Issue 0689: a pid holds a process unless `kill(pid, 0)` answers `ESRCH`.
  #[test]
  fn a_pid_holds_a_process_unless_kill_finds_none() {
    assert!(
      holds_a_process(std::process::id()),
      "this test's own process"
    );
    assert!(
      holds_a_process(1),
      "pid 1 is launchd, or init: a caller that may not signal it gets EPERM, and it is still a process"
    );
    let mut child = Command::new("true").spawn().expect("spawn true");
    let gone = child.id();
    child.wait().expect("reap true");
    assert!(!holds_a_process(gone), "the reaped child's pid {gone}");
    assert!(
      !holds_a_process(0),
      "kill(0, 0) asks about the caller's process group"
    );
    assert!(!holds_a_process(u32::MAX), "past pid_t");
  }
}
