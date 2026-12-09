//! The event loop state, with no terminal in it: `AT-17.9` in part, covering the ESC half of `AC-17.9`.
//!
//! **THE LOOP IS A PURE FUNCTION OF (STATE, KEY) AND THAT IS THE WHOLE POINT.**
//! Everything a realiser usually hides inside `while let Ok(event) = read()`
//! lives here as [`App::on_key`], so the properties that make a modal interface
//! safe -- repeated Esc always terminates, an unbound key changes nothing, quit
//! happens only at the root -- are checked by calling a function rather than by
//! driving a terminal nobody can drive in CI.
//!
//! The pieces this composes are each proved on their own:
//! [`super::keys`] turns a keystroke into a declared trigger,
//! [`super::mode`] answers what that trigger does, [`super::nav`] holds the view
//! stack, [`super::layout`] computes the picture and [`super::draw`] prints it.
//! **This module adds no fifth opinion**; it is the wiring, and its tests are
//! about the wiring.
//!
//! # Repeated Esc always terminates
//!
//! `tui-design.md` §3: *NORMAL is the rest state and ESC always walks toward
//! it -- repeated ESC therefore always terminates, which is the property that
//! makes a modal UI safe to be lost in.* The mode machine proves Esc walks
//! toward NORMAL; [`super::keys`] proves the key reaches the machine from every
//! mode that owns its escape. **Neither of those is the property an operator
//! cares about**, which is that holding Esc gets you OUT -- through modes and
//! then through the whole view stack. That is asserted here, from every mode at
//! every depth, with a bounded number of presses so a loop that never
//! terminates fails rather than hangs.
//!
//! # An unbound key changes NOTHING
//!
//! Not "stays in the same mode" -- changes nothing at all, including the view
//! stack and the scroll. `super::mode::step` returning `None` means *the machine
//! says nothing*, and a realiser that treated it as a self-loop would silently
//! absorb every input the table forgot.

use crossterm::event::{KeyCode, KeyEvent};

use super::commands::{self, Act, Command};
use super::edit::Handoff;
use super::focus::{Focus, Motion};
use super::keys;
use super::layout::{Detail, Row};
use super::mode::{self, Mode};
use super::nav::{Stack, View};
use super::omnibox::{Entry, Go, Omnibox};

/// How many matches the omnibox offers at once: enough to show a collision, few
/// enough that the dropdown never eats the body. **It is also the resting
/// palette, which must offer every act**
/// (`an_empty_query_offers_the_top_of_the_vocabulary_in_declared_order`), so a
/// new act raises it, and that test fails until it does.
pub const MATCH_CAP: usize = 11;

/// What the loop should do next.
///
/// **[`Step::Hand`] IS A REQUEST, NOT AN ACTION.** `on_key` is a pure function
/// of (state, key) and launching `$EDITOR` is neither pure nor a decision the
/// state machine is entitled to make on its own -- it needs a terminal to lend
/// and a store to write. So the app SAYS what the keystroke asked for and
/// [`super::run`] does it, which is what keeps every property below provable by
/// calling a function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
  Continue,
  /// The operator asked to leave: `:q` from the omnibox, or the realiser's
  /// own `Ctrl-C`. **`tui-design.md` §3: quitting is an act, never an
  /// accident** -- no key reaches this by walking.
  Quit,
  /// A spelling the omnibox could not match: hand it to the address resolver.
  ///
  /// **A `Step` BECAUSE PRESENCE IS A FACT ONLY THE STORE KNOWS.** `nav::land`
  /// needs a presence probe, the app has no facade on purpose, and guessing
  /// here would navigate to entities that do not exist.
  Land(String),
  /// Open an in-place edit: read this field's RAW value first.
  ///
  /// **THE READ GOES THROUGH THE SAME `Model::read` THE $EDITOR HANDOFF
  /// USES** -- the display value on the row may be truncated or derived, and
  /// an editor seeded from a rendering writes the rendering back. The loop
  /// reads, then [`App::begin_edit`] or [`App::abort_edit`] lands the result.
  ReadField(Handoff),
  /// Commit an in-place edit through `Model::write` -- `facade.set`'s own
  /// refusals reach the notice in the model's words.
  WriteField(Handoff, String),
  /// `AC-17.10`: hand this field to `$VISUAL`/`$EDITOR`.
  Hand(Handoff),
  /// `/settings <path>`: say what one setting is, or refuse the spelling.
  ///
  /// **A STEP RATHER THAN AN ANSWER, because the value is on disk.** The app
  /// holds no reader for the same reason it holds no facade, and guessing here
  /// would report a default as though it were what is in force.
  ShowSetting(String),
  /// `AC-17.14`: put one declared setting to its next declared value.
  ///
  /// **THE VALUE IS DECIDED HERE AND THE WRITE HAPPENS THERE.** Which value
  /// comes next is a pure function of the declaration and what the row shows,
  /// so it stays in the state machine where it can be driven without a disk;
  /// the write is a side effect and is not.
  SetSetting {
    path: String,
    value: String,
  },
  /// Open an indexed FILE a search hit names (AC-21.2).
  ///
  /// **ITS OWN VARIANT RATHER THAN [`Step::Open`], because the subject is a PATH
  /// and not an artefact of an entity.** `Open` asks the source for the file of
  /// `(kind, id, name)` and is refused for a generated view; a hit's path is
  /// already the answer and the entity it belongs to may not be addressable at
  /// all -- a markdown file on disk has no kind. Folding them would mean
  /// inventing a kind for every file the corpus carries.
  OpenFile(String),
  /// `AC-17.8`: open one realised artefact of this entity, or refuse it.
  ///
  /// **Its own variant rather than a flag on [`Handoff`]**, because
  /// `tui-design.md` section 7 makes it a different operation and not a mode of
  /// the same one: no scratch file, no read-back, and the file the editor
  /// receives is the artefact rather than a copy of a field.
  Open {
    kind: String,
    id: String,
    name: String,
  },
  /// `/{cmd} ...`: run one allow-listed `intent` command with the terminal
  /// lent. The payload is a whole argv, `intent` included, ready for
  /// `spine::parse`.
  ///
  /// **A WHOLE ARGV RATHER THAN A VERB PLUS A STRING**, because the split is
  /// the part that can be got wrong and it is the part this module can prove.
  /// Handing the realiser a verb and an unparsed tail would move the splitting
  /// into the one place that needs a terminal to test.
  Run(Vec<String>),
}

/// `intent`, the verb, and the operator's arguments -- the argv `spine::parse`
/// expects, whose first element is the program name.
///
/// **SPLIT ON WHITESPACE, AND QUOTING IS DELIBERATELY NOT SUPPORTED YET.** A
/// half-implemented quote parser is worse than none: it would take
/// `/st new "a title with spaces"` and pass along the quote characters, so the
/// thread would be created with a name nobody typed and the operator would see
/// it succeed. Splitting plainly means that command simply takes the first
/// word, which is visible in the result rather than hidden in it.
fn argv_for(verb: &str, argument: &str) -> Vec<String> {
  let mut argv = vec!["intent".to_string(), verb.to_string()];
  argv.extend(argument.split_whitespace().map(str::to_string));
  argv
}

/// Which pane the cursor is in.
///
/// **A GUARD ON OMNI'S EDGES, NOT A FIFTH MODE.** [`super::keys`] already
/// says so by refusing `Tab` a trigger: crossing panes changes where `Move` and
/// `Enter` LAND, never what the keys mean, so it is the app's state and not the
/// machine's. A `Mode::Detail` would have to duplicate every OMNI edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pane {
  #[default]
  List,
  Detail,
}

/// The realiser's whole state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
  pub stack: Stack,
  pub mode: Mode,
  /// Which row the cursor is on. `None` for a view with no rows -- an empty
  /// form has no focus rather than a focus on nothing (`AC-17.5`).
  pub focus: Option<Focus>,
  /// Where the operator has ASKED to be. **The pane they are actually in is
  /// [`App::pane`], which is derived** -- see there.
  pub wants_detail: bool,
  /// The cursor inside the detail pane.
  pub detail_focus: Option<Focus>,
  /// The first line shown while the pane holds a field's CONTENTS (issue 0399).
  /// A reading scrolls rather than moving a cursor, so this is a position in
  /// the rendered text, clamped by [`super::focus::scrolled`].
  pub detail_scroll: usize,
  /// How many lines the pane's contents rendered to in the LAST DRAWN frame.
  ///
  /// **[`App::page_rows`]'s shape, for its reason**: how many lines a text wraps
  /// to depends on the width, which only the run loop has, so the loop writes
  /// this one statement before the draw. Zero headless, where nothing has been
  /// drawn and a scroll has nowhere to go until a test says how long the text is.
  pub detail_rows: usize,
  /// The info row's note, opened whole in the detail pane by `/note` (issue
  /// I0ffa754). `None` while the pane shows the focused row's own detail.
  ///
  /// **A COPY, TAKEN WHEN `/note` RUNS**, so the pane keeps the note the
  /// operator asked to read when a later act puts its own news on the info row.
  /// It is a reading, so it scrolls by [`App::detail_scroll`], and
  /// [`App::point_at`] closes it with the rest of the pane's state.
  pub note: Option<Detail>,
  /// News from the last thing that happened, for the INFO row. Empty most of
  /// the time.
  ///
  /// **AN EDITOR HANDOFF IS THE ONE ACTION AN OPERATOR CANNOT SEE THE RESULT
  /// OF.** Every other keystroke changes the screen; this one gives the
  /// terminal away, comes back, and repaints something that looks identical
  /// whether the save landed, was declined, or was refused by the store. A
  /// silent return is indistinguishable from a silent failure.
  pub notice: String,
  /// The project's DIRECTORY name, for the APP row's right-hand group.
  ///
  /// **SET BY THE LAUNCHER, EMPTY EVERYWHERE ELSE.** The app is driven headless
  /// in tests with no store behind it, and an empty label composes the brand
  /// alone -- so nothing here has to invent a project it does not have.
  pub project: String,
  /// How many body rows the LAST DRAWN frame carried -- what a page is worth.
  ///
  /// **A STORED VIEWPORT IS THE SHAPE THAT ALREADY FAILED HERE ONCE**, and this
  /// is not that shape. `layout` says it in as many words: the scroll used to
  /// be a stored `app.scroll` that nothing ever advanced, because the app has
  /// never had a height. The difference is WHEN it is written: the run loop
  /// re-reads the terminal size and sets this immediately before it blocks on
  /// the keystroke, so the value is always the height of the frame on screen
  /// when the key was pressed. It cannot be stale, because a resize repaints
  /// before the next key can arrive.
  ///
  /// **ZERO IS HONEST AND IS THE DEFAULT.** Nothing headless has a viewport, so
  /// a page move in a test does nothing until a test says what a page is --
  /// which is better than inheriting a plausible number no frame ever had.
  pub page_rows: usize,
  /// The rest state's input: buffer and pick. See [`super::omnibox`].
  pub omnibox: Omnibox,
  /// Every addressable entity, for the omnibox's matcher. Handed in by the
  /// run loop at startup, because the app deliberately holds no facade.
  pub index: Vec<Entry>,
  /// The store moved and [`App::index`] has not been re-read since, because a
  /// query was typed when it did (issue 0520). Paid on the first idle pass
  /// with the query cleared, so no dropdown ever changes under its pick.
  pub index_owed: bool,
  /// What `/` offers. Handed in beside [`App::index`] and for the same
  /// reason: the `Go` half is DERIVED from the declared entity kinds, which
  /// is a fact about the schema and therefore not this module's to know.
  pub commands: Vec<Command>,
  /// The view `intent explore <view>` named, opened by [`App::open_start`] once
  /// the vocabulary is loaded.
  pub start: Option<String>,
  /// The in-place edit in flight, while the mode is FIELD.
  pub editing: Option<FieldEdit>,
  /// Which composer keymap is in force: `explorer.editing.mode`, handed in
  /// beside [`App::commands`] and refreshed when the setting is written.
  pub keymap: keys::Keymap,
  /// **VI'S NORMAL MODE IS A GUARD ON OMNI, NOT A FIFTH MODE**, and
  /// `tui-design.md` §3 is what says so: *what was a mode is now a guard* --
  /// the same species as pane focus and the buffer condition. It changes what
  /// a key DOES without changing which mode you are in, and a `Mode::ViNormal`
  /// would have to duplicate every OMNI and MENU edge to say nothing new.
  ///
  /// Meaningless while [`App::keymap`] is `Emacs`, and
  /// `vi_normal_is_unreachable_under_the_emacs_keymap` holds that.
  pub vi_normal: bool,
}

/// One in-place edit: where it writes, and the line being edited.
///
/// **THE LINE IS THE COMPOSER'S OWN LINE EDITOR** (hv, 2026-09-15: the cursor
/// keys did nothing while editing a title). It was a bare `String` that could
/// only grow at its end, so every key but a character and Backspace was lost;
/// one editor for both lines is what lets the arrows, the emacs chords and vi's
/// normal mode mean the same thing wherever the operator is typing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldEdit {
  pub handoff: Handoff,
  pub line: super::omnibox::Omnibox,
}

impl App {
  /// An app rooted at `bottom`. **THE ONE CONSTRUCTOR, because the root is the
  /// only thing that differs between the entry points** -- `Stack::rooted_at`
  /// already says exactly that about the stack, and a third spelled-out copy of
  /// these seven fields arrived the day `explore` learned to take an address.
  pub fn rooted_at(bottom: View) -> Self {
    Self {
      stack: Stack::rooted_at(bottom),
      mode: mode::REST,
      focus: None,
      wants_detail: false,
      detail_focus: None,
      detail_scroll: 0,
      detail_rows: 0,
      note: None,
      notice: String::new(),
      project: String::new(),
      page_rows: 0,
      omnibox: Omnibox::default(),
      index: Vec::new(),
      index_owed: false,
      commands: Vec::new(),
      start: None,
      editing: None,
      keymap: keys::Keymap::default(),
      vi_normal: false,
    }
  }

  /// The reason this app opened where it did, for the info row.
  ///
  /// **`intent explore <address>` that could not land opens at the root AND
  /// SAYS WHY** (hv's fallback, ruled 2026-08-30; vc ruled that *opens at the
  /// root* contrasts with REFUSING rather than with TELLING). The notice
  /// clears on the first view change, so it survives exactly as long as the
  /// operator is looking at the place they did not ask for.
  pub fn saying(mut self, why: impl Into<String>) -> Self {
    self.notice = why.into();
    self
  }

  /// Name the project whose directory this run is browsing.
  pub fn in_project(mut self, name: impl Into<String>) -> Self {
    self.project = name.into();
    self
  }

  /// `intent explore` -- rooted where [`Stack::explore`] roots: the threads
  /// list. One home for the root; this constructor only borrows it.
  pub fn explore() -> Self {
    Self::rooted_at(Stack::explore().current().clone())
  }

  /// `intent edit <kind> <id>` -- rooted at one item.
  pub fn at_item(kind: impl Into<String>, id: impl Into<String>) -> Self {
    Self::rooted_at(View::Item {
      kind: kind.into(),
      id: id.into(),
    })
  }

  /// Run the palette command at `at` with `argument`: **THE ONE REALISER OF A
  /// COMMAND**, called by the palette's Enter and by `intent explore <view>`
  /// (hv, 2026-09-25), so opening the explorer at `/issues` and typing `/issues`
  /// in it cannot drift apart.
  pub fn run_command(&mut self, at: usize, argument: String) -> Step {
    match self.commands[at].act.clone() {
      Act::Quit => Step::Quit,
      // **THE PROJECTS LIST IS A VIEW LIKE ANY OTHER LIST** (issue 0418),
      // and already being on it is not a push, for `/threads`' reason.
      Act::Projects => {
        if self.stack.current() != &View::Projects {
          self.push(View::Projects);
        }
        Step::Continue
      }
      Act::Back => {
        self.pop_view();
        Step::Continue
      }
      // **NO ARGUMENT OPENS THE VIEW; AN ARGUMENT READS ONE VALUE.**
      // hv's own shape: `/settings` shows them in the body, and
      // `/settings editing.mode` says what that one is. The read is a
      // `Step` because the value is on disk and this module holds no
      // reader -- the same rule that makes `Land` a step.
      // **`/help` AND `/help st` ARE THE SAME ACT WITH AND WITHOUT AN
      // ARGUMENT**, which is why the argument is not a second command:
      // the page is the same view at two depths, so Backspace walks back
      // up it the way it walks back up anything else.
      Act::Help => {
        self.push(View::Help {
          of: (!argument.is_empty()).then_some(argument),
        });
        Step::Continue
      }
      Act::Settings if argument.is_empty() => {
        self.push(View::Settings);
        Step::Continue
      }
      Act::Settings => Step::ShowSetting(argument),
      // **A SEARCH IS A PUSH, NOT A LEND** (AC-21.1). It is pure state:
      // the view carries the query, the rows are read where every other
      // view's rows are read, and the whole act is driven without a
      // terminal -- which is the half `Step::Run` can never be.
      //
      // An EMPTY query pushes the pane anyway rather than refusing: the
      // pane with nothing in it is a truthful screen, and the operator is
      // one keystroke from the omnibox.
      Act::Search => {
        self.push(View::Search { query: argument });
        Step::Continue
      }
      // **NO ARGUMENT OPENS THE COLLECTION; AN ARGUMENT RUNS ITS VERB**
      // (hv, 2026-09-13). `/issues add <title>` worked while `issues` was
      // a roster entry, and taking the name for the view must not take
      // that away. A collection with no verb refuses an argument on the
      // info row, since running something the operator did not name is
      // worse than saying no.
      //
      // **ALREADY THERE IS NOT A PUSH.** `intent explore` roots at the
      // threads list, so `/threads` at the root would stack the view on
      // itself and the trail would read `/thread  <  /thread`.
      Act::Collection { kind, .. } if argument.is_empty() => {
        let view = View::Collection { kind };
        if self.stack.current() != &view {
          self.push(view);
        }
        Step::Continue
      }
      Act::Collection {
        cli: Some(verb), ..
      } => Step::Run(argv_for(&verb, &argument)),
      Act::Collection { cli: None, .. } => {
        self.notice = format!(
          "`/{}` opens the list and takes no argument",
          self.commands[at].name
        );
        Step::Continue
      }
      // **THE TABLE `intent outs` PRINTS, AS A VIEW** (ST0079 `AC-01.1`):
      // a push for `/search`'s reason, and already being there is not a
      // push, for `/threads`'. **AN ARGUMENT IS REFUSED, NEVER GUESSED AT**
      // (`AC-01.4`): the view is the bare verb, and running it narrowed
      // by something the operator did not name is worse than saying no.
      Act::Outstanding if argument.is_empty() => {
        if self.stack.current() != &View::Outstanding {
          self.push(View::Outstanding);
        }
        Step::Continue
      }
      Act::Outstanding => {
        self.notice = format!(
          "`/{}` opens the table and takes no argument",
          self.commands[at].name
        );
        Step::Continue
      }
      // **THE ESTATE, AS A VIEW** (ST0086 WP-03), for `/outstanding`'s reasons:
      // a push, already being there is not a push, and an argument is refused.
      Act::Estate if argument.is_empty() => {
        if self.stack.current() != &View::Estate {
          self.push(View::Estate);
        }
        Step::Continue
      }
      Act::Estate => {
        self.notice = format!(
          "`/{}` opens the table and takes no argument",
          self.commands[at].name
        );
        Step::Continue
      }
      // **THE NOTE IS READ WHOLE, IN THE PANE** (issue I0ffa754, hv decision
      // 174): the info row is cut at the screen's width, and a search's note is
      // longer than any screen is wide. An argument is refused for
      // `/outstanding`'s reason, and an empty info row is refused by name,
      // because a pane with nothing in it would say nothing about why.
      Act::Note if !argument.is_empty() => {
        self.notice = format!(
          "`/{}` shows the info row's note and takes no argument",
          self.commands[at].name
        );
        Step::Continue
      }
      Act::Note if self.notice.is_empty() => {
        self.notice = format!(
          "`/{}` has nothing to show: the info row holds no note",
          self.commands[at].name
        );
        Step::Continue
      }
      Act::Note => {
        self.note = Some(Detail::Contents(self.notice.clone()));
        self.detail_scroll = 0;
        Step::Continue
      }
      // **THE ARGV IS SPLIT HERE AND RUN THERE**, for the reason every
      // other act splits that way: turning a buffer into `["intent",
      // "st", "list"]` is a pure function of what was typed and is
      // driven without a terminal; lending the screen to a command that
      // prints is a side effect and is not.
      Act::Cli(verb) => Step::Run(argv_for(&verb, &argument)),
    }
  }

  /// Open the view `intent explore <view>` named, once the vocabulary is
  /// loaded. A word that names two views is refused on the info row with the
  /// choices, never guessed; the run loop calls this after it fills
  /// [`App::commands`], which is the only point both are known.
  pub fn open_start(&mut self) {
    let Some(word) = self.start.take() else {
      return;
    };
    match commands::start_view(&self.commands, &word) {
      commands::Start::At(at) => {
        let _ = self.run_command(at, String::new());
      }
      commands::Start::Ambiguous(names) => {
        self.notice = format!(
          "`{word}` names more than one view: {} -- `intent explore <view>` takes one",
          names.join(", ")
        );
      }
      commands::Start::NotAView => {
        self.notice = format!("`{word}` is not a view the explorer opens");
      }
    }
  }

  /// `intent explore <view>`: open at that view once the run starts.
  pub fn starting_at(mut self, word: impl Into<String>) -> Self {
    self.start = Some(word.into());
    self
  }

  /// Step on until the cursor is off a boundary row.
  ///
  /// **A SEPARATOR THE CURSOR CAN REST ON IS AN ITEM, WHICH IS THE ONE THING IT
  /// IS NOT.** The arrow keeps travelling in the direction it was already
  /// going, so a rule costs the operator nothing and never reverses them.
  ///
  /// It gives up rather than looping where the step stops changing anything --
  /// a rule against the end of the list. Nothing produces that today (a
  /// boundary sits BETWEEN groups, so both sides are non-empty by
  /// construction), and a cursor resting on a rule is a wart where a hang is
  /// not.
  fn past_rules(f: Focus, onward: Motion, rows: &[Row]) -> Focus {
    let mut cur = f;
    while rows.get(cur.index()).is_some_and(Row::is_rule) {
      // A SINGLE step, whatever the motion that got here was. Having landed on
      // a boundary, the question is only how to get off it -- continuing by a
      // PAGE would turn a rule under the cursor into a second page of travel
      // the operator never asked for.
      let next = cur.moved(onward, 0);
      if next.index() == cur.index() {
        break;
      }
      cur = next;
    }
    cur
  }

  /// Which motion a keystroke asks for. `None` for a key that is not a move --
  /// `Move` is offered by the map for a whole family, and the tail must not
  /// invent a direction for a member it does not recognise.
  fn motion_of(code: KeyCode) -> Option<Motion> {
    match code {
      KeyCode::Up | KeyCode::Left => Some(Motion::Back),
      KeyCode::Down | KeyCode::Right => Some(Motion::Forward),
      KeyCode::PageUp => Some(Motion::PageBack),
      KeyCode::PageDown => Some(Motion::PageForward),
      KeyCode::Home => Some(Motion::First),
      KeyCode::End => Some(Motion::Last),
      _ => None,
    }
  }

  /// The row under the cursor, if there is one.
  pub fn focused_row<'r>(&self, rows: &'r [Row]) -> Option<&'r Row> {
    self.focus.and_then(|f| rows.get(f.index()))
  }

  /// The pane the cursor is in.
  ///
  /// **DERIVED, NEVER STORED, AND THAT IS THE WHOLE INVARIANT.** The detail
  /// pane exists only while the selected row carries detail, so a STORED pane
  /// would go stale the instant the cursor moved to a row without any -- and
  /// the operator would be typing into a pane that is not on the screen, with
  /// nothing saying so. `wants_detail` records what they ASKED for; this
  /// answers what they GOT, and the two can only disagree in the safe
  /// direction.
  ///
  /// **AN OPEN NOTE HOLDS THE KEYS** (issue I0ffa754): it was opened to be read,
  /// so the arrows scroll it, and Esc and Tab are its ways out.
  pub fn pane(&self, rows: &[Row]) -> Pane {
    if self.note.is_some()
      || (self.wants_detail && self.focused_row(rows).is_some_and(Row::has_detail))
    {
      Pane::Detail
    } else {
      Pane::List
    }
  }

  /// What the detail pane shows: the note `/note` opened, else the focused
  /// row's own detail.
  ///
  /// **ONE ANSWER FOR EVERY READER OF THE PANE.** The screen draws it, the
  /// arrows scroll it and the hint names its keys. Each of them asked the
  /// focused row before the note existed, and a reader that still did would
  /// scroll or name a detail that is not on the screen.
  pub fn shown_detail<'r>(&'r self, rows: &'r [Row]) -> Option<&'r Detail> {
    self.note.as_ref().or_else(|| {
      self
        .focused_row(rows)
        .filter(|r| r.has_detail())
        .and_then(|r| r.detail.as_ref())
    })
  }

  /// Does the info row show the notice?
  ///
  /// **NOT WHILE THE PANE SHOWS THE SAME TEXT WHOLE** (issue I0ffa754): the row
  /// would repeat the note cut short, so it names the note's keys instead. Any
  /// other news still shows, so an act done with the note open is not silent.
  pub fn shows_notice(&self) -> bool {
    !self.notice.is_empty()
      && !matches!(&self.note, Some(Detail::Contents(note)) if *note == self.notice)
  }

  /// Close the note `/note` opened, if one is open. The pane goes back to the
  /// focused row's own detail from its top, because the offset was the note's.
  fn close_note(&mut self) {
    if self.note.take().is_some() {
      self.detail_scroll = 0;
    }
  }

  /// The cursor of whichever pane is active.
  pub fn cursor(&self, rows: &[Row]) -> Option<Focus> {
    match self.pane(rows) {
      Pane::List => self.focus,
      Pane::Detail => self.detail_focus,
    }
  }

  /// `Tab`: cross to the other pane, if there is one.
  ///
  /// **A TAB WITH NOWHERE TO GO CHANGES NOTHING** -- the same rule as an
  /// unbound key, and for the same reason: a self-loop that silently absorbs
  /// the keystroke teaches the operator the key does not work rather than that
  /// this row has no detail.
  fn cross_panes(&mut self, rows: &[Row]) {
    // **TAB LEAVES THE NOTE FOR THE LIST, AND THE NOTE CLOSES** (issue
    // I0ffa754): it is no row's detail, so no row crosses back to it.
    if self.note.is_some() {
      self.close_note();
      self.wants_detail = false;
      return;
    }
    let Some(row) = self.focused_row(rows).filter(|r| r.has_detail()) else {
      return;
    };
    if self.wants_detail {
      self.wants_detail = false;
    } else {
      self.wants_detail = true;
      // A row list gets a cursor; a reading keeps where it was scrolled to.
      if let Some(super::layout::Detail::Rows(detail)) = &row.detail {
        self.detail_focus = Focus::first(detail.len());
      }
    }
  }

  /// Feed one keystroke.
  ///
  /// **`rows` IS AN ARGUMENT BECAUSE THE MACHINE DECLARES AN AMBIGUITY ONLY A
  /// ROW CAN SETTLE.** `tui-design.md` section 3 gives `OMNI + Enter` three
  /// arms -- descend for a door row, FIELD for an editable one, EMBED for a
  /// prose one -- and [`mode::step`] picks between them with `.find()`, which
  /// is TABLE ORDER. The machine's own test says as much in its message.
  /// Passing the rows in is what lets [`mode::arm`] answer from the declared
  /// discriminator instead.
  ///
  /// **AND `self.omnibox` IS THE OTHER HALF OF THE SAME STORY.** Since `NAV`
  /// folded into the composer, the machine's edges no longer distinguish
  /// *acting on the match list* from *acting on the body*; the buffer does.
  /// Every guard below is that one fact asked at a different keystroke.
  pub fn on_key(&mut self, key: KeyEvent, rows: &[Row]) -> Step {
    // **`Tab` IS A PANE GUARD AND NOT A MODE TRIGGER**, which [`super::keys`]
    // declares by refusing it one. It is answered here, ahead of the machine,
    // because the machine has nothing to say about it -- and only while the
    // composer is EMPTY, because that is when the operator is browsing the
    // body. With a query typed the panes are behind a dropdown, and in FIELD
    // the keyboard belongs to a buffer and in EMBED to the child.
    if self.mode == Mode::Omni
      && self.omnibox.is_empty()
      && matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
    {
      self.cross_panes(rows);
      return Step::Continue;
    }
    // Not a key we bind. **Nothing happens -- not a self-loop, nothing.**
    let Some(mut trigger) = keys::trigger(self.mode, key) else {
      return Step::Continue;
    };
    // **THE BUFFER GUARD, ONE RULE ASKED OF TWO KEYS** (`tui-design.md` §3).
    // Mid-query, `/` is a character -- `intent:///threads/ST0056` is a legal
    // spelling -- and `Backspace` deletes one rather than walking up the
    // model. The keymap
    // cannot see the buffer, so it offers the mode-significant trigger and
    // this downgrades it. **They are guarded TOGETHER on purpose**: two keys
    // sharing one rule should not grow two copies of it.
    if self.mode == Mode::Omni && !self.omnibox.is_empty() && matches!(trigger, "/" | "Back") {
      trigger = "Typing";
    }

    // **THE SAME GUARD, FOR THE SAME REASON, OVER THE OTHER TWO KEYS.** `Home`
    // and `End` mean the ends of the LIST while the composer is empty and the
    // ends of the LINE once there is one -- see `keys`. Written separately from
    // the line above rather than folded into it because the condition is
    // genuinely different: that one keys on the TRIGGER alone, this one needs
    // the keystroke, since `Move` also carries the arrows and the pages and
    // NEITHER of those may be downgraded.
    //
    // **MENU IS INCLUDED AND OMNI'S GUARD ABOVE IS NOT.** The palette's sigil
    // means its buffer is never empty, so this always fires there -- which is
    // what keeps one rule from reading two ways in the two modes that share the
    // composer.
    if matches!(self.mode, Mode::Omni | Mode::Menu)
      && !self.omnibox.is_empty()
      && trigger == "Move"
      && matches!(key.code, KeyCode::Home | KeyCode::End)
    {
      trigger = "Typing";
    }

    // **VI'S NORMAL MODE, ONE GUARD OVER TWO MODES AND TWO KEYS.** Placed
    // beside the buffer guard because it is the same species -- `tui-design.md`
    // §3: *what was a mode is now a guard* -- and answered here rather than in
    // each mode's block because OMNI and MENU share the composer, so a copy
    // apiece would drift the first time one of them learned something.
    //
    // **ESC KEEPS WALKING TOWARD REST, WHICH IS WHY IT CAN CARRY THIS.** §3's
    // invariant is that repeated Esc always terminates; normal mode is one step
    // CLOSER to rest than insert, so the first press leaves insert and the
    // second does what Esc always did -- clear the query, or close the palette.
    // Two presses, still terminating, no second job for the key.
    if self.keymap == keys::Keymap::Vi && matches!(self.mode, Mode::Omni | Mode::Menu | Mode::Field)
    {
      if trigger == "Esc" && !self.vi_normal {
        self.vi_normal = true;
        return Step::Continue;
      }
      if trigger == "Typing" && self.vi_normal {
        self.vi_key(key);
        return Step::Continue;
      }
      // Any other trigger in normal mode is the mode's own business -- Enter
      // runs, `/` opens the palette -- and it ends the normal-mode detour, so
      // the operator is never returned to a composer that swallows letters.
      self.vi_normal = false;
    }

    // The composer's own triggers, resolved before the generic tail because
    // each needs the keystroke or the match list, which the machine never sees.
    //
    // **`Typing` IS UNCONDITIONAL; `Move` AND `Enter` ARE GUARDED ON THE
    // BUFFER.** An empty composer means the operator is browsing, so those two
    // belong to the ROW and fall through to the tail; with a query typed they
    // belong to the match list and are answered here.
    if self.mode == Mode::Omni {
      match trigger {
        "Typing" => {
          self.edit_line(key);
          return Step::Continue;
        }
        // **`/` SEEDS THE COMPOSER WITH THE SIGIL AND OPENS THE PALETTE.**
        // Reached only on an empty buffer, since the guard above turned a
        // mid-query slash into a character. The sigil STAYS in the buffer:
        // it is what tells the operator which vocabulary is being searched,
        // and it gives Backspace an exit that needs no special case.
        "/" => {
          self.omnibox.type_char(commands::SIGIL);
          // The sigil is a prompt, not content: bulk edits stop at it.
          self.omnibox.set_floor(1);
          self.mode = Mode::Menu;
          return Step::Continue;
        }
        // **ESC CLEARS THE QUERY, AND ON AN EMPTY COMPOSER IT CLOSES THE NOTE**
        // (issue I0ffa754). With no note open it changes nothing, because you
        // are already home. Each press is one step nearer rest, so repeated Esc
        // still ends: the query first, then the note, then nothing. It never
        // navigates: popping the stack is `Back`'s job, and the collapse
        // deliberately did not overload Esc with it.
        "Esc" => {
          if self.omnibox.is_empty() {
            self.close_note();
          } else {
            self.omnibox.clear();
          }
          return Step::Continue;
        }
        "Move" if !self.omnibox.is_empty() => {
          let Some(m) = Self::motion_of(key.code) else {
            return Step::Continue;
          };
          let n = self.match_count();
          self.omnibox.pick_screen(m, n, self.page_rows);
          return Step::Continue;
        }
        "Enter" if !self.omnibox.is_empty() => {
          let m = super::omnibox::matches(&self.index, &self.omnibox.buffer, MATCH_CAP);
          let go = self.omnibox.go(&self.index, &m);
          // **THE COMPOSER IS WHERE YOU ALREADY ARE, SO GOING SOMEWHERE DOES
          // NOT LEAVE IT.** The machine's edge is `OMNI + Enter -> OMNI`; the
          // old `= Mode::Omni` here was the operator being moved off the input
          // by a successful navigation, which is exactly what the one-home
          // ruling retired. Quit is the one exception and it is not a mode.
          return match go {
            Go::Nothing => Step::Continue,
            Go::Quit => Step::Quit,
            Go::UnknownCommand(c) => {
              self.notice = format!("unknown command `:{c}` -- `/` opens the menu");
              Step::Continue
            }
            Go::Pick(view) => {
              self.omnibox.clear();
              self.push(view);
              Step::Continue
            }
            Go::Spelling(s) => Step::Land(s),
          };
        }
        _ => {}
      }
    }

    // **THE PALETTE: ONE INPUT, A SECOND VOCABULARY.** It reuses the
    // composer's own buffer and pick because it IS the composer -- the sigil
    // is what says which vocabulary is being searched, and sharing the input
    // is why `/qu` and `56` cannot drift into feeling like two programs.
    //
    // **EVERY TRIGGER MENU DECLARES IS ANSWERED HERE AND RETURNS.** That is
    // load-bearing rather than tidy: the generic `Move` handler at the tail
    // moves the BODY cursor, so a MENU trigger falling through to it scrolls
    // the list invisibly behind the palette. That is exactly what hv drove
    // into -- arrows in the menu appearing to do nothing while silently
    // moving something else.
    if self.mode == Mode::Menu {
      match trigger {
        "Typing" => {
          self.edit_line(key);
          // **ERASING THE SIGIL LEAVES THE PALETTE**, which is why MENU needs
          // no exit key of its own and why `Back` was retired from its edges.
          if commands::query_of(&self.omnibox.buffer).is_none() {
            self.omnibox.clear();
            self.mode = Mode::Omni;
          }
          return Step::Continue;
        }
        "Move" => {
          let Some(m) = Self::motion_of(key.code) else {
            return Step::Continue;
          };
          let n = self.palette().len();
          self.omnibox.pick_screen(m, n, self.page_rows);
          return Step::Continue;
        }
        "Enter" => {
          let hits = self.palette();
          let picked = self.omnibox.picked(hits.len()).map(|p| hits[p].entry);
          // **THE ARGUMENT IS TAKEN BEFORE THE BUFFER IS CLEARED**, which is
          // the whole reason it is read here rather than carried on the `Act`.
          let argument = commands::argument_of(&self.omnibox.buffer).to_string();
          self.omnibox.clear();
          self.mode = Mode::Omni;
          let Some(at) = picked else {
            return Step::Continue;
          };
          return self.run_command(at, argument);
        }
        "Esc" | "Cancel" | "/" => {
          self.omnibox.clear();
          self.mode = Mode::Omni;
          return Step::Continue;
        }
        _ => {}
      }
    }

    // FIELD collects into the in-flight edit; commit and discard are the two
    // declared exits and both carry their outcome with them.
    if self.mode == Mode::Field {
      match trigger {
        "Typing" => {
          // **AN IN-PLACE EDIT IS EDITED BY THE COMPOSER'S OWN LINE EDITOR**
          // (hv, 2026-09-15): the arrows, Home/End and the emacs chords reach
          // this line through the one dispatcher, and vi's normal mode through
          // the guard above.
          if self.editing.is_some() {
            self.edit_line(key);
          }
          return Step::Continue;
        }
        "Enter" => {
          self.mode = Mode::Omni;
          return match self.editing.take() {
            Some(edit) => Step::WriteField(edit.handoff, edit.line.buffer),
            None => Step::Continue,
          };
        }
        "Esc" => {
          self.mode = Mode::Omni;
          if let Some(edit) = self.editing.take() {
            self.notice = format!("{} unchanged -- edit discarded", edit.handoff.field);
          }
          return Step::Continue;
        }
        _ => {}
      }
    }

    // The machine says nothing about this trigger from this mode. Same rule --
    // and `arm` says nothing for an ambiguity no row kind resolves, which is
    // the same answer for the same reason.
    let row_kind = self
      .focused_row(rows)
      .map(|r| r.kind.as_str())
      .unwrap_or("");
    let Some(next) = mode::arm(&mode::steps(self.mode, trigger), row_kind) else {
      return Step::Continue;
    };

    // **DESCENT IS THE DOOR'S, AND THE DOOR IS DECLARED ON THE ROW** --
    // `tui-design.md` §6: *a row's door is DECLARED on the row, not inferred
    // from its kind*. Enter resolving back to OMNI means the row claims
    // descent; a door-less button descends nowhere, visibly, rather than
    // guessing. Reached only on an empty composer, since a typed query
    // answered Enter above.
    if self.mode == Mode::Omni && trigger == "Enter" && next == Mode::Omni {
      // **A SETTING ROW PICKS ITS NEXT DECLARED VALUE**, which is the door
      // arm's other claimant -- `mode::BY_ROW_KIND` says why the two share it.
      // Ahead of the door because a setting row has no door, and falling
      // through would tell the operator it *opens nothing yet* while sitting
      // on the one screen whose rows are all actionable.
      if let Some(row) = self.focused_row(rows).filter(|r| r.kind == "setting") {
        // **THE DECLARATION DECIDES, AND A ROW IT DOES NOT CARRY IS REFUSED.**
        // The rows come from the allow-list, so this cannot fire today; it is
        // here because the day something else renders a `setting` row, the
        // failure must be a refusal and not a write to an undeclared key.
        let Some(setting) = intentsvcs::settings::find(&row.name) else {
          self.notice = format!("`{}` is not a declared setting", row.name);
          return Step::Continue;
        };
        return Step::SetSetting {
          path: row.name.clone(),
          value: setting.next_after(&row.value).to_string(),
        };
      }
      // **ENTER ON A `label` IS A DECLARED NO-OP, STATED AFFIRMATIVELY.** A
      // label is reference text -- the `/help` page is nothing else -- so there
      // is no door to open and there never will be one. It claims the door arm
      // in `mode::BY_ROW_KIND` precisely so it does NOT fall through to the
      // default, which is FIELD and would open a collector over a row nothing
      // can write; and it returns here rather than reaching the message below,
      // because *this row opens nothing YET* promises a future that is not
      // coming. Same shape as section 3's Esc-on-an-empty-composer: the no-op
      // is the behaviour, not a case nobody got round to.
      if self.focused_row(rows).is_some_and(|r| r.kind == "label") {
        return Step::Continue;
      }
      match self.focused_row(rows).and_then(|r| r.door.clone()) {
        Some(view) => self.push(view),
        // **IN THE SEARCH PANE A DOORLESS HIT IS A FILE, AND ENTER OPENS IT**
        // (AC-21.2). Every other view's doorless row opens nothing because
        // there is nothing to open; a hit always names something real, so
        // *this row opens nothing yet* would be false here -- and it is the row
        // kind that decides, never a list of view kinds, which is the rule the
        // row's `door` field exists to keep.
        None
          if matches!(self.stack.current(), View::Search { .. })
            && self.focused_row(rows).is_some_and(|r| !r.name.is_empty()) =>
        {
          let path = self
            .focused_row(rows)
            .map(|r| r.name.clone())
            .unwrap_or_default();
          return Step::OpenFile(path);
        }
        None => self.notice = "this row opens nothing yet".to_string(),
      }
      return Step::Continue;
    }

    // **AN IN-PLACE EDIT OPENS ON THE RAW VALUE, NOT THE ROW'S RENDERING** --
    // same reason, same door as the $EDITOR handoff: the display value may be
    // truncated or derived, and an editor seeded from a rendering writes the
    // rendering back. Item views only, exactly like EMBED below.
    if next == Mode::Field && self.mode == Mode::Omni && trigger == "Enter" {
      let (Some(View::Item { kind, id }), Some(row)) = (
        Some(self.stack.current().clone()).filter(|v| matches!(v, View::Item { .. })),
        self.focused_row(rows),
      ) else {
        return Step::Continue;
      };
      // **A ROW ITS FORM MARKS NOT EDITABLE OPENS NO EDIT**: the store would
      // refuse the write, so the edit would be a promise the surface cannot
      // keep. The info row says why instead.
      if !row.editable {
        self.notice = format!("`{}` is not editable", row.title);
        return Step::Continue;
      }
      // **THE EDIT IS DRAWN IN THE LIST, SO THE KEYS GO THERE** (hv's drive,
      // 2026-09-15, issue 0399). Started from the pane, a one-line edit left
      // the keys in a pane showing one line that could not scroll: after Esc
      // the arrows did nothing and the explorer read as locked.
      self.wants_detail = false;
      self.mode = Mode::Field;
      return Step::ReadField(Handoff {
        kind,
        id,
        field: row.name.clone(),
      });
    }

    // **THE HANDOFF LEAVES AS A REQUEST AND CHANGES NOTHING ELSE.** It needs a
    // field to write back to, so it can only be asked for on an ITEM view; a
    // prose row cannot occur anywhere else, and a realiser that guessed an
    // address here would write to whatever it guessed.
    if next == Mode::Embed && self.mode == Mode::Omni {
      let (Some(View::Item { kind, id }), Some(row)) = (
        Some(self.stack.current().clone()).filter(|v| matches!(v, View::Item { .. })),
        self.focused_row(rows),
      ) else {
        return Step::Continue;
      };
      let name = row.name.clone();
      let artefact = row.kind == "artefact";
      self.mode = next;
      // **THE ROW KIND DECIDES, AND IT IS THE SAME FACT `mode::arm` ALREADY
      // USED TO GET HERE.** Both kinds claim `Embed` in `BY_ROW_KIND`; what
      // differs is what the editor is handed, which is the design's own split.
      return if artefact {
        Step::Open { kind, id, name }
      } else {
        Step::Hand(Handoff {
          kind,
          id,
          field: name,
        })
      };
    }

    // **POPPING THE VIEW STACK IS `Back`'s JOB AND ONLY `Back`'s** since the
    // omnibox machine: Esc means *the other home mode* now, so Backspace is
    // the one key that walks up the model. At the root it is a no-op rather
    // than a quit -- `tui-design.md` §3 retired the accident.
    if self.mode == Mode::Omni && trigger == "Back" {
      self.pop_view();
      return Step::Continue;
    }

    // **DIRECTION IS THE APP'S BUSINESS AND THE MACHINE'S IGNORANCE IS
    // DELIBERATE.** `EDGES` says OMNI + Move stays in OMNI, and that is all
    // it should say: up and down are the same MODE transition and different
    // motions, so folding direction into the trigger vocabulary would put four
    // near-identical self-loops in a table whose whole value is being readable
    // as a graph. The app has the keystroke and reads it here.
    if trigger == "Move" {
      let Some(motion) = Self::motion_of(key.code) else {
        return Step::Continue;
      };
      let page = self.page_rows;
      let step = |f: Focus| f.moved(motion, page);
      // **THE ARROWS MOVE THE PANE THE CURSOR IS IN**, which is the whole
      // meaning of section 4's *move within the focused pane*.
      match self.pane(rows) {
        // **THE DETAIL PANE'S PAGE IS THE DETAIL PANE'S HEIGHT, TAKEN FROM THE
        // FUNCTION THAT SIZES IT.** `divide` caps the lower pane at half the
        // body, so paging it by the BODY's height would overshoot by exactly
        // two in the only case it can scroll at all -- and land clamped, so
        // `PageDown` would quietly behave as `End` and look like it worked.
        // Asking `divide` rather than halving `page_rows` keeps one home for
        // how the split is sized.
        Pane::Detail => match self.shown_detail(rows) {
          // **A READING SCROLLS AND STOPS AT ITS ENDS** (issue 0399): the pane is
          // half the body, and the text is as long as the last frame drew it.
          Some(super::layout::Detail::Contents(_)) => {
            let (_, pane) = super::layout::divide(self.page_rows, self.detail_rows);
            self.detail_scroll =
              super::focus::scrolled(self.detail_scroll, motion, pane, self.detail_rows);
          }
          detail => {
            let shown = match detail {
              Some(super::layout::Detail::Rows(d)) => d.len(),
              _ => 0,
            };
            let (_, pane) = super::layout::divide(self.page_rows, shown);
            self.detail_focus = self.detail_focus.map(|f| f.moved(motion, pane));
          }
        },
        Pane::List => {
          self.focus = self
            .focus
            .map(step)
            .map(|f| Self::past_rules(f, motion.onward(), rows));
          // **LEAVING THE ROW LEAVES ITS PANE.** The detail belonged to the row
          // that opened it, so carrying the request onto the next row would
          // reopen a pane over somebody else's detail -- or over none.
          self.wants_detail = false;
          self.detail_focus = None;
          self.detail_scroll = 0;
        }
      }
    }

    self.mode = next;
    Step::Continue
  }

  /// How many entries the current buffer matches, for the pick's bounds.
  pub fn match_count(&self) -> usize {
    super::omnibox::matches(&self.index, &self.omnibox.buffer, MATCH_CAP).len()
  }

  /// The commands the current palette query hits, best first.
  ///
  /// **ONE FUNCTION, because three callers need the SAME list**: the pick's
  /// bounds, the command Enter runs, and the dropdown the operator is reading.
  /// If Enter recomputed the hits differently from the renderer, it would run
  /// whichever command the two happened to disagree about -- and the operator
  /// would have watched a correct list the whole time.
  pub fn palette(&self) -> Vec<super::omnibox::Match> {
    let query = commands::query_of(&self.omnibox.buffer).unwrap_or("");
    commands::matches(&self.commands, query, MATCH_CAP)
  }

  /// Apply one editing keystroke to the line being edited: the composer's, or an
  /// in-place edit's while FIELD holds the keyboard.
  ///
  /// **ONE DISPATCHER FOR BOTH VOCABULARIES.** OMNI and MENU collect into the
  /// same buffer, so the editing keymap is applied in one place rather than
  /// copied into each mode's `Typing` arm -- where the two copies would drift
  /// the first time a binding was added to one of them.
  ///
  /// **AN UNKNOWN CHORD DOES NOTHING RATHER THAN TYPING ITSELF.** `keys::edit`
  /// answers `None` for a control chord it does not bind, and this returns.
  /// Before it existed, `C-a` inserted an `a`, which is the defect hv drove
  /// into: a key that appears to be understood and quietly means something
  /// else.
  fn edit_line(&mut self, key: KeyEvent) {
    if let Some(action) = keys::edit(key) {
      self.apply_edit(action);
    }
  }

  /// One vi normal-mode keystroke.
  ///
  /// **AN UNBOUND KEY IN NORMAL MODE CHANGES NOTHING** -- the same rule as an
  /// unbound key anywhere else here, and the whole point of a normal mode: a
  /// stray letter must not reach the buffer, or the operator ends up with an
  /// address they cannot account for.
  fn vi_key(&mut self, key: KeyEvent) {
    let Some(action) = keys::vi(key) else {
      return;
    };
    match action {
      keys::Vi::Act(e) => self.apply_edit(e),
      keys::Vi::Insert(e) => {
        if let Some(e) = e {
          self.apply_edit(e);
        }
        self.vi_normal = false;
      }
    }
  }

  /// Apply one buffer action. **ONE HOME FOR THE ACTIONS, TWO KEYMAPS ABOVE
  /// IT** -- emacs and vi differ in which key means what, never in what the
  /// buffer can do, so the second keymap arrived without a second copy of this.
  fn apply_edit(&mut self, action: keys::Edit) {
    let line = self.line_mut();
    match action {
      keys::Edit::Insert(c) => line.type_char(c),
      keys::Edit::Backspace => line.erase(),
      keys::Edit::DeleteForward => line.delete_forward(),
      keys::Edit::Home => line.home(),
      keys::Edit::End => line.end(),
      keys::Edit::Left => line.left(),
      keys::Edit::Right => line.right(),
      keys::Edit::WordForward => line.word_forward(),
      keys::Edit::WordBack => line.word_back(),
      keys::Edit::KillToEnd => line.kill_to_end(),
      keys::Edit::KillToStart => line.kill_to_start(),
      keys::Edit::KillWordBack => line.kill_word_back(),
    }
  }

  /// The line the editing keys act on: an in-place edit's while FIELD holds the
  /// keyboard, the composer's otherwise.
  fn line_mut(&mut self) -> &mut super::omnibox::Omnibox {
    match (self.mode, self.editing.as_mut()) {
      (Mode::Field, Some(edit)) => &mut edit.line,
      _ => &mut self.omnibox,
    }
  }

  /// Pop the view stack. **ONE HOME for an act two doors reach** -- the `Back`
  /// trigger and the palette's own `back` command -- because a second copy is
  /// how the scroll reset gets forgotten in one of them.
  fn pop_view(&mut self) {
    self.stack.pop();
  }

  /// Point the cursor at a view of `n` rows.
  ///
  /// **A ROW COUNT CHANGE RESETS THE CURSOR RATHER THAN CLAMPING IT**, for the
  /// reason the design gives for the scroll: *a row index means nothing once
  /// the row set changes*. Clamping keeps a number that no longer refers to
  /// anything the operator chose.
  pub fn point_at(&mut self, n: usize) {
    self.focus = Focus::first(n);
    self.wants_detail = false;
    self.detail_focus = None;
    self.detail_scroll = 0;
    self.note = None;
  }

  /// Re-read the same view: keep the cursor where the operator left it.
  ///
  /// **THE DESIGN RESETS THE CURSOR WITH THE VIEW, AND THIS IS NOT A NEW VIEW.**
  /// `tui-design.md` section 6: *a row index means nothing once the row set
  /// changes* -- which is a statement about the row SET, not about the model
  /// behind it. Saving a field and being returned to the top of the form is the
  /// sort of thing that makes an operator stop using a form.
  pub fn refocus(&mut self, n: usize) {
    match self
      .focus
      .map(Focus::index)
      .and_then(|at| Focus::first(n)?.at(at))
    {
      Some(kept) => self.focus = Some(kept),
      None => self.point_at(n),
    }
  }

  /// The same view re-read because the store moved under it (issue 0520):
  /// keep the cursor on the row it was on, found by the row's NAME.
  ///
  /// **BY NAME AND NOT BY POSITION, BECAUSE NOBODY PRESSED A KEY.**
  /// [`App::refocus`] keeps the position, which is right after the operator's
  /// own save. A write from elsewhere is different: a new issue or thread sorts
  /// ABOVE the rows already listed, so the same position is a different entity
  /// and Enter would open one the operator never chose. The name is the row's
  /// identity (see [`Row::new`]), and where a view repeats a name the nearest
  /// one wins. A row that is gone falls back to [`App::refocus`].
  ///
  /// **THE DETAIL PANE KEEPS ITS CURSOR ONLY WHILE IT STILL NAMES A ROW**,
  /// because a criterion added or removed under it changes how many there are.
  pub fn follow(&mut self, before: &[Row], after: &[Row]) {
    let kept = self.focus.and_then(|focus| {
      let name = &before.get(focus.index())?.name;
      let (at, _) = after
        .iter()
        .enumerate()
        .filter(|(_, row)| &row.name == name)
        .min_by_key(|(at, _)| at.abs_diff(focus.index()))?;
      Focus::first(after.len())?.at(at)
    });
    match kept {
      Some(focus) => self.focus = Some(focus),
      None => self.refocus(after.len()),
    }
    if let (Some(detail), Some(super::layout::Detail::Rows(rows))) = (
      self.detail_focus,
      self.focused_row(after).and_then(|row| row.detail.as_ref()),
    ) {
      self.detail_focus =
        Focus::first(rows.len()).map(|first| first.at(detail.index()).unwrap_or(first));
    }
  }

  /// Whether the loop may catch up with the store now (issue 0520).
  ///
  /// **NOT WHILE AN EDIT IS OPEN.** The store's compare-and-swap judges a
  /// write against the record the edit started from, and a catch-up moves that
  /// record: an edit made against what the operator saw would then overwrite a
  /// change they never saw, rather than being refused.
  pub fn may_catch_up(&self) -> bool {
    self.editing.is_none() && !matches!(self.mode, Mode::Field | Mode::Embed)
  }

  /// Whether this view is re-read when the store moves under it.
  ///
  /// **EVERY VIEW BUT THE SEARCH PANE.** Its answer comes from a query that
  /// reconciles and writes the index, and its freshness line (AC-21.1) says how
  /// current that answer is. It is re-run when the operator enters it, and a
  /// tick does not re-run it under them.
  pub fn view_follows_the_store(&self) -> bool {
    !matches!(self.stack.current(), View::Search { .. })
  }

  /// Whether this view is re-read on a clock as well (ST0086 WP-03).
  ///
  /// **THE ESTATE ALONE**: it is the one view whose source is not a store, so
  /// nothing tells the loop it moved.
  pub fn view_follows_the_clock(&self) -> bool {
    matches!(self.stack.current(), View::Estate)
  }

  /// Whether the omnibox may take new entities now: only while no query is
  /// typed, so the dropdown never changes under its pick.
  pub fn may_reindex(&self) -> bool {
    self.omnibox.buffer.is_empty()
  }

  /// The loop read the field: the edit is live, seeded with the RAW value.
  pub fn begin_edit(&mut self, handoff: Handoff, value: String) {
    let mut line = super::omnibox::Omnibox::default();
    line.buffer = value;
    line.end();
    self.editing = Some(FieldEdit { handoff, line });
  }

  /// The read refused, so the edit never opened: back to the composer with
  /// the refusal standing where the operator is looking. **A field that cannot
  /// open must not present a collector**, or typing goes somewhere nothing
  /// will ever write.
  pub fn abort_edit(&mut self, why: String) {
    self.editing = None;
    self.mode = Mode::Omni;
    self.notice = why;
  }

  /// The child that owned the terminal has gone.
  ///
  /// **THE MACHINE SAYS WHERE THIS LANDS, NOT THIS FUNCTION.** `EMBED +
  /// ChildExit -> OMNI` is a declared edge with the note *read the file
  /// back*; spelling `self.mode = Mode::Omni` here would be a second copy of
  /// a transition the table already owns.
  pub fn child_exited(&mut self) {
    if let Some(next) = mode::step(self.mode, "ChildExit") {
      self.mode = next;
    }
  }

  /// Descend into `view`. Cursor and scroll reset with the view, *because a row
  /// index means nothing once the row set changes*.
  pub fn push(&mut self, view: View) {
    self.stack.push(view);
  }
}

#[cfg(test)]
mod tests {
  use super::super::nav::Stack;
  use super::*;
  use crossterm::event::{KeyCode, KeyModifiers};

  fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
  }

  fn esc() -> KeyEvent {
    key(KeyCode::Esc)
  }

  /// Every keymap the composer can be in.
  const EVERY_KEYMAP: &[keys::Keymap] = &[keys::Keymap::Emacs, keys::Keymap::Vi];

  /// Every mode UNDER EVERY KEYMAP, so the walks below start from all of them
  /// rather than from the rest state that trivially satisfies everything.
  ///
  /// **THE KEYMAP JOINED THE CORPUS THE DAY VI LANDED, AND THAT IS THE POINT.**
  /// vi's normal mode is a guard on Esc -- the very key the walk below is about
  /// -- so a corpus that ran only under emacs would have gone on proving the
  /// escape property for half the operators.
  fn from_every_mode(depth: usize) -> Vec<App> {
    let mut out = Vec::new();
    for &keymap in EVERY_KEYMAP {
      for &m in Mode::ALL {
        let mut a = App::explore();
        for i in 0..depth {
          a.push(View::Collection {
            kind: format!("k{i}"),
          });
        }
        a.mode = m;
        a.keymap = keymap;
        out.push(a);
      }
    }
    out
  }

  #[test]
  fn the_corpus_covers_every_mode_every_keymap_and_more_than_one_depth() {
    assert!(
      Mode::ALL.len() > 1,
      "one mode makes every walk below trivial"
    );
    assert!(
      EVERY_KEYMAP.len() > 1,
      "one keymap makes the keymap half of every walk below trivial"
    );
    assert_eq!(
      from_every_mode(3).len(),
      Mode::ALL.len() * EVERY_KEYMAP.len()
    );
    assert_eq!(from_every_mode(3)[0].stack.depth(), 4);
  }

  /// **THE PROPERTY THAT MAKES A MODAL UI SAFE TO BE LOST IN**, restated for
  /// the omnibox machine: from anywhere, one Esc lands in a HOME mode and
  /// further presses stay inside the pair -- **and no number of them ever
  /// quits**, because `tui-design.md` §3 retired the accident. The walk is
  /// bounded and driven from every mode at several depths.
  #[test]
  fn repeated_esc_reaches_home_and_never_quits() {
    // **THE EXEMPTION IS READ FROM THE MACHINE, NEVER RETYPED HERE.** EMBED is
    // exempt because a child process owns the keyboard, and that fact is
    // already declared once in `mode::ESC_NOT_OURS`. A second copy here would
    // go on exempting EMBED after the machine stopped needing it -- and would
    // exempt whatever else somebody added there without this walk noticing.
    let exempt: Vec<Mode> = mode::ESC_NOT_OURS.iter().map(|(m, _)| *m).collect();
    assert!(
      !exempt.is_empty(),
      "no mode is exempt, so the second half asserts nothing"
    );
    let mut walked = 0usize;
    for depth in 0..4 {
      for mut app in from_every_mode(depth) {
        let started_in = app.mode;
        if exempt.contains(&started_in) {
          // Load-bearing rather than skipped: the exempt mode must ACTUALLY
          // trap, or the exemption is forgiving something that is not there.
          let budget = Mode::ALL.len() + depth + 4;
          for _ in 0..budget {
            assert_eq!(
              app.on_key(esc(), &[]),
              Step::Continue,
              "{started_in:?} is declared exempt from owning its escape, and Esc left it anyway \
               -- the exemption is now forgiving a mode that does not need it"
            );
          }
          continue;
        }
        // **VI SPENDS ONE PRESS LEAVING INSERT, AND THE ALLOWANCE IS DERIVED
        // FROM THE KEYMAP RATHER THAN WRITTEN AS A NUMBER THAT COVERS BOTH.**
        // §3's invariant is that repeated Esc always TERMINATES, not that it
        // does so in one press; normal mode is one step closer to rest, so
        // under vi the walk settles one press later. Widening the emacs
        // allowance to match would have stopped saying anything about emacs.
        let free = if app.keymap == keys::Keymap::Vi { 2 } else { 1 };
        let budget = Mode::ALL.len() + depth + 4;
        for press in 0..budget {
          assert_eq!(
            app.on_key(esc(), &[]),
            Step::Continue,
            "Esc press {press} from {started_in:?} at depth {depth} quit -- quitting is an act, \
             never an accident"
          );
          assert!(
            press < free || mode::HOME.contains(&app.mode),
            "Esc press {press} from {started_in:?} under {:?} left home for {:?} -- the walk \
             settles within {free} press(es) and stays there",
            app.keymap,
            app.mode
          );
        }
        assert!(
          !app.vi_normal || app.keymap == keys::Keymap::Vi,
          "the emacs keymap ended the walk in vi's normal mode"
        );
        assert!(
          mode::HOME.contains(&app.mode),
          "the walk from {started_in:?} ended outside home in {:?}",
          app.mode
        );
        walked += 1;
      }
    }
    assert!(
      walked > 0,
      "every mode was exempt, so this test asserted nothing"
    );
  }

  /// EMBED is the exception the design states rather than hides: the child owns
  /// the keyboard, so Esc does NOT walk out of it. Asserted so that the walk
  /// above cannot quietly start passing for the wrong reason if EMBED ever
  /// loses its forwarding.
  #[test]
  fn esc_inside_embed_is_forwarded_and_does_not_leave_the_mode() {
    let mut app = App::explore();
    app.mode = Mode::Embed;
    assert_eq!(app.on_key(esc(), &[]), Step::Continue);
    assert_eq!(
      app.mode,
      Mode::Embed,
      "Esc left EMBED, but the child owns that key"
    );
  }

  /// **NOT "STAYS IN THE SAME MODE" -- CHANGES NOTHING.** A realiser that
  /// treated an unbound key as a self-loop would silently absorb every input the
  /// table forgot.
  #[test]
  fn an_unbound_key_changes_nothing_at_all() {
    let unbound = [
      KeyCode::F(5),
      KeyCode::Insert,
      KeyCode::PageUp,
      KeyCode::Home,
    ];
    let mut touched = 0usize;
    for mut app in from_every_mode(2) {
      for code in unbound {
        if keys::trigger(app.mode, key(code)).is_some() {
          continue; // bound here; a different test's business
        }
        let before = app.clone();
        assert_eq!(app.on_key(key(code), &[]), Step::Continue);
        assert_eq!(
          app, before,
          "{code:?} changed the app in {:?} and binds to nothing",
          app.mode
        );
        touched += 1;
      }
    }
    assert!(
      touched > 0,
      "every key swept was bound, so this test asserted nothing"
    );
  }

  /// **QUIT IS `:q`, TYPED, AND NOTHING ELSE THE APP SEES** -- `Ctrl-C` is
  /// the realiser's own intercept and never reaches `on_key`. Driven at depth
  /// so the act works from anywhere, not only at a root the operator may not
  /// be standing on.
  #[test]
  fn quit_is_the_typed_act_and_works_from_any_depth() {
    for depth in [0usize, 3] {
      let mut app = App::explore();
      for i in 0..depth {
        app.push(View::Collection {
          kind: format!("k{i}"),
        });
      }
      // **TYPED STRAIGHT INTO THE COMPOSER, WHICH IS THE WHOLE POINT OF ONE
      // HOME.** This used to press `:` from NAV to SEED the omnibox and then
      // assert the seed had landed -- a mode change carrying a character. With
      // the composer always holding the keyboard there is no seed step to
      // assert: the characters simply arrive.
      assert_eq!(app.on_key(key(KeyCode::Char(':')), &[]), Step::Continue);
      assert_eq!(app.mode, Mode::Omni, "typing must not move the operator");
      assert_eq!(app.on_key(key(KeyCode::Char('q')), &[]), Step::Continue);
      assert_eq!(
        app.on_key(key(KeyCode::Enter), &[]),
        Step::Quit,
        ":q at depth {depth} did not quit"
      );
    }
    // And `:q!`, the discard spelling, is the same act.
    let mut app = App::explore();
    for c in ":q!".chars() {
      assert_eq!(app.on_key(key(KeyCode::Char(c)), &[]), Step::Continue);
    }
    assert_eq!(app.on_key(key(KeyCode::Enter), &[]), Step::Quit);
  }

  /// **`Back` IS THE ONE KEY THAT WALKS UP THE MODEL** since the omnibox
  /// machine -- Esc means *the other home mode* now -- and at the root it is
  /// a no-op, never a quit.
  #[test]
  fn back_pops_the_view_and_does_not_quit_at_the_root() {
    let mut app = App::explore();
    app.mode = Mode::Omni;
    app.push(View::Collection {
      kind: "thread".into(),
    });
    assert_eq!(app.on_key(key(KeyCode::Backspace), &[]), Step::Continue);
    assert!(app.stack.at_root(), "Backspace did not pop the view");
    assert_eq!(
      app.on_key(key(KeyCode::Backspace), &[]),
      Step::Continue,
      "Backspace must not quit"
    );
    assert!(app.stack.at_root());
  }

  /// Cursor and scroll reset with the view, *because a row index means nothing
  /// once the row set changes*.
  ///
  /// **THIS USED TO ASSERT `app.scroll == 0` AND WAS PASSING FOR A REASON THAT
  /// HAD NOTHING TO DO WITH THE VIEW CHANGING.** The field was assigned `0` in
  /// three places and incremented in none, so it read zero after every
  /// keystroke ever pressed -- the test would have passed with `push` deleted.
  /// **The scroll is now DERIVED from the cursor** (`layout::scroll_to`), so
  /// the property is asserted where it lives: the CURSOR resets with the view,
  /// and the scroll follows it because it is a function of it.
  #[test]
  fn the_cursor_resets_when_the_view_changes_in_either_direction() {
    let mut app = App::explore();
    app.mode = Mode::Omni;
    app.point_at(40);
    app.focus = Focus::first(40).and_then(|f| f.at(30));
    assert_eq!(
      super::super::layout::scroll_to(app.focus.map(Focus::index), 10),
      21,
      "the fixture's cursor is not below the fold, so this test cannot see a scroll at all"
    );

    app.push(View::Collection {
      kind: "thread".into(),
    });
    app.point_at(3);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "descending kept a cursor from the view above"
    );
    assert_eq!(
      super::super::layout::scroll_to(app.focus.map(Focus::index), 10),
      0
    );

    app.focus = Focus::first(3).and_then(|f| f.at(2));
    app.on_key(key(KeyCode::Backspace), &[]);
    app.point_at(3);
    assert_eq!(
      super::super::layout::scroll_to(app.focus.map(Focus::index), 10),
      0,
      "popping kept a scroll position from the view below"
    );
  }

  /// **THE SCROLL FOLLOWS THE CURSOR PAST THE FOLD, WHICH IS THE DEFECT THE
  /// STORED FIELD HID.** Driven over a body far taller than the viewport: the
  /// cursor walks to the last row and the window must have moved with it, or
  /// the operator is looking at rows 1..n while the selection is on row 60.
  #[test]
  fn walking_below_the_fold_brings_the_window_with_it() {
    let height = 10usize;
    let rows = 60usize;
    let mut app = App::explore();
    app.point_at(rows);
    let body: Vec<Row> = (0..rows)
      .map(|i| Row::new(format!("r{i}"), String::new(), "label"))
      .collect();

    for step in 0..rows {
      let at = app.focus.map(Focus::index).expect("a cursor");
      let first = super::super::layout::scroll_to(Some(at), height);
      assert!(
        at >= first && at < first + height,
        "at step {step} the cursor is on row {at} and the window shows {first}..{}",
        first + height
      );
      app.on_key(key(KeyCode::Down), &body);
    }
  }

  /// **THE CURSOR MOVES BOTH WAYS AND WRAPS**, which is `AC-17.5` reaching the
  /// loop: the focus module proves the walk is total and reversible, and this
  /// proves the ARROW KEYS drive it. A realiser can satisfy the first and fail
  /// the second by wiring both arrows to `forward`.
  #[test]
  fn the_arrows_move_the_cursor_in_opposite_directions_and_wrap() {
    let mut app = App::explore();
    app.mode = Mode::Omni;
    app.point_at(3);
    assert_eq!(app.focus.map(Focus::index), Some(0));
    app.on_key(key(KeyCode::Down), &[]);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(1),
      "Down did not advance the cursor"
    );
    app.on_key(key(KeyCode::Up), &[]);
    assert_eq!(app.focus.map(Focus::index), Some(0), "Up did not undo Down");
    app.on_key(key(KeyCode::Up), &[]);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(2),
      "the cursor did not wrap backwards"
    );
    app.on_key(key(KeyCode::Down), &[]);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "the cursor did not wrap forwards"
    );
  }

  /// A view with no rows has no cursor -- not a cursor on row zero of nothing.
  #[test]
  fn an_empty_view_has_no_cursor_and_moving_does_not_invent_one() {
    let mut app = App::explore();
    app.point_at(0);
    assert_eq!(app.focus, None);
    app.on_key(key(KeyCode::Down), &[]);
    assert_eq!(app.focus, None, "moving in an empty view invented a cursor");
  }

  /// Arrows must not move the cursor from a mode that is collecting text --
  /// there, they belong to the field editor.
  #[test]
  fn arrows_do_not_move_the_cursor_while_a_field_is_collecting_text() {
    let mut app = App::explore();
    app.point_at(3);
    app.mode = Mode::Field;
    let before = app.focus;
    app.on_key(key(KeyCode::Down), &[]);
    assert_eq!(
      app.focus, before,
      "an arrow moved the row cursor while editing a field"
    );
  }

  /// `explore` and `edit` differ in their root and in nothing else the loop can
  /// see -- the same keys do the same things in both.
  #[test]
  fn explore_and_edit_run_the_same_loop() {
    let mut e = App::explore();
    let mut i = App::at_item("thread", "ST0056");
    assert_eq!(e.mode, i.mode);
    assert_eq!(e.on_key(esc(), &[]), Step::Continue);
    assert_eq!(i.on_key(esc(), &[]), Step::Continue);
    assert_eq!(e.mode, Mode::Omni);
    assert_eq!(
      i.mode, e.mode,
      "the same key reached a different mode from a different root"
    );
    assert_eq!(e.on_key(key(KeyCode::Char(':')), &[]), Step::Continue);
    assert_eq!(i.on_key(key(KeyCode::Char(':')), &[]), Step::Continue);
    assert_eq!(e.mode, mode::REST, "`:` seeds the omnibox from NAV");
    assert_eq!(i.mode, mode::REST);
    assert_eq!(
      e.omnibox.buffer, ":",
      "the seed carries its character into the buffer"
    );
    assert_eq!(i.omnibox.buffer, ":");
  }

  /// The rows an ITEM view shows: a label that is NOT the field name on the row
  /// the handoff cares about, which is what makes the assertion below able to
  /// fail.
  fn item_rows() -> Vec<Row> {
    vec![
      Row::named("title", "title", "ST0056: Intent v3", "text"),
      Row::named("status", "status", "wip", "select"),
      Row::named("objective", "the objective", "673 bytes", "prose"),
      Row::named("wps", "work pkgs", "17", "button"),
    ]
  }

  fn on_item() -> App {
    let mut app = App::at_item("thread", "ST0056");
    // The tests here exercise NAV's Enter; the app opens in the omnibox.
    app.mode = Mode::Omni;
    app.point_at(item_rows().len());
    app
  }

  #[test]
  fn the_fixture_labels_and_names_differ_on_the_row_that_matters() {
    let prose = &item_rows()[2];
    assert_eq!(prose.kind, "prose");
    assert_ne!(
      prose.name, prose.title,
      "the prose row's label and field name are the same string, so no test below could tell a \
       handoff addressed by NAME from one addressed by what is on screen"
    );
  }

  /// **`AT-17.10` / `AC-17.10`: ENTER ON A PROSE ROW ASKS FOR THE EDITOR, AND
  /// ADDRESSES THE FIELD BY ITS DECLARED NAME.** Addressing it by the label
  /// would write `the objective` to a thread, which the store refuses -- so the
  /// failure is loud, once, and only for fields whose label happens to differ.
  #[test]
  fn enter_on_a_prose_row_asks_for_the_editor_and_names_the_field_not_the_label() {
    let mut app = on_item();
    app.focus = app.focus.map(Focus::forward);
    app.focus = app.focus.map(Focus::forward);
    let step = app.on_key(key(KeyCode::Enter), &item_rows());
    assert_eq!(
      step,
      Step::Hand(Handoff {
        kind: "thread".to_string(),
        id: "ST0056".to_string(),
        field: "objective".to_string(),
      }),
      "a prose row must hand off, addressed by the declared field name"
    );
    assert_eq!(
      app.mode,
      Mode::Embed,
      "the child owns the terminal, and the mode has to say so"
    );
  }

  /// **`AT-17.8`: ENTER ON AN ARTEFACT ROW OPENS THE FILE, NOT THE FIELD.**
  ///
  /// The two row kinds reach `Embed` through the SAME edge -- both claim it in
  /// `mode::BY_ROW_KIND` -- so nothing in the mode machine distinguishes them
  /// and the whole distinction lives here. **Without this the artefact would
  /// take the field path**, and `hand_off` would ask the model to read a FIELD
  /// called `design`, realise it to a scratch file, and write whatever came
  /// back into a property that does not exist. That is a silent wrong-target
  /// write rather than a visible failure, which is why it is asserted rather
  /// than left to the fact that it currently works.
  #[test]
  fn enter_on_an_artefact_row_opens_the_file_rather_than_handing_off_a_field() {
    let mut rows = item_rows();
    rows.push(Row::named("design", "design.md", "authored", "artefact"));
    let last = rows.len() - 1;
    // **`Focus` CARRIES ITS OWN LENGTH, so pointing at a row set and then
    // growing it leaves the cursor bounded by the OLD count.** The first
    // version of this test walked `Focus::forward` until it reached `last` --
    // which `on_item` had made unreachable by construction, because it points
    // at `item_rows().len()` and the pushed row sits one past the end. It spun
    // at 100% of a core with no timeout able to fire, and dc found it by
    // sampling the stack rather than by any signal the test gave. **A walk with
    // no bound is worse than an assertion that fails**: the assertion names the
    // invariant, and the walk says nothing at all while burning a core. Point
    // at the real length and address the row directly.
    let mut app = App::at_item("thread", "ST0056");
    app.mode = Mode::Omni;
    app.point_at(rows.len());
    app.focus = app.focus.and_then(|f| f.at(last));
    assert_eq!(
      app.cursor(&rows).map(|f| f.index()),
      Some(last),
      "the cursor could not be placed on the artefact row, so the keystroke below would be about \
       some other row"
    );
    let step = app.on_key(key(KeyCode::Enter), &rows);
    assert_eq!(
      step,
      Step::Open {
        kind: "thread".to_string(),
        id: "ST0056".to_string(),
        name: "design".to_string(),
      },
      "an artefact row must open the realised file, addressed by the file's own name"
    );
    assert!(
      !matches!(step, Step::Hand(_)),
      "an artefact reaching the FIELD handoff would write the file's name into a property that \
       does not exist"
    );
    assert_eq!(
      app.mode,
      Mode::Embed,
      "the child owns the terminal either way"
    );
  }

  /// **AND EVERY EDITABLE ROW EDITS IN PLACE**, opening on the RAW value the
  /// loop reads -- never the row's rendering -- and committing through the
  /// same write door the $EDITOR handoff uses. `AC-17.4`: `prose` is the
  /// handoff, `button` is the descent; both have their own tests.
  #[test]
  fn enter_on_any_other_row_edits_in_place_rather_than_handing_off() {
    for (at, row) in item_rows().iter().enumerate() {
      if row.kind == "prose" || row.kind == "button" {
        continue;
      }
      let mut app = on_item();
      app.focus = app.focus.and_then(|f| f.at(at));
      let step = app.on_key(key(KeyCode::Enter), &item_rows());
      assert_eq!(
        step,
        Step::ReadField(Handoff {
          kind: "thread".into(),
          id: "ST0056".into(),
          field: row.name.clone(),
        }),
        "the `{}` row must ask for its RAW value, addressed by the field NAME",
        row.kind
      );
      assert_eq!(
        app.mode,
        Mode::Field,
        "the `{}` row did not open an in-place edit",
        row.kind
      );
    }
  }

  /// **A ROW ITS FORM MARKS NOT EDITABLE OPENS NO EDIT** (F01 of the 2026-09-15
  /// tui-design audit). The rows come from the real declaration, so the arm holds
  /// only while `forms.json` keeps `created` locked, and it says so if it stops.
  #[test]
  fn enter_on_a_row_its_form_marks_not_editable_opens_no_edit() {
    let declaration = intentsvcs::form::Loaded::load().expect("the compiled-in declaration loads");
    let form = declaration
      .form("thread")
      .expect("a thread form is declared");
    let entity = serde_json::json!({"id": "ST0056", "title": "Intent v3", "created": "2026-08-14"});
    let rows = super::super::views::rows_for(form, &entity);
    let at = rows
      .iter()
      .position(|r| r.name == "created")
      .expect("the thread form declares `created`");
    assert_eq!(
      rows[at].kind, "text",
      "`created` is no longer a text row, so this arm no longer reaches the FIELD edge"
    );
    let mut app = App::at_item("thread", "ST0056");
    app.mode = Mode::Omni;
    app.point_at(rows.len());
    app.focus = app.focus.and_then(|f| f.at(at));
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &rows),
      Step::Continue,
      "Enter on a locked row asked to edit it"
    );
    assert_eq!(app.mode, Mode::Omni, "a locked row opened an in-place edit");
    assert!(
      app.notice.contains("not editable"),
      "the refusal must say why: {:?}",
      app.notice
    );
  }

  /// **THE CURSOR KEYS MOVE AN IN-PLACE EDIT'S CARET** (hv, 2026-09-15: only
  /// typing and Backspace worked). Left moves it back, Home to the start, and what
  /// is typed lands at the caret.
  #[test]
  fn the_cursor_keys_move_the_caret_in_an_in_place_edit() {
    let rows = item_rows();
    let mut app = on_item();
    let Step::ReadField(h) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("the title row did not open an edit");
    };
    app.begin_edit(h.clone(), "raw".into());
    for k in [
      KeyCode::Left,
      KeyCode::Char('X'),
      KeyCode::Home,
      KeyCode::Char('Y'),
    ] {
      app.on_key(key(k), &rows);
    }
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &rows),
      Step::WriteField(h, "YraXw".into()),
      "the cursor keys did not move the caret the typing landed at"
    );
  }

  /// **AN EMACS CHORD EDITS THE FIELD, AND A CHORD NOTHING BINDS TYPES NOTHING**
  /// (F15, and hv's report). `C-a` goes to the start; `C-x` is unbound and must
  /// not insert its letter.
  #[test]
  fn an_emacs_chord_edits_an_in_place_edit_and_an_unbound_chord_types_nothing() {
    let rows = item_rows();
    let mut app = on_item();
    let Step::ReadField(h) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("the title row did not open an edit");
    };
    app.begin_edit(h.clone(), "raw".into());
    let chord = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    app.on_key(chord('a'), &rows);
    app.on_key(key(KeyCode::Char('X')), &rows);
    app.on_key(chord('x'), &rows);
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &rows),
      Step::WriteField(h, "Xraw".into()),
      "C-a did not reach the start, or C-x typed its letter"
    );
  }

  /// **vi's NORMAL MODE REACHES AN IN-PLACE EDIT, AND A SECOND ESC DISCARDS IT.**
  /// The first Esc enters normal mode, `0` goes to the start and `i` inserts; from
  /// normal mode the next Esc discards the edit, the way it closes the palette.
  #[test]
  fn vi_normal_mode_edits_an_in_place_edit_and_a_second_esc_discards_it() {
    let rows = item_rows();
    let mut app = on_item();
    app.keymap = keys::Keymap::Vi;
    let Step::ReadField(h) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("the title row did not open an edit under vi");
    };
    app.begin_edit(h.clone(), "raw".into());
    app.on_key(esc(), &rows);
    assert_eq!(
      app.mode,
      Mode::Field,
      "the first Esc discarded the edit instead of entering normal mode"
    );
    for c in ['0', 'i', 'X'] {
      app.on_key(key(KeyCode::Char(c)), &rows);
    }
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &rows),
      Step::WriteField(h, "Xraw".into()),
      "normal mode's `0` and `i` did not act on the field's line"
    );

    let Step::ReadField(h2) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("re-entry did not open");
    };
    app.begin_edit(h2, "raw".into());
    app.on_key(esc(), &rows);
    app.on_key(esc(), &rows);
    assert_eq!(
      app.mode,
      Mode::Omni,
      "the second Esc did not discard the edit"
    );
    assert!(
      app.notice.contains("discarded"),
      "a discard must say so: {:?}",
      app.notice
    );
  }

  /// **A ROWS PANE DRAWS ITS CURSOR AND FOLLOWS IT** (F25). Walking past the
  /// pane's height must bring the cursor's row into view, reversed, rather than
  /// move a cursor nothing draws.
  #[test]
  fn a_rows_pane_draws_its_cursor_and_scrolls_to_keep_it_on_screen() {
    let member = |i: usize| format!("m{i:02}");
    let members: Vec<Row> = (0..30)
      .map(|i| Row::new(member(i), "member", "text"))
      .collect();
    let rows = vec![
      Row::named("title", "title", "ST0056", "text"),
      Row::named("wps", "work pkgs", "30", "button").expanding_to(members),
    ];
    let mut app = on_rows(rows.len());
    app.focus = app.focus.and_then(|f| f.at(1));
    app.on_key(tab(), &rows);
    assert_eq!(
      app.pane(&rows),
      Pane::Detail,
      "Tab did not reach the rows pane"
    );
    let steps = 20;
    for _ in 0..steps {
      app.on_key(key(KeyCode::Down), &rows);
    }
    assert_eq!(app.detail_focus.map(Focus::index), Some(steps));
    let screen = super::super::run::screen_for(&app, &rows, 60);
    let painted = screen.painted(0, 24);
    let Some((line, ink)) = painted
      .iter()
      .find(|(line, _)| line.starts_with(&member(steps)))
    else {
      panic!("the pane never scrolled to the cursor's row: {painted:#?}");
    };
    assert!(
      ink.iter().any(|&(from, to, role)| from == 0
        && to == line.chars().count()
        && role == super::super::layout::Role::Selected),
      "the cursor's row is on screen but not drawn as the cursor: {ink:?}"
    );
  }

  /// The whole in-place round trip, driven: the loop seeds the RAW value,
  /// typing edits it, Enter carries the edited buffer to the write door, and
  /// Esc discards without one -- with the mode landing in NAV either way.
  #[test]
  fn an_in_place_edit_commits_the_edited_buffer_and_esc_discards_it() {
    let rows = item_rows();
    let mut app = on_item();
    let Step::ReadField(h) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("the title row did not open an edit");
    };
    app.begin_edit(h.clone(), "raw title".into());
    for c in "!".chars() {
      assert_eq!(app.on_key(key(KeyCode::Char(c)), &rows), Step::Continue);
    }
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &rows),
      Step::WriteField(h.clone(), "raw title!".into()),
      "Enter must carry the EDITED buffer to the write door"
    );
    assert_eq!(app.mode, Mode::Omni);
    assert_eq!(app.editing, None, "a committed edit must not linger");

    // Discard: the same entry, Esc out, nothing written.
    let Step::ReadField(h2) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("re-entry did not open");
    };
    app.begin_edit(h2, "raw title".into());
    assert_eq!(app.on_key(key(KeyCode::Backspace), &rows), Step::Continue);
    assert_eq!(app.on_key(esc(), &rows), Step::Continue);
    assert_eq!(app.mode, Mode::Omni);
    assert_eq!(app.editing, None);
    assert!(
      app.notice.contains("discarded"),
      "a discard must say so: {:?}",
      app.notice
    );

    // And a refused read never presents a collector.
    let Step::ReadField(_) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("third entry did not open");
    };
    app.abort_edit("error: not a text field".into());
    assert_eq!(
      app.mode,
      Mode::Omni,
      "a refused read must fall back to the composer"
    );
    assert_eq!(app.editing, None);
  }

  /// **A DOORED BUTTON DESCENDS, AND A DOOR-LESS ONE SAYS SO** -- the fix for
  /// the strawman's worst defect (hv drove it, 2026-08-30): Enter on `thread`
  /// flipped modes and navigated nowhere. The door is DECLARED on the row
  /// (`tui-design.md` §6), so descent is asserted against the declaration and
  /// a row nobody doored reports itself instead of guessing.
  #[test]
  fn enter_on_a_button_descends_through_its_declared_door_or_says_it_has_none() {
    let doored = vec![Row::new("thread", "", "button").opening(View::Collection {
      kind: "thread".into(),
    })];
    let mut app = App::explore();
    app.mode = Mode::Omni;
    app.point_at(doored.len());
    assert_eq!(app.on_key(key(KeyCode::Enter), &doored), Step::Continue);
    assert_eq!(
      app.stack.current(),
      &View::Collection {
        kind: "thread".into()
      },
      "Enter on a doored button did not descend through its door"
    );
    assert_eq!(
      app.mode,
      Mode::Omni,
      "descent stays in OMNI -- the composer is where you already are"
    );

    let doorless = vec![Row::new("wps", "17", "button")];
    let mut app = App::explore();
    app.mode = Mode::Omni;
    app.point_at(doorless.len());
    assert_eq!(app.on_key(key(KeyCode::Enter), &doorless), Step::Continue);
    assert!(
      app.stack.at_root(),
      "a door-less button descended into something nobody declared"
    );
    assert!(
      !app.notice.is_empty(),
      "a door-less button must SAY it opens nothing rather than silently doing nothing"
    );
  }

  /// **A HANDOFF NEEDS AN ADDRESS, SO IT CANNOT BE ASKED FOR WHERE THERE IS
  /// NONE.** A collection row is a thread, not a field of one; a realiser that
  /// guessed an address here would write the operator's prose to whatever it
  /// guessed.
  #[test]
  fn a_prose_row_outside_an_item_view_cannot_hand_off() {
    let rows = vec![Row::named("objective", "the objective", "x", "prose")];
    for view in [
      View::Entities,
      View::Collection {
        kind: "thread".to_string(),
      },
      View::Children {
        kind: "thread".to_string(),
        id: "ST0056".to_string(),
        field: "wps".to_string(),
      },
    ] {
      let mut app = App::explore();
      app.mode = Mode::Omni;
      app.stack = Stack::rooted_at(view.clone());
      app.point_at(rows.len());
      assert_eq!(
        app.on_key(key(KeyCode::Enter), &rows),
        Step::Continue,
        "{view:?} produced a handoff with no field to write back to"
      );
      assert_eq!(app.mode, Mode::Omni, "{view:?} left the mode moved");
    }
  }

  /// **THE CHILD EXITING LANDS WHERE THE MACHINE SAYS**, not where this
  /// function says. `EMBED + ChildExit -> NAV` is a declared edge: the
  /// operator comes back to the form they were on, cursor intact, not to the
  /// omnibox -- the field they just edited is what they want to see.
  #[test]
  fn the_child_exiting_lands_in_nav_by_the_declared_edge() {
    let mut app = on_item();
    app.mode = Mode::Embed;
    app.child_exited();
    assert_eq!(
      app.mode,
      mode::step(Mode::Embed, "ChildExit").expect("the machine declares this edge"),
      "the realiser and the machine disagree about where a child exit lands"
    );
    assert_eq!(app.mode, Mode::Omni);
    assert!(
      mode::HOME.contains(&app.mode),
      "a child exit must land somewhere fully operable"
    );
  }

  /// **RE-READING THE SAME VIEW KEEPS THE CURSOR; CHANGING VIEW RESETS IT.**
  /// Saving a field and being returned to the top of the form is the sort of
  /// thing that makes an operator stop using a form -- and the design's reset
  /// rule is about the row SET, not about the model behind it.
  #[test]
  fn a_re_read_keeps_the_cursor_and_a_new_view_resets_it() {
    let mut app = on_item();
    app.focus = app.focus.map(Focus::forward);
    app.focus = app.focus.map(Focus::forward);
    assert_eq!(app.focus.map(Focus::index), Some(2));

    app.refocus(item_rows().len());
    assert_eq!(
      app.focus.map(Focus::index),
      Some(2),
      "a re-read of the same view moved the operator's cursor"
    );

    app.point_at(item_rows().len());
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "a new view must reset the cursor: a row index means nothing once the row set changes"
    );
  }

  /// A re-read that finds fewer rows than the cursor names falls back to the
  /// reset rather than keeping an index that refers to nothing.
  #[test]
  fn a_re_read_that_loses_rows_resets_rather_than_keeping_a_dangling_index() {
    let mut app = on_item();
    app.focus = app.focus.map(Focus::forward);
    app.focus = app.focus.map(Focus::forward);
    app.refocus(2);
    assert_eq!(app.focus.map(Focus::index), Some(0));
    app.refocus(0);
    assert_eq!(app.focus, None, "a view with no rows has no focus at all");
  }

  fn detailed_rows() -> Vec<Row> {
    vec![
      Row::named("title", "title", "ST0056", "text"),
      Row::named("status", "status", "wip", "select").expanding_to(vec![
        Row::new("legal", "done, cancelled", "text"),
        Row::new("owed", "a reason", "text"),
        Row::new("from", "wip", "text"),
      ]),
      Row::named("slug", "slug", "add-a-rust-based-cli", "text"),
    ]
  }

  fn tab() -> KeyEvent {
    key(KeyCode::Tab)
  }

  fn on_rows(n: usize) -> App {
    let mut app = App::explore();
    // These tests exercise NAV's panes and arrows; the app opens in the omnibox.
    app.mode = Mode::Omni;
    app.point_at(n);
    app
  }

  #[test]
  fn the_pane_fixture_has_detail_on_exactly_one_row() {
    let with: Vec<usize> = detailed_rows()
      .iter()
      .enumerate()
      .filter(|(_, r)| r.has_detail())
      .map(|(i, _)| i)
      .collect();
    assert_eq!(
      with,
      vec![1usize],
      "the fixture must have detail on exactly one row, or the walks below cannot show the pane \
       following it"
    );
  }

  /// **THE OPERATOR CAN NEVER BE IN A PANE THAT IS NOT ON THE SCREEN.** The
  /// pane is DERIVED from the row, so a request made on a row that has detail
  /// cannot survive onto one that has not -- asserted by walking the whole row
  /// set with the request left standing.
  #[test]
  fn a_pane_request_never_survives_onto_a_row_with_no_detail() {
    let rows = detailed_rows();
    let mut app = on_rows(rows.len());
    let mut in_detail = 0usize;
    for at in 0..rows.len() {
      app.focus = app.focus.and_then(|f| f.at(at));
      app.wants_detail = true;
      match app.pane(&rows) {
        Pane::Detail => {
          assert!(
            rows[at].has_detail(),
            "row {at} carries no detail and the cursor is in its detail pane"
          );
          in_detail += 1;
        }
        Pane::List => assert!(
          !rows[at].has_detail(),
          "row {at} carries detail and a standing request did not reach it"
        ),
      }
    }
    assert_eq!(
      in_detail, 1,
      "the walk found {in_detail} rows in the detail pane and the fixture has one"
    );
  }

  /// **TAB CROSSES BOTH WAYS, AND A PANE CANNOT BE ENTERED THAT CANNOT BE
  /// LEFT** -- `no_state_can_be_entered_and_not_left` applied to panes.
  #[test]
  fn tab_crosses_into_the_detail_pane_and_back_out_of_it() {
    let rows = detailed_rows();
    let mut app = on_rows(rows.len());
    app.focus = app.focus.and_then(|f| f.at(1));
    assert_eq!(app.pane(&rows), Pane::List);

    assert_eq!(app.on_key(tab(), &rows), Step::Continue);
    assert_eq!(app.pane(&rows), Pane::Detail, "Tab did not cross");
    assert_eq!(
      app.detail_focus.map(Focus::len),
      Some(3),
      "crossing did not point the cursor at the detail rows"
    );

    assert_eq!(app.on_key(tab(), &rows), Step::Continue);
    assert_eq!(app.pane(&rows), Pane::List, "Tab could not cross back");
  }

  /// **A TAB WITH NOWHERE TO GO CHANGES NOTHING AT ALL** -- not the pane, not
  /// the cursor, not the mode. The same rule as an unbound key: a self-loop
  /// that absorbs the keystroke teaches the operator that Tab is broken.
  #[test]
  fn tab_on_a_row_with_no_detail_changes_nothing() {
    let rows = detailed_rows();
    for at in [0usize, 2] {
      let mut app = on_rows(rows.len());
      app.focus = app.focus.and_then(|f| f.at(at));
      let before = app.clone();
      assert_eq!(app.on_key(tab(), &rows), Step::Continue);
      assert_eq!(app, before, "Tab on row {at} changed the app");
    }
  }

  /// **THE ARROWS MOVE THE PANE THE CURSOR IS IN**, which is what section 4's
  /// *move within the focused pane* means. Driven on BOTH panes, because a
  /// realiser that always moved the list passes every list-only assertion.
  #[test]
  fn the_arrows_move_whichever_pane_the_cursor_is_in() {
    let rows = detailed_rows();
    let mut app = on_rows(rows.len());
    app.focus = app.focus.and_then(|f| f.at(1));
    app.on_key(tab(), &rows);
    assert_eq!(app.pane(&rows), Pane::Detail);

    let list_before = app.focus.map(Focus::index);
    app.on_key(key(KeyCode::Down), &rows);
    assert_eq!(
      app.detail_focus.map(Focus::index),
      Some(1),
      "Down did not move the detail cursor"
    );
    assert_eq!(
      app.focus.map(Focus::index),
      list_before,
      "Down moved the LIST cursor while the detail pane had focus"
    );
    assert_eq!(app.pane(&rows), Pane::Detail, "moving left the pane");
  }

  /// **LEAVING THE ROW LEAVES ITS PANE.** The detail belonged to the row that
  /// opened it; carrying the request onto the next row would reopen a pane over
  /// somebody else's detail.
  #[test]
  fn moving_the_list_cursor_closes_the_pane_the_previous_row_opened() {
    let rows = detailed_rows();
    let mut app = on_rows(rows.len());
    app.focus = app.focus.and_then(|f| f.at(1));
    app.on_key(tab(), &rows);
    assert_eq!(app.pane(&rows), Pane::Detail);

    // Back to the list first, then move: the arrow that moves the LIST is the
    // one that has to clear the request.
    app.on_key(tab(), &rows);
    app.on_key(key(KeyCode::Down), &rows);
    assert!(
      !app.wants_detail && app.detail_focus.is_none(),
      "the pane request outlived the row that made it"
    );
    assert_eq!(app.pane(&rows), Pane::List);
  }

  /// A re-read that changes the row set drops the pane with the cursor, for the
  /// same reason it drops the cursor: the detail belonged to a row that may no
  /// longer be there.
  #[test]
  fn pointing_at_a_new_row_set_closes_any_open_pane() {
    let rows = detailed_rows();
    let mut app = on_rows(rows.len());
    app.focus = app.focus.and_then(|f| f.at(1));
    app.on_key(tab(), &rows);
    assert_eq!(app.pane(&rows), Pane::Detail);
    app.point_at(rows.len());
    assert_eq!(
      app.pane(&rows),
      Pane::List,
      "a new row set kept the old pane"
    );
    assert!(app.detail_focus.is_none());
  }

  /// Field rows carrying their CONTENTS, as every item-view field now does.
  fn reading_rows() -> Vec<Row> {
    vec![
      Row::named("title", "title", "ST0056", "text").reading("ST0056"),
      Row::named("body", "body", "a document", "prose").reading("one\n\ntwo\n\nthree"),
    ]
  }

  /// **ISSUE 0399: TAB CROSSES INTO A FIELD'S CONTENTS, THE ARROWS SCROLL THEM,
  /// AND THE READING STOPS AT BOTH ENDS.** Driven with the text as long as a
  /// frame would have drawn it, because only the run loop knows how it wraps.
  #[test]
  fn tab_crosses_into_a_fields_contents_and_the_arrows_scroll_them() {
    let rows = reading_rows();
    let mut app = on_rows(rows.len());
    app.focus = app.focus.and_then(|f| f.at(1));
    app.page_rows = 4;
    app.detail_rows = 5;
    app.on_key(tab(), &rows);
    assert_eq!(
      app.pane(&rows),
      Pane::Detail,
      "Tab did not cross into the contents"
    );

    app.on_key(key(KeyCode::Down), &rows);
    assert_eq!(app.detail_scroll, 1, "Down did not scroll the reading");
    app.on_key(key(KeyCode::End), &rows);
    assert_eq!(
      app.detail_scroll, 3,
      "End did not leave the last page of a five-line text in a two-line pane"
    );
    app.on_key(key(KeyCode::Down), &rows);
    assert_eq!(app.detail_scroll, 3, "the reading scrolled past its end");
    app.on_key(key(KeyCode::Home), &rows);
    assert_eq!(app.detail_scroll, 0, "Home did not return to the top");
    app.on_key(key(KeyCode::Up), &rows);
    assert_eq!(app.detail_scroll, 0, "the reading scrolled past its start");
    assert_eq!(
      app.focus.map(Focus::index),
      Some(1),
      "scrolling the pane moved the list cursor"
    );
  }

  /// **ISSUE 0399: ENTER IN THE PANE DOES WHAT ENTER ON THE FIELD DOES** -- the
  /// editor for a document field, an in-place edit for a one-line one -- so the
  /// operator never has to Tab back to the list to change what they are reading.
  #[test]
  fn enter_in_the_pane_edits_the_field_the_pane_shows() {
    let rows: Vec<Row> = item_rows()
      .into_iter()
      .map(|r| r.reading("contents"))
      .collect();
    let handoff = |field: &str| Handoff {
      kind: "thread".to_string(),
      id: "ST0056".to_string(),
      field: field.to_string(),
    };
    for (at, want) in [
      (2usize, Step::Hand(handoff("objective"))),
      (0usize, Step::ReadField(handoff("title"))),
    ] {
      let mut app = on_item();
      app.focus = app.focus.and_then(|f| f.at(at));
      app.on_key(tab(), &rows);
      assert_eq!(
        app.pane(&rows),
        Pane::Detail,
        "row {at} did not open its pane"
      );
      assert_eq!(
        app.on_key(key(KeyCode::Enter), &rows),
        want,
        "Enter in row {at}'s pane did not act on the field it shows"
      );
    }
  }

  /// **ISSUE 0399, hv's DRIVE: AN EDIT STARTED IN THE PANE LEAVES THE KEYS IN THE
  /// LIST.** The sequence hv typed -- Tab into a one-line field's pane, Enter,
  /// Esc -- then Down, which must move to the next field rather than scroll a
  /// reading that has nowhere to go.
  #[test]
  fn an_in_place_edit_started_in_the_pane_hands_the_keys_to_the_list() {
    let rows: Vec<Row> = item_rows()
      .into_iter()
      .map(|r| r.reading("one line"))
      .collect();
    let mut app = on_item();
    app.focus = app.focus.and_then(|f| f.at(0));
    app.on_key(tab(), &rows);
    assert_eq!(app.pane(&rows), Pane::Detail, "Tab did not reach the pane");
    let Step::ReadField(handoff) = app.on_key(key(KeyCode::Enter), &rows) else {
      panic!("Enter on a one-line field did not open an in-place edit");
    };
    app.begin_edit(handoff, "one line".to_string());
    app.on_key(key(KeyCode::Esc), &rows);
    assert_eq!(
      app.pane(&rows),
      Pane::List,
      "after the edit the keys stayed in the pane"
    );
    app.on_key(key(KeyCode::Down), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(1),
      "Down after the edit did not move to the next field"
    );
  }

  /// **hv's THREE FINDINGS, DRIVEN AS THE OPERATOR DROVE THEM.** hv rebuilt at
  /// `a8981480`, opened the menu, and reported: the arrows do nothing, `:q` is
  /// still the only way out, and `/quit` does not work because the composer
  /// only searches entities. All three were one defect -- MENU was a painted
  /// string with no model -- and these are the three keystroke sequences hv
  /// actually typed.
  #[test]
  fn hv_can_open_the_palette_filter_it_and_quit_without_typing_a_colon() {
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());

    // 1. `/` opens the palette, ONE press, and seeds the sigil so the operator
    //    can see which vocabulary is being searched.
    assert_eq!(app.on_key(key(KeyCode::Char('/')), &[]), Step::Continue);
    assert_eq!(app.mode, Mode::Menu, "`/` did not open the palette");
    assert_eq!(app.omnibox.buffer, "/", "the sigil must stay visible");

    // 2. The palette at REST offers a full page -- discovery is the reason it
    //    exists, so an empty query must not mean an empty list. It read
    //    `app.commands.len()` while the vocabulary was four acts; the CLI
    //    roster makes that the whole surface, and a dropdown holding it would
    //    be the body eaten. `commands::an_empty_query_offers_the_top_of_the_
    //    vocabulary_in_declared_order` holds the moved guarantee: the top of
    //    the list, in order, with every act on it.
    assert_eq!(
      app.palette().len(),
      app.commands.len().min(MATCH_CAP),
      "the palette opened empty, so it teaches the operator nothing"
    );

    // 3. Typing FILTERS commands. This is the half hv found missing: the
    //    composer searched entities and had no command vocabulary at all.
    for c in "quit".chars() {
      assert_eq!(app.on_key(key(KeyCode::Char(c)), &[]), Step::Continue);
    }
    assert_eq!(app.omnibox.buffer, "/quit");
    let hits = app.palette();
    assert!(!hits.is_empty(), "`/quit` matched no command");
    assert_eq!(
      app.commands[hits[0].entry].act,
      Act::Quit,
      "`/quit` did not rank quit first"
    );

    // 4. Enter RUNS it -- hv's finding 2, that `:q` was the only way out.
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &[]),
      Step::Quit,
      "Enter on the picked command did not run it"
    );
  }

  /// A list long enough that a page is a real distance rather than the whole
  /// thing -- a fixture that fits on one screen cannot tell a page from an end.
  /// The waist makes each id from its ordinal (ST1c2db93 efe0), so the fixture
  /// spells no id's width.
  fn long_list(n: u32) -> Vec<Row> {
    (0..n)
      .map(|i| {
        let id = intentsvcs::id::ThreadId::from_ordinal(i).expect("an ordinal thread id");
        Row::new(id.shown(), format!("thread {i}"), "button").opening(View::Item {
          kind: "thread".into(),
          id: id.stored(),
        })
      })
      .collect()
  }

  /// **PAGE AND HOME/END MOVE THE BODY LIST** -- hv, 2026-09-03: they must work
  /// anywhere there is a vertical scrolling list to browse.
  ///
  /// `PageUp`/`PageDown` were bound by NOTHING before this: the key map
  /// returned no trigger, the machine never saw them, and the press was
  /// swallowed in silence. `Home`/`End` reached the composer as `Typing`, so on
  /// an empty buffer they were an edit to a line with no characters -- also
  /// nothing. Both classes look identical to the operator and neither left a
  /// trace, which is why this drives the OUTCOME rather than the binding.
  #[test]
  fn page_and_home_and_end_move_the_body_list() {
    let rows = long_list(50);
    let last = rows.len() - 1;
    let mut app = App::explore();
    app.point_at(rows.len());
    let page = 10;
    app.page_rows = page;

    app.on_key(key(KeyCode::PageDown), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(page),
      "PageDown did not move a page"
    );
    app.on_key(key(KeyCode::PageDown), &rows);
    assert_eq!(app.focus.map(Focus::index), Some(2 * page));
    app.on_key(key(KeyCode::PageUp), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(page),
      "PageUp did not move a page back"
    );

    app.on_key(key(KeyCode::End), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(last),
      "End did not reach the last row"
    );
    app.on_key(key(KeyCode::Home), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "Home did not reach the first row"
    );

    // **A PAGE CLAMPS WHERE A STEP WRAPS.** The arrows make the order total on
    // purpose; a page that wrapped would answer "move me a screenful" by
    // throwing the operator to the far end of the list.
    app.on_key(key(KeyCode::PageUp), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "PageUp at the top wrapped instead of clamping"
    );
    app.on_key(key(KeyCode::End), &rows);
    app.on_key(key(KeyCode::PageDown), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(last),
      "PageDown at the bottom wrapped instead of clamping"
    );
  }

  /// **A PAGE IS THE VIEWPORT'S HEIGHT, AND WITH NO VIEWPORT IT IS NOTHING.**
  ///
  /// The distance comes from the frame last drawn, so anything headless has no
  /// page. Asserted rather than left implicit: the tempting default is a
  /// plausible constant, and a page that moved 20 rows on a terminal showing 8
  /// would scroll past what the operator was reading -- silently, and only on
  /// their machine.
  #[test]
  fn a_page_with_no_viewport_behind_it_moves_nothing() {
    let rows = long_list(50);
    let mut app = App::explore();
    app.point_at(rows.len());
    assert_eq!(app.page_rows, 0, "a fresh app must not invent a viewport");
    app.on_key(key(KeyCode::PageDown), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "a page moved without a viewport to measure it against"
    );
    // Home and End need no viewport, so they still work.
    app.on_key(key(KeyCode::End), &rows);
    assert_eq!(app.focus.map(Focus::index), Some(rows.len() - 1));
  }

  /// **HOME AND END ARE GUARDED KEYS: the list while the composer is empty, the
  /// line once there is a line.**
  ///
  /// This is the rule `/` and `Backspace` already follow, and the reason it is
  /// driven is that the two meanings are indistinguishable from the key alone --
  /// a regression here silently takes away line editing that was granted
  /// deliberately when the buffer got a cursor.
  #[test]
  fn home_and_end_edit_the_line_once_there_is_one_and_move_the_list_when_there_is_not() {
    let rows = long_list(50);
    let mut app = App::explore();
    app.point_at(rows.len());

    // Empty composer: the list.
    app.on_key(key(KeyCode::End), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(rows.len() - 1),
      "End on an empty composer must move the list"
    );

    // With an address typed: the LINE, and the list must not move.
    for c in "st/ST00".chars() {
      app.on_key(key(KeyCode::Char(c)), &rows);
    }
    let parked = app.focus.map(Focus::index);
    app.on_key(key(KeyCode::Home), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      parked,
      "Home moved the body list out from under a typed query"
    );
    assert_eq!(
      app.omnibox.buffer, "st/ST00",
      "Home must not have altered the text itself"
    );
    assert_eq!(
      app.omnibox.cursor(),
      0,
      "Home did not take the caret to the start of the line"
    );
    app.on_key(key(KeyCode::End), &rows);
    assert_eq!(
      app.omnibox.cursor(),
      "st/ST00".chars().count(),
      "End did not take the caret to the end of the line"
    );
  }

  /// **A BOUNDARY IS DRAWN, STEPPED OVER, AND NOT COUNTED** -- hv's ask,
  /// 2026-09-03: open threads at the top, a dividing line, then the rest.
  ///
  /// Three properties, because a separator that fails any one of them is worse
  /// than none: it must be VISIBLE (a line across the body), it must not hold
  /// the cursor (it is not a thing you can open), and it must not enter the
  /// position count (a list of two must not report three). The first is
  /// `layout`'s; the other two are this file's and are what this drives.
  #[test]
  fn the_cursor_steps_over_a_boundary_row_and_never_rests_on_one() {
    let rows = vec![
      Row::new("ST0011", "open one", "button").opening(View::Item {
        kind: "thread".into(),
        id: "ST0011".into(),
      }),
      Row::rule(),
      Row::new("ST0009", "closed one", "button").opening(View::Item {
        kind: "thread".into(),
        id: "ST0009".into(),
      }),
    ];
    let mut app = App::explore();
    app.point_at(rows.len());
    assert_eq!(app.focus.map(Focus::index), Some(0));

    // Down from the last open row lands on the first CLOSED row, not the rule.
    app.on_key(key(KeyCode::Down), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(2),
      "the cursor came to rest on the boundary instead of stepping over it"
    );
    assert!(
      app.focused_row(&rows).is_some_and(|r| !r.is_rule()),
      "the focused row is a boundary, which is not a thing the operator can open"
    );

    // And back up, in the direction the arrow was already going.
    app.on_key(key(KeyCode::Up), &rows);
    assert_eq!(
      app.focus.map(Focus::index),
      Some(0),
      "stepping back over the boundary did not reach the row above it"
    );
  }

  /// **THE ARROWS MOVE THE PALETTE AND MUST NOT MOVE THE BODY.** hv reported
  /// them as doing nothing; they were doing something WORSE -- the generic
  /// `Move` handler is not mode-guarded, so in MENU they scrolled the list
  /// cursor invisibly behind the menu bar. **The body cursor is asserted
  /// UNMOVED**, because "the palette pick changed" alone would pass just as
  /// well if the body moved too.
  #[test]
  fn arrows_in_the_palette_move_the_pick_and_leave_the_body_alone() {
    let r = item_rows();
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.point_at(r.len());
    let body_before = app.focus.map(Focus::index);
    assert!(
      app.commands.len() >= 2,
      "a one-command palette cannot exhibit a moving pick"
    );

    app.on_key(key(KeyCode::Char('/')), &r);
    let pick_before = app.omnibox.picked(app.palette().len());
    // **`Up`, NOT `Down`, AND THE SWAP IS THE POINT.** The palette opens on the
    // best match, which is drawn NEAREST THE INPUT -- the bottom line -- so
    // `Down` is correctly a no-op and this test would be asserting the clamp.
    // It drove `Down` and passed until 2026-09-03, which it could only do while
    // the arrows ran backwards: the assertion was satisfied BY the defect hv
    // then reported. A test that only moves while something is broken is worth
    // less than no test, because it reads as cover.
    app.on_key(key(KeyCode::Up), &r);

    assert_ne!(
      app.omnibox.picked(app.palette().len()),
      pick_before,
      "the arrow did not move the palette pick"
    );
    assert_eq!(
      app.focus.map(Focus::index),
      body_before,
      "the arrow moved the BODY cursor behind the palette -- the silent defect hv drove into"
    );
    assert_eq!(app.mode, Mode::Menu, "moving the pick left the palette");
  }

  /// **`intent explore <view>` AND TYPING `/<view>` REACH THE SAME STATE**
  /// (hv, 2026-09-25). The claim is that both go through [`App::run_command`];
  /// this holds it for every place rather than trusting the comment: the same
  /// stack, the same mode, the same notice.
  #[test]
  fn opening_at_a_view_is_the_state_typing_its_command_reaches() {
    for place in [
      "threads",
      "issues",
      "projects",
      "outstanding",
      "estate",
      "help",
      "settings",
      "search",
    ] {
      let mut started = App::explore().starting_at(place);
      started.commands = commands::vocabulary(&crate::spine::surface());
      started.open_start();

      let mut typed = App::explore();
      typed.commands = commands::vocabulary(&crate::spine::surface());
      typed.on_key(key(KeyCode::Char('/')), &[]);
      for c in place.chars() {
        typed.on_key(key(KeyCode::Char(c)), &[]);
      }
      typed.on_key(key(KeyCode::Enter), &[]);

      assert_eq!(
        started.stack, typed.stack,
        "`{place}`: the two routes left different stacks"
      );
      assert_eq!(started.mode, typed.mode, "`{place}`");
      assert_eq!(started.notice, typed.notice, "`{place}`");
    }
    // THE CONTROL: the start really moved somewhere, so the equality above is
    // not two untouched roots compared.
    let mut issues = App::explore().starting_at("issues");
    issues.commands = commands::vocabulary(&crate::spine::surface());
    issues.open_start();
    assert_ne!(
      issues.stack,
      App::explore().stack,
      "`issues` opened nothing"
    );
  }

  /// A word naming two places opens at the root and SAYS SO, with both named.
  #[test]
  fn a_start_word_naming_two_views_is_said_on_the_info_row() {
    let mut app = App::explore().starting_at("se");
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.open_start();
    assert_eq!(app.stack, App::explore().stack, "nothing is guessed");
    assert!(
      app.notice.contains("settings") && app.notice.contains("search"),
      "{}",
      app.notice
    );
  }

  /// Erasing back past the sigil leaves the palette, which is why MENU needs
  /// no exit key of its own and why `Back` was retired from its edges.
  #[test]
  fn erasing_the_sigil_leaves_the_palette() {
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.on_key(key(KeyCode::Char('/')), &[]);
    app.on_key(key(KeyCode::Char('q')), &[]);
    assert_eq!(app.mode, Mode::Menu);
    app.on_key(key(KeyCode::Backspace), &[]);
    assert_eq!(app.mode, Mode::Menu, "erasing the query is not leaving");
    app.on_key(key(KeyCode::Backspace), &[]);
    assert_eq!(
      app.mode,
      Mode::Omni,
      "erasing the sigil must return to the composer"
    );
    assert!(app.omnibox.buffer.is_empty());
  }

  /// `AT-17.13` (one of its two halves) / `AC-17.13`.
  ///
  /// **REACHABILITY INTO THE MACHINE AND REACHABILITY OUT OF IT ARE TWO
  /// PROPERTIES, AND UNTIL NOW WE TESTED ONE.**
  ///
  /// `keys::every_declared_trigger_is_reachable_from_some_key` proves a key
  /// PRODUCES each trigger.
  /// `keys::every_key_the_map_binds_moves_the_machine_from_the_mode_it_was_pressed_in`
  /// proves the machine ANSWERS it. **Neither asks whether anything ACTS**, so
  /// both passed for the whole life of `Hotkey` -- declared, emitted,
  /// reachable, answered by an edge, and consumed by no realiser. It was a
  /// dead key with a clean bill of health, and it was found by hv pressing a
  /// letter at a menu and watching the body scroll behind it. **That is not a
  /// detection mechanism.**
  ///
  /// So this closes the third side: every `(mode, trigger)` the machine
  /// declares is DRIVEN through [`App::on_key`] in a state where it is
  /// meaningful, and something observable must happen -- a returned [`Step`]
  /// other than `Continue`, or a changed `App`. **Comparing the whole `App`
  /// rather than a chosen field is what stops this from being the next test
  /// that only looks like it checks something.**
  ///
  /// The exemptions are DECLARED with reasons, for the same purpose
  /// [`mode::ESC_NOT_OURS`] is declared: a predicate that skipped pairs which
  /// happen to do nothing would have skipped `Hotkey` too.
  ///
  /// **DRIVEN TO RED BEFORE BEING TRUSTED.** Un-exempting `EMBED + Typing` --
  /// a pair known to be inert here because the run loop forwards it -- and
  /// arming it makes this fail with the message below. A test of this shape
  /// that has never been seen to fail is decoration.
  ///
  /// **WHAT IT DOES NOT CATCH, STATED SO NOBODY READS IT AS MORE:** a
  /// MIS-ROUTED key, which changes something wrong rather than nothing at all.
  /// `MENU + Move` leaking into the body cursor would still change the `App`
  /// and still pass here -- and that was a real defect, so it has a real test
  /// of its own in
  /// `arrows_in_the_palette_move_the_pick_and_leave_the_body_alone`. This one
  /// is the DEAD-key check; routing is asserted per pair, where the right
  /// answer is known.
  #[test]
  fn every_trigger_the_machine_answers_is_acted_on_by_the_realiser() {
    const NOT_THE_APPS_TO_ACT_ON: &[(Mode, &str, &str)] = &[
      (
        Mode::Embed,
        "Typing",
        "the child owns the terminal and `run` forwards the keystroke to it; acting here would \
         mean the TUI and $EDITOR both consumed one key",
      ),
      (
        Mode::Embed,
        "ChildExit",
        "no key produces it (`keys::NOT_FROM_A_KEY`) -- the run loop calls `child_exited` when \
         the process ends",
      ),
    ];

    let mut examined = 0usize;
    let mut exempted = 0usize;
    for &m in Mode::ALL {
      for trigger in mode::EDGES.iter().filter(|e| e.from == m).map(|e| e.on) {
        if let Some((_, _, why)) = NOT_THE_APPS_TO_ACT_ON
          .iter()
          .find(|(em, et, _)| *em == m && *et == trigger)
        {
          assert!(
            !why.trim().is_empty(),
            "an exemption with no reason forgives nothing"
          );
          exempted += 1;
          continue;
        }
        let Some((mut app, rows, k)) = armed(m, trigger) else {
          panic!(
            "{m:?} + {trigger:?} is declared by the machine and has no armed state here, so the \
             pair is DECLARED and UNDRIVEN -- the hole this test exists to close, reopened by \
             omission"
          );
        };
        let before = app.clone();
        let step = app.on_key(k, &rows);
        // **THE MODE TRANSITION IS BOOKKEEPING, SO IT IS GRANTED TO THE
        // BASELINE FOR FREE.** `on_key`'s tail applies the declared transition
        // itself, so for any edge that CHANGES mode a completely dead trigger
        // still moves the `App` and would pass a naive before/after check.
        // **The first version of this test did exactly that, and only caught
        // `Hotkey` because `MENU Hotkey -> MENU` happens to be a self-loop --
        // luck, not a property.** vc asked the question; a planted dead
        // trigger declaring `OMNI -> MENU` passed, which is how it was
        // confirmed rather than reasoned. This is 8x turned back on the test
        // written an hour before the class was named.
        let mut only_the_transition = before.clone();
        only_the_transition.mode = app.mode;
        assert!(
          step != Step::Continue || app != only_the_transition,
          "{m:?} + {trigger:?} is declared by the machine and the realiser does NOTHING with it \
           beyond taking the mode transition: bound, reaching the machine, and inert. This is the \
           `Hotkey` shape"
        );
        examined += 1;
      }
    }
    assert!(
      examined > 0,
      "no pair was driven, so this test asserted nothing"
    );
    assert_eq!(
      exempted,
      NOT_THE_APPS_TO_ACT_ON.len(),
      "an exemption was declared and never reached, so it is excusing nothing"
    );
  }

  /// A state in which `(mode, trigger)` is MEANINGFUL, and the key that fires
  /// it. **Armed deliberately per pair**: driving `Esc` on an empty composer
  /// or `Back` at the root would find a no-op that IS the design, and a test
  /// that accepted those would accept a dead key too.
  fn armed(m: Mode, trigger: &str) -> Option<(App, Vec<Row>, KeyEvent)> {
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    let rows = item_rows();
    app.point_at(rows.len());
    Some(match (m, trigger) {
      (Mode::Omni, "Typing") => (app, rows, key(KeyCode::Char('a'))),
      (Mode::Omni, "Move") => (app, rows, key(KeyCode::Down)),
      (Mode::Omni, "Enter") => {
        app.omnibox.type_char('z');
        (app, rows, key(KeyCode::Enter))
      }
      (Mode::Omni, "/") => (app, rows, key(KeyCode::Char('/'))),
      (Mode::Omni, "Esc") => {
        app.omnibox.type_char('z');
        (app, rows, key(KeyCode::Esc))
      }
      (Mode::Omni, "Back") => {
        app.push(View::Collection {
          kind: "thread".into(),
        });
        (app, rows, key(KeyCode::Backspace))
      }
      (Mode::Menu, t) => {
        app.on_key(key(KeyCode::Char('/')), &rows);
        let k = match t {
          "Typing" => key(KeyCode::Char('q')),
          // `Up`: the palette opens on the bottom line, so `Down` clamps and
          // this trigger would read as inert. See the palette arrow test.
          "Move" => key(KeyCode::Up),
          "Enter" => key(KeyCode::Enter),
          "Esc" => key(KeyCode::Esc),
          "Cancel" => KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL),
          "/" => key(KeyCode::Char('/')),
          _ => return None,
        };
        (app, rows, k)
      }
      (Mode::Field, t) => {
        app.mode = Mode::Field;
        app.begin_edit(
          Handoff {
            kind: "thread".into(),
            id: "ST0056".into(),
            field: "title".into(),
          },
          "seed".into(),
        );
        let k = match t {
          "Typing" => key(KeyCode::Char('x')),
          "Enter" => key(KeyCode::Enter),
          "Esc" => key(KeyCode::Esc),
          _ => return None,
        };
        (app, rows, k)
      }
      _ => return None,
    })
  }

  /// `AT-17.13` (its other half) / `AC-17.13`.
  ///
  /// **`AC-17.13`'s SECOND SIDE: THE VOCABULARY DECLARES NOTHING IT CANNOT
  /// PERFORM.** The first side -- every trigger the machine answers is acted
  /// on -- is the sibling test above. This is the one that had no test, and it
  /// is the side that shipped broken: a menu bar advertising `Docs > Browse`,
  /// `File > Write` and `Help`, none of which had a realiser, offering the
  /// operator a list of things that could only fail.
  ///
  /// **EACH COMMAND IS RUN THE WAY AN OPERATOR RUNS IT** -- open the palette,
  /// type its name, press Enter -- rather than by calling its act directly.
  /// Calling the act would prove the realiser works and say nothing about
  /// whether the command is REACHABLE, which is half of what "offered" means.
  ///
  /// **THE PICK IS ASSERTED BEFORE IT IS RUN.** Without that, a command whose
  /// name ranked second would still produce an observable effect -- by running
  /// something else -- and the test would pass while proving the opposite of
  /// its own name.
  #[test]
  fn every_offered_command_is_reachable_by_its_name_and_actually_does_something() {
    let vocabulary = commands::vocabulary(&crate::spine::surface());
    assert!(
      !vocabulary.is_empty(),
      "an empty palette cannot exhibit this property"
    );
    for (at, command) in vocabulary.iter().enumerate() {
      let rows = item_rows();
      let mut app = App::explore();
      app.commands = commands::vocabulary(&crate::spine::surface());
      app.point_at(rows.len());
      // Armed so every act has something to do: `back` needs somewhere above,
      // and a collection act needs to be somewhere other than its own list.
      // **THE ARM IS THE ENTITY KINDS, NOT THE THREADS LIST**, because
      // `/threads` on the threads list correctly moves nothing (it does not
      // stack the view on itself), and an arm that is one act's destination
      // would read that correct no-op as an offer that cannot perform.
      app.push(View::Entities);

      assert_eq!(
        app.on_key(key(KeyCode::Char('/')), &rows),
        Step::Continue,
        "`/` did not open the palette"
      );
      for c in command.name.chars() {
        app.on_key(key(KeyCode::Char(c)), &rows);
      }

      // Reachable BY ITS OWN NAME, and it is the one under the pick.
      let hits = app.palette();
      let picked = app
        .omnibox
        .picked(hits.len())
        .map(|p| hits[p].entry)
        .unwrap_or_else(|| {
          panic!(
            "typing `/{}` left nothing under the pick, so the command is declared and unreachable",
            command.name
          )
        });
      assert_eq!(
        picked, at,
        "typing `/{}` picked `{}` instead -- a command that cannot be reached by its own name is \
         offered in name only",
        command.name, app.commands[picked].name
      );

      // **THE BASELINE IS THE PALETTE CLOSING, NOT THE STATE BEFORE IT
      // OPENED, AND THE CONTROL IS WHAT FOUND THAT.** Running any command
      // clears the buffer and returns to OMNI, so comparing against the
      // pre-Enter state counts that bookkeeping as an effect -- and the test
      // passes for a command whose act does nothing whatever. Driving the
      // control proved it: un-arming the view stack makes `/back` a true
      // no-op at the root, and the first version of this test stayed green.
      // So the comparison is against an app that CLOSED THE PALETTE WITHOUT
      // RUNNING ANYTHING, which isolates the act from the closing.
      let mut escaped = app.clone();
      escaped.on_key(key(KeyCode::Esc), &rows);
      let step = app.on_key(key(KeyCode::Enter), &rows);
      assert!(
        step != Step::Continue || app != escaped,
        "`/{}` is offered by the palette and running it does NOTHING the palette would not have \
         done by closing. An offer that cannot perform is a menu of errors -- the defect the \
         Lotus bar shipped",
        command.name
      );
    }
  }

  /// One row per declared setting, shaped exactly as `views::settings_rows`
  /// shapes them, so the app is driven against the row kind the real renderer
  /// emits rather than against one this test invented.
  fn settings_rows() -> Vec<Row> {
    intentsvcs::settings::DECLARED
      .iter()
      .map(|s| {
        Row::named(
          s.path.to_string(),
          s.label.to_string(),
          s.default().to_string(),
          "setting",
        )
      })
      .collect()
  }

  fn on_settings() -> App {
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.push(View::Settings);
    app.point_at(settings_rows().len());
    app
  }

  /// **hv's SHAPE, DRIVEN: `/settings` PUTS THEM IN THE BODY.** The bare
  /// command navigates; it does not answer on the info row, because the whole
  /// point of the bare form is that they are all in front of you.
  #[test]
  fn the_bare_settings_command_opens_the_settings_view() {
    let rows = item_rows();
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.point_at(rows.len());
    let before = app.stack.depth();

    app.on_key(key(KeyCode::Char('/')), &rows);
    for c in "settings".chars() {
      app.on_key(key(KeyCode::Char(c)), &rows);
    }
    assert_eq!(app.on_key(key(KeyCode::Enter), &rows), Step::Continue);

    assert_eq!(
      app.stack.current(),
      &View::Settings,
      "`/settings` did not open the settings view"
    );
    assert_eq!(app.stack.depth(), before + 1);
    assert_eq!(app.mode, Mode::Omni, "running a command left the composer");
    assert!(
      app.omnibox.is_empty(),
      "the palette buffer survived the command"
    );

    // **AND IT CAN BE LEFT** -- `AC-17.7`'s no-trap property, asked of the one
    // view that is not derived from the declaration.
    app.on_key(key(KeyCode::Backspace), &rows);
    assert_ne!(
      app.stack.current(),
      &View::Settings,
      "the settings view could be entered and not left"
    );
  }

  /// **`/settings editing.mode` READS ONE VALUE AND GOES NOWHERE.** The
  /// argument form is a question, not a destination -- and the depth check is
  /// what tells the two apart, since both would clear the buffer.
  #[test]
  fn a_settings_command_with_an_argument_asks_for_that_one_value() {
    let rows = item_rows();
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.point_at(rows.len());
    let before = app.stack.depth();

    app.on_key(key(KeyCode::Char('/')), &rows);
    for c in "settings editing.mode".chars() {
      app.on_key(key(KeyCode::Char(c)), &rows);
    }
    assert_eq!(
      app.on_key(key(KeyCode::Enter), &rows),
      Step::ShowSetting("editing.mode".into()),
      "the argument did not reach the act"
    );
    assert_eq!(
      app.stack.depth(),
      before,
      "reading one setting navigated somewhere"
    );
  }

  /// **`⏎` ON A SETTING PICKS THE NEXT DECLARED VALUE.** Held over every
  /// declared setting rather than over the one that exists today, and against
  /// `next_after` rather than against a literal -- a test naming `vi` here
  /// would be asserting the declaration back at itself.
  #[test]
  fn enter_on_a_setting_row_asks_for_its_next_declared_value() {
    let rows = settings_rows();
    for (at, setting) in intentsvcs::settings::DECLARED.iter().enumerate() {
      let mut app = on_settings();
      app.focus = Focus::first(rows.len()).and_then(|f| f.at(at));
      assert_eq!(
        app.on_key(key(KeyCode::Enter), &rows),
        Step::SetSetting {
          path: setting.path.to_string(),
          value: setting.next_after(setting.default()).to_string(),
        },
        "`{}` did not cycle to its next declared value",
        setting.path
      );
      assert_eq!(
        app.mode,
        Mode::Omni,
        "changing a setting left the composer -- a setting row is not a collector"
      );
    }
  }

  /// `AT-17.14` (the writer half; the renderer half is in `tui/views.rs`).
  ///
  /// **`AC-17.14`'s REFUSAL, WITH A POSITIVE CONTROL ON THE GUARD.**
  ///
  /// The renderer builds rows from the allow-list, so no undeclared row can
  /// occur today -- which means the guard against one is unfalsifiable from
  /// real data, and an unfalsifiable guard is indistinguishable from a missing
  /// one. So the row is planted: a `setting` row named `intent_version`, the
  /// exact key the criterion names as a migration marker. **The write must not
  /// happen, and the control is the row beside it** -- a declared setting on
  /// the same screen, which must still work, or this test would pass just as
  /// well against an app that refuses every setting.
  #[test]
  fn a_setting_row_the_allow_list_does_not_carry_is_refused_rather_than_written() {
    let planted = vec![
      Row::named(
        "intent_version".to_string(),
        "intent version".to_string(),
        "3.0.0".to_string(),
        "setting",
      ),
      Row::named(
        "editing.mode".to_string(),
        "editing mode".to_string(),
        "emacs".to_string(),
        "setting",
      ),
    ];

    let mut app = on_settings();
    app.point_at(planted.len());
    app.focus = Focus::first(planted.len());
    let step = app.on_key(key(KeyCode::Enter), &planted);
    assert_eq!(
      step,
      Step::Continue,
      "the migration marker was offered a write -- writability is not permission"
    );
    assert!(
      app.notice.contains("intent_version"),
      "the refusal does not say what was refused: {:?}",
      app.notice
    );

    // The control: the guard refuses the undeclared row and NOT every row.
    let mut app = on_settings();
    app.point_at(planted.len());
    app.focus = Focus::first(planted.len()).and_then(|f| f.at(1));
    assert!(
      matches!(
        app.on_key(key(KeyCode::Enter), &planted),
        Step::SetSetting { .. }
      ),
      "the declared setting beside it was refused too, so this test would pass against an app \
       that simply never writes"
    );
  }

  /// A composer under the vi keymap holding `typed`, caret at the end.
  fn in_vi(typed: &str) -> App {
    let mut app = App::explore();
    app.keymap = keys::Keymap::Vi;
    for c in typed.chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    app
  }

  /// **THE SETTING IS THE ONLY DOOR INTO NORMAL MODE**, so an operator who
  /// never asked for vi cannot be put in a composer that swallows letters.
  /// Named in [`App::vi_normal`]'s own note, and this is it.
  #[test]
  fn vi_normal_is_unreachable_under_the_emacs_keymap() {
    let mut app = App::explore();
    assert_eq!(app.keymap, keys::Keymap::Emacs, "the default is not emacs");
    for c in "56".chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    for _ in 0..4 {
      app.on_key(esc(), &[]);
      assert!(
        !app.vi_normal,
        "Esc reached vi's normal mode under the emacs keymap"
      );
    }
    // The control: Esc under emacs still does its own job.
    let mut app = App::explore();
    app.on_key(key(KeyCode::Char('5')), &[]);
    app.on_key(esc(), &[]);
    assert!(
      app.omnibox.is_empty(),
      "Esc under emacs stopped clearing the query, so the check above proves nothing"
    );
  }

  /// **ESC ENTERS NORMAL MODE AND A SECOND ESC STILL DOES WHAT ESC ALWAYS
  /// DID** -- §3's invariant, at the one key vi wanted to take.
  #[test]
  fn esc_under_vi_enters_normal_mode_and_the_next_esc_still_clears() {
    let mut app = in_vi("56");
    app.on_key(esc(), &[]);
    assert!(app.vi_normal, "Esc did not reach normal mode under vi");
    assert_eq!(
      app.omnibox.buffer, "56",
      "the first Esc cleared the query as well as changing mode -- one key, two jobs"
    );
    assert_eq!(
      app.mode,
      Mode::Omni,
      "normal mode changed the machine's mode"
    );

    app.on_key(esc(), &[]);
    assert!(
      app.omnibox.is_empty(),
      "the second Esc did not clear the query"
    );
    assert!(
      !app.vi_normal,
      "clearing the query left the operator in normal mode with nothing to edit"
    );
  }

  /// **A LETTER IN NORMAL MODE MOVES OR DELETES; IT NEVER TYPES ITSELF.**
  /// Driven over the motions rather than one of them, and each asserts the
  /// buffer is UNCHANGED -- a normal-mode key that inserted would fail here
  /// even if the caret happened to land right.
  #[test]
  fn a_letter_in_vi_normal_mode_never_reaches_the_buffer() {
    for motion in ['h', 'l', '0', '$', 'w', 'b', 'z'] {
      let mut app = in_vi("st ST0056");
      app.on_key(esc(), &[]);
      app.on_key(key(KeyCode::Char(motion)), &[]);
      assert_eq!(
        app.omnibox.buffer, "st ST0056",
        "`{motion}` in normal mode reached the buffer"
      );
      assert!(
        app.vi_normal,
        "`{motion}` in normal mode dropped back to insert"
      );
    }

    // The motions actually MOVE, or the check above would pass against a
    // composer that ignores normal mode entirely.
    let mut app = in_vi("st ST0056");
    app.on_key(esc(), &[]);
    let end = app.omnibox.cursor();
    app.on_key(key(KeyCode::Char('0')), &[]);
    assert_eq!(app.omnibox.cursor(), 0, "`0` did not reach the start");
    app.on_key(key(KeyCode::Char('$')), &[]);
    assert_eq!(app.omnibox.cursor(), end, "`$` did not reach the end");
    app.on_key(key(KeyCode::Char('b')), &[]);
    assert_eq!(
      app.omnibox.cursor(),
      3,
      "`b` did not land on the start of the last word"
    );
  }

  /// `x` deletes under the caret and stays in normal mode; `i`/`a`/`A` return
  /// to insert and land the caret where vi lands it.
  #[test]
  fn the_insert_commands_return_to_insert_and_the_edit_commands_do_not() {
    let mut app = in_vi("abc");
    app.on_key(esc(), &[]);
    app.on_key(key(KeyCode::Char('0')), &[]);
    app.on_key(key(KeyCode::Char('x')), &[]);
    assert_eq!(
      app.omnibox.buffer, "bc",
      "`x` did not delete under the caret"
    );
    assert!(app.vi_normal, "`x` left normal mode");

    app.on_key(key(KeyCode::Char('A')), &[]);
    assert!(!app.vi_normal, "`A` did not return to insert");
    app.on_key(key(KeyCode::Char('d')), &[]);
    assert_eq!(
      app.omnibox.buffer, "bcd",
      "after `A` the composer did not take the letter at the end"
    );

    let mut app = in_vi("abc");
    app.on_key(esc(), &[]);
    app.on_key(key(KeyCode::Char('I')), &[]);
    app.on_key(key(KeyCode::Char('z')), &[]);
    assert_eq!(
      app.omnibox.buffer, "zabc",
      "`I` did not insert at the start"
    );
  }

  /// **THE PALETTE GETS NORMAL MODE TOO**, because it is the same composer --
  /// and its sigil floor still holds, so `0` cannot park the caret before the
  /// `/` and a following insert cannot break the palette out of MENU.
  #[test]
  fn vi_normal_reaches_the_palette_and_respects_the_sigil() {
    let mut app = App::explore();
    app.keymap = keys::Keymap::Vi;
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.on_key(key(KeyCode::Char('/')), &[]);
    for c in "quit".chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    app.on_key(esc(), &[]);
    assert!(
      app.vi_normal,
      "Esc in the palette did not reach normal mode"
    );
    assert_eq!(app.mode, Mode::Menu, "the first Esc closed the palette");

    app.on_key(key(KeyCode::Char('0')), &[]);
    assert_eq!(
      app.omnibox.cursor(),
      1,
      "`0` crossed the sigil floor, so the palette could be typed out of"
    );

    // And the second Esc still closes it, as it always did.
    app.on_key(esc(), &[]);
    assert_eq!(
      app.mode,
      Mode::Omni,
      "the second Esc did not close the palette"
    );
  }

  /// **`/help` OPENS THE REFERENCE IN THE BODY AND CAN BE LEFT.** hv asked
  /// whether `$EDITOR` in read-only mode would do it; it would not -- there is
  /// no portable read-only flag -- and help is a table rather than prose, so
  /// the body is where it belongs. See `super::help`.
  #[test]
  fn the_help_command_opens_the_reference_in_the_body() {
    let rows = item_rows();
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.point_at(rows.len());

    app.on_key(key(KeyCode::Char('/')), &rows);
    for c in "help".chars() {
      app.on_key(key(KeyCode::Char(c)), &rows);
    }
    assert_eq!(app.on_key(key(KeyCode::Enter), &rows), Step::Continue);
    assert_eq!(
      app.stack.current(),
      &View::Help { of: None },
      "`/help` did not open the help view"
    );

    let page = super::super::help::rows(
      keys::Keymap::Emacs,
      &crate::spine::build(&crate::dispatch::table()),
      None,
    );
    assert!(!page.is_empty(), "the help view opened on nothing");

    // **ENTER ON A REFERENCE ROW IS A DECLARED NO-OP, NOT A BROKEN DOOR.**
    // Without the label arm it reaches *this row opens nothing yet*, which
    // promises a future that is not coming.
    let mut app = app.clone();
    app.point_at(page.len());
    let before = app.clone();
    assert_eq!(app.on_key(key(KeyCode::Enter), &page), Step::Continue);
    assert_eq!(
      app, before,
      "Enter on a reference row changed something -- it must do nothing at all"
    );
    assert!(
      app.notice.is_empty(),
      "Enter on a reference row left a notice: {:?}",
      app.notice
    );

    // And it leaves the way every view leaves.
    app.on_key(key(KeyCode::Backspace), &page);
    assert_ne!(
      app.stack.current(),
      &View::Help { of: None },
      "the help view could be entered and not left"
    );
  }

  /// **hv's DEFECT, DRIVEN AS A KEYSTROKE: `C-a` USED TO TYPE AN `a`.**
  /// Every control chord fell through the keymap's `Char(_)` arm and was
  /// inserted, so the composer had no editing keys and silently mistyped
  /// instead of saying it did not understand.
  #[test]
  fn a_control_chord_edits_the_composer_and_never_types_itself() {
    let ctrl = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    let mut app = App::explore();
    for c in "56".chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    assert_eq!(app.omnibox.buffer, "56");

    // C-a goes home; it must not insert an `a`.
    app.on_key(ctrl('a'), &[]);
    assert_eq!(
      app.omnibox.buffer, "56",
      "C-a typed itself into the buffer -- the defect hv reported"
    );
    assert_eq!(app.omnibox.cursor(), 0, "C-a must move the caret home");

    // And typing now lands at the caret.
    app.on_key(key(KeyCode::Char('S')), &[]);
    assert_eq!(app.omnibox.buffer, "S56");

    app.on_key(ctrl('e'), &[]);
    assert_eq!(
      app.omnibox.cursor(),
      3,
      "C-e must move the caret to the end"
    );

    app.on_key(ctrl('u'), &[]);
    assert_eq!(app.omnibox.buffer, "", "C-u must kill back to the start");

    // **AN UNBOUND CHORD IS SWALLOWED, NOT TYPED.** This is the general form
    // of the defect rather than the instance: the next chord nobody binds must
    // also do nothing.
    for c in "56".chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    app.on_key(ctrl('x'), &[]);
    assert_eq!(
      app.omnibox.buffer, "56",
      "an unbound control chord inserted its letter"
    );
  }

  /// The palette collects through the SAME editing keymap, because it is the
  /// same composer -- a second dispatcher would drift the first time a binding
  /// was added to one of them.
  #[test]
  fn the_palette_gets_the_same_editing_keys_as_the_composer() {
    let ctrl = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.on_key(key(KeyCode::Char('/')), &[]);
    for c in "quit".chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    assert_eq!(app.omnibox.buffer, "/quit");
    app.on_key(ctrl('a'), &[]);
    assert_eq!(
      app.omnibox.cursor(),
      1,
      "C-a in the palette must land AFTER the sigil -- at column 0 the next \
       character would be typed in front of it and close the palette"
    );
    assert_eq!(
      app.mode,
      Mode::Menu,
      "a caret motion must not leave the palette"
    );
    app.on_key(ctrl('e'), &[]);
    app.on_key(ctrl('w'), &[]);
    assert_eq!(
      app.omnibox.buffer, "/",
      "C-w must kill the word and leave the sigil"
    );
    assert_eq!(
      app.mode,
      Mode::Menu,
      "killing the query is not erasing the sigil"
    );
  }

  /// **`/{cmd} ...` REACHES THE REALISER AS A WHOLE ARGV, PROGRAM NAME AND
  /// ALL** -- hv's ruling of 2026-09-02, driven at the keys rather than
  /// asserted about `argv_for` alone.
  ///
  /// The argv is what `spine::parse` receives, and `clap` reads its first
  /// element as the binary. A caller that forgot it would lose the verb
  /// silently: `intent` would be parsed as the program, `st` as the command,
  /// and `done` as its argument -- which is a plausible-looking run of the
  /// wrong command.
  ///
  /// **`/st done ST0056` IS THE FIXTURE ON PURPOSE.** hv was told in as many
  /// words that a mutation would run from a one-line prompt with no
  /// confirmation, and ruled do it; the test that stands behind that ruling
  /// should be the mutation and not a listing.
  #[test]
  fn a_cli_command_and_its_arguments_reach_the_realiser_as_one_argv() {
    let mut app = App::explore();
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.on_key(key(KeyCode::Char('/')), &[]);
    for c in "st done ST0056".chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    // The palette must still be offering `st` while the argument is typed --
    // the same property `/settings <path>` needed, and the reason the query
    // and the argument are split at the first space.
    let hits = app.palette();
    assert!(
      !hits.is_empty(),
      "the palette emptied out while the command's arguments were being typed"
    );
    assert_eq!(
      app.commands[hits[0].entry].act,
      Act::Cli("st".to_string()),
      "the best match for `/st done ST0056` is not the `st` command"
    );

    let step = app.on_key(key(KeyCode::Enter), &[]);
    assert_eq!(
      step,
      Step::Run(vec![
        "intent".to_string(),
        "st".to_string(),
        "done".to_string(),
        "ST0056".to_string()
      ]),
      "Enter did not hand the realiser the argv a shell would have produced"
    );
    assert_eq!(
      app.mode,
      Mode::Omni,
      "running a command left the operator in the palette"
    );
  }

  /// **A COMMAND WITH NO ARGUMENTS IS STILL A WHOLE ARGV**, and the empty tail
  /// contributes nothing rather than an empty string. An `argv` carrying `""`
  /// is not the same invocation: `clap` would read it as a positional the
  /// operator never typed.
  #[test]
  fn a_bare_cli_command_carries_no_empty_argument() {
    assert_eq!(
      argv_for("todo", ""),
      vec!["intent".to_string(), "todo".to_string()],
      "an absent argument became an argument"
    );
    assert_eq!(
      argv_for("st", "   list   "),
      vec!["intent".to_string(), "st".to_string(), "list".to_string()],
      "surrounding whitespace became arguments"
    );
  }

  /// Type `/{typed}` into a fresh palette and press Enter.
  fn run_palette(app: &mut App, typed: &str) -> Step {
    app.commands = commands::vocabulary(&crate::spine::surface());
    app.on_key(key(KeyCode::Char('/')), &[]);
    for c in typed.chars() {
      app.on_key(key(KeyCode::Char(c)), &[]);
    }
    app.on_key(key(KeyCode::Enter), &[])
  }

  /// `AT-01.1` (ST0074 WP-01), with the arm below it.
  ///
  /// hv, 2026-09-13: *both /threads and /issues SHOULD be natively handled by
  /// the TUI.* **ROOTED AT THE ENTITY KINDS**, because the shipped root is the
  /// threads list and `/threads` from there correctly moves nothing -- so a root
  /// of threads could not tell an act that opens the view from one that does
  /// nothing at all.
  #[test]
  fn slash_threads_and_slash_issues_open_their_collections() {
    for (typed, kind) in [("threads", "thread"), ("issues", "issue")] {
      let mut app = App::rooted_at(View::Entities);
      let step = run_palette(&mut app, typed);
      assert_eq!(
        step,
        Step::Continue,
        "`/{typed}` handed the realiser work instead of opening a view"
      );
      assert_eq!(
        app.stack.current(),
        &View::Collection {
          kind: kind.to_string()
        },
        "`/{typed}` did not open the {kind} collection"
      );
      assert_eq!(app.stack.depth(), 2, "`/{typed}` did not push one view");
    }
  }

  /// A directory holding just enough to be an Intent project.
  fn project_at(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("intent/.config")).expect("config dir");
    std::fs::write(
      intentsvcs::project::Project::config_path(root),
      r#"{"intent_version": "3.0.3"}"#,
    )
    .expect("config");
  }

  /// ST0086 AT-03.2
  ///
  /// ST0086 AC-03.2: `/estate` in the omnibox opens the estate, `/estate` on it
  /// pushes nothing, and an argument is refused in words rather than run.
  #[test]
  fn slash_estate_opens_the_estate_once_and_takes_no_argument() {
    let mut app = App::explore();
    assert_eq!(run_palette(&mut app, "estate"), Step::Continue);
    assert_eq!(
      app.stack.current(),
      &View::Estate,
      "`/estate` did not open the estate"
    );
    let depth = app.stack.depth();
    run_palette(&mut app, "estate");
    assert_eq!(
      app.stack.depth(),
      depth,
      "`/estate` on the estate pushed it again"
    );
    run_palette(&mut app, "estate now");
    assert_eq!(app.stack.depth(), depth, "`/estate now` pushed a view");
    assert!(
      app.notice.contains("takes no argument"),
      "an argument was not refused in words: {:?}",
      app.notice
    );
  }

  /// Issue I0ffa754 (hv decision 174): **`/note` OPENS THE INFO ROW'S NOTE AS A
  /// READING, THE ARROWS SCROLL IT, AND ESC CLOSES IT.** The second Esc is the
  /// control on the first: with nothing open, Esc must still change nothing.
  #[test]
  fn slash_note_opens_the_info_rows_note_scrolls_it_and_esc_closes_it() {
    let mut app = App::explore();
    app.notice = "level 1: by name; level 3: stale; run `intent index resolve`".into();
    assert_eq!(run_palette(&mut app, commands::NOTE), Step::Continue);
    assert_eq!(
      app.note,
      Some(Detail::Contents(app.notice.clone())),
      "`/note` did not open the info row's note"
    );
    assert_eq!(
      app.pane(&[]),
      Pane::Detail,
      "the open note does not hold the keys"
    );
    assert!(
      !app.shows_notice(),
      "the info row still repeats the note that the pane shows whole"
    );

    app.page_rows = 4;
    app.detail_rows = 5;
    app.on_key(key(KeyCode::Down), &[]);
    assert_eq!(app.detail_scroll, 1, "Down did not scroll the note");

    app.on_key(esc(), &[]);
    assert_eq!(app.note, None, "Esc did not close the note");
    assert_eq!(app.detail_scroll, 0, "the note's offset outlived the note");
    assert!(
      app.shows_notice(),
      "the closed note left the info row empty"
    );
    let closed = app.clone();
    app.on_key(esc(), &[]);
    assert_eq!(app, closed, "Esc with nothing open changed something");
  }

  /// Issue I0ffa754: **AN EMPTY INFO ROW AND AN ARGUMENT ARE REFUSED IN WORDS,
  /// AND NEWS THAT COMES WHILE THE NOTE IS OPEN STILL SHOWS.** A pane opened on
  /// nothing would say nothing about why.
  #[test]
  fn slash_note_refuses_an_empty_row_and_an_argument_and_hides_no_news() {
    let mut app = App::explore();
    run_palette(&mut app, commands::NOTE);
    assert_eq!(app.note, None, "`/note` opened a pane on an empty info row");
    assert!(
      app.notice.contains("holds no note"),
      "an empty info row was not refused in words: {:?}",
      app.notice
    );

    app.notice = "level 3: stale".into();
    run_palette(&mut app, "note now");
    assert_eq!(app.note, None, "`/note now` opened the note");
    assert!(
      app.notice.contains("takes no argument"),
      "an argument was not refused in words: {:?}",
      app.notice
    );

    app.notice = "level 3: stale".into();
    run_palette(&mut app, commands::NOTE);
    app.notice = "title saved".into();
    assert!(
      app.shows_notice(),
      "news that came while the note was open did not reach the info row"
    );
  }

  /// Issue I0ffa754: **TAB LEAVES THE NOTE FOR THE LIST, AND A NEW VIEW CLOSES
  /// IT**, as a new view closes every pane. The rows carry detail of their own,
  /// so the list is where the keys must land, not the row's pane.
  #[test]
  fn tab_and_a_new_view_close_the_note() {
    let rows = reading_rows();
    let mut app = on_rows(rows.len());
    app.notice = "level 3: stale".into();
    run_palette(&mut app, commands::NOTE);
    app.on_key(tab(), &rows);
    assert_eq!(app.note, None, "Tab did not close the note");
    assert_eq!(
      app.pane(&rows),
      Pane::List,
      "Tab from the note did not land in the list"
    );

    run_palette(&mut app, commands::NOTE);
    assert!(app.note.is_some(), "`/note` did not open the note again");
    app.point_at(rows.len());
    assert_eq!(app.note, None, "a new view kept the last view's note");
  }

  /// `AT-04.1` (ST0074 WP-04, issue 0418): `/projects` opens the registry's
  /// projects as a list in the explorer, and Enter on one chooses it, which
  /// the run loop reads as the project to switch to.
  #[test]
  fn slash_projects_lists_the_projects_and_enter_chooses_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (alpha, beta) = (dir.path().join("alpha"), dir.path().join("beta"));
    project_at(&alpha);
    project_at(&beta);
    let mut app = App::explore();
    assert_eq!(run_palette(&mut app, "projects"), Step::Continue);
    assert_eq!(
      app.stack.current(),
      &View::Projects,
      "`/projects` did not open the list"
    );
    run_palette(&mut app, "projects");
    assert_eq!(
      app.stack.depth(),
      2,
      "`/projects` on the list pushed it again"
    );

    let rows = super::super::views::project_rows(&[alpha.clone(), beta.clone()]);
    assert_eq!(
      rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(),
      ["alpha", "beta"]
    );
    app.point_at(rows.len());
    app.on_key(key(KeyCode::Down), &rows);
    app.on_key(key(KeyCode::Enter), &rows);
    assert_eq!(
      super::super::run::chosen_project(&mut app),
      Some(beta),
      "Enter on a project row did not choose that project"
    );
  }

  /// `AT-04.2` (ST0074 WP-04, issue 0418): with no project open the explorer
  /// starts on the projects list, a root that is no longer a project is listed
  /// and refused with the reason, an empty registry says how to fill it, and
  /// `/quit` leaves for the shell.
  #[test]
  fn with_no_project_the_list_is_the_root_and_quit_leaves() {
    let mut app = App::rooted_at(View::Projects);
    let empty = super::super::views::project_rows(&[]);
    assert!(empty[0].value.contains("intent discover"));

    let gone = std::path::PathBuf::from("/nowhere/at/all");
    let rows = super::super::views::project_rows(std::slice::from_ref(&gone));
    assert!(rows[0].value.ends_with("(missing)"));
    app.point_at(rows.len());
    app.on_key(key(KeyCode::Enter), &rows);
    assert_eq!(super::super::run::chosen_project(&mut app), None);
    assert_eq!(
      app.stack.current(),
      &View::Projects,
      "a refused project left the list"
    );
    assert!(app.notice.contains("no longer an Intent project"));

    assert_eq!(run_palette(&mut app, "quit"), Step::Quit);
  }

  /// **ALREADY THERE MOVES NOTHING**: `/threads` on the threads list must not
  /// stack the view on itself.
  #[test]
  fn slash_threads_on_the_threads_list_does_not_stack_it_again() {
    let mut app = App::explore();
    run_palette(&mut app, "threads");
    assert_eq!(
      app.stack.depth(),
      1,
      "`/threads` on the threads list pushed a second copy of it"
    );
  }

  /// **`/issues add ...` STILL RUNS THE CLI**, which is the half of the change
  /// that keeps the verb; and `/threads` has no verb, so its argument is
  /// refused where the operator reads it and nothing moves.
  #[test]
  fn a_collection_act_given_arguments_runs_its_verb_or_refuses() {
    let mut app = App::explore();
    assert_eq!(
      run_palette(&mut app, "issues add A defect"),
      Step::Run(
        ["intent", "issues", "add", "A", "defect"]
          .map(str::to_string)
          .to_vec()
      ),
      "`/issues add A defect` did not reach `intent issues add`"
    );

    let mut app = App::rooted_at(View::Entities);
    assert_eq!(run_palette(&mut app, "threads list"), Step::Continue);
    assert_eq!(
      app.stack.depth(),
      1,
      "`/threads list` moved the view although it was refused"
    );
    assert!(
      app.notice.contains("takes no argument"),
      "`/threads list` was refused in silence: the notice reads `{}`",
      app.notice
    );
  }
}
