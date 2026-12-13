//! The Quick CSS pop-up from the Themes tab: a text box whose CSS applies on
//! top of the theme a moment after typing stops, the problems it has by line,
//! and a switch that leaves it out without losing it.

use std::{
   sync::{
      Arc,
      Mutex,
      OnceLock,
      PoisonError,
      atomic::{
         AtomicBool,
         AtomicU64,
         Ordering,
      },
   },
   time::Duration,
};

use phoenix_runtime::{
   Align,
   ButtonStyle,
   DialogSize,
   PageEvent,
   PageKind,
   PageNode,
   Platform as _,
   Space,
   TextStyle,
};
use phoenix_themes::{
   ThemeSpec,
   read_contained_theme,
};

use crate::{
   looks,
   mana_theme,
   modal::{
      self,
      ModalButton,
      ModalSection,
      PageModalSpec,
   },
};

/// How long typing has to stop before the CSS applies, so a burst of keys
/// re-reads the theme once.
const QUICK_AFTER: Duration = Duration::from_millis(400);
/// Problems listed under the box before the rest are counted.
const SHOWN_PROBLEMS: usize = 10;
/// The page's tree, apart from wasm pages (from 1) and theme settings
/// (from 1 << 62). One tree for every opening, so its text box is reused.
const TREE: u64 = 1 << 61;
const REFERENCE: &str = "https://github.com/ivycord/ivycord/blob/main/docs/element-rules.md";
/// Discord's red, for problems.
const DANGER: u32 = 0x00ED_4245;

const KEY_SWITCH: u32 = 1;
const KEY_REFERENCE: u32 = 2;
const KEY_FIELD: u32 = 3;

struct Editor {
   /// The page id on screen.
   shown:         u64,
   text:          String,
   on:            bool,
   problems:      Vec<String>,
   /// Why the last save failed.
   failed:        Option<String>,
   /// Clear was pressed once and asks again before emptying the box.
   confirm_clear: bool,
}

static EDITOR: Mutex<Option<Editor>> = Mutex::new(None);
/// Taken while the pop-up opens, so two quick clicks open one.
static OPENING: Mutex<()> = Mutex::new(());
/// The text typed and not saved yet.
static PENDING: Mutex<Option<String>> = Mutex::new(None);
/// Whether the save worker runs.
static SAVING: AtomicBool = AtomicBool::new(false);
/// Counts keystrokes, so the worker sees typing that went on while it slept.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Taken while a save writes, so a flush and the worker never interleave.
static WRITING: Mutex<()> = Mutex::new(());

/// Opens the pop-up with the saved Quick CSS.
pub(super) fn open() {
   std::thread::spawn(|| {
      if !modal::hooked() {
         phoenix_ui_desktop::toast("Quick CSS needs Discord's dialogs, which this build doesn't have");
         return;
      }
      let _opening = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
      // A save still waiting is newer than `themes.json`.
      save_pending();
      let text = mana_theme::quick_css();
      let mut editor = Editor {
         shown: 0,
         problems: problems(active_theme().as_ref(), &text),
         text,
         on: mana_theme::quick_css_enabled(),
         failed: None,
         confirm_clear: false,
      };
      modal::refill_page_fields();
      let id = Arc::new(OnceLock::<u64>::new());
      let closing = Arc::clone(&id);
      let closed: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
         if let Some(&shown) = closing.get() {
            close(shown);
         }
      });
      editor.shown = modal::open_page_closing(page(&editor), Some(closed));
      let _ = id.set(editor.shown);
      *EDITOR.lock().unwrap_or_else(PoisonError::into_inner) = Some(editor);
   });
}

/// Forgets the pop-up shown as `shown` once it closed, saving what was typed.
fn close(shown: u64) {
   let mut slot = EDITOR.lock().unwrap_or_else(PoisonError::into_inner);
   if slot.as_ref().is_some_and(|editor| editor.shown == shown) {
      *slot = None;
   }
   drop(slot);
   save_pending();
}

/// Closes the pop-up from its Done button.
fn done() {
   let shown = EDITOR
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .as_ref()
      .map(|editor| editor.shown);
   if let Some(shown) = shown {
      modal::close_page(shown);
      close(shown);
   }
}

fn change(event: PageEvent) {
   match event {
      PageEvent::Typed(KEY_FIELD, text) => typed(text),
      PageEvent::Toggled(KEY_SWITCH, on) => switch(on),
      PageEvent::Pressed(KEY_REFERENCE) => {
         if let Err(err) = crate::Desktop.open_url(REFERENCE) {
            log::warn!("quick css: opening the reference: {err:?}");
            phoenix_ui_desktop::toast("Couldn't open the reference");
         }
      },
      _ => {},
   }
}

/// Keeps what was typed and saves it once typing stops.
fn typed(text: String) {
   let mut slot = EDITOR.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(editor) = slot.as_mut() else {
      return;
   };
   if editor.text == text {
      return;
   }
   editor.text.clone_from(&text);
   let redraw = std::mem::take(&mut editor.confirm_clear).then(|| (editor.shown, page(editor)));
   drop(slot);
   if let Some((shown, page)) = redraw {
      modal::replace_page(shown, page);
   }
   *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(text);
   save_soon();
}

/// Turns Quick CSS on or off, saving what was typed first.
fn switch(on: bool) {
   save_pending();
   let result = mana_theme::set_quick_css_enabled(on);
   let theme = active_theme();
   let mut slot = EDITOR.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(editor) = slot.as_mut() else {
      return;
   };
   match result {
      Ok(()) => {
         editor.on = on;
         editor.failed = None;
      },
      Err(err) => editor.failed = Some(err),
   }
   editor.problems = problems(theme.as_ref(), &editor.text);
   let (shown, page) = (editor.shown, page(editor));
   drop(slot);
   modal::replace_page(shown, page);
}

/// Asks once, then empties the box and saves that right away.
fn clear() {
   let mut slot = EDITOR.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(editor) = slot.as_mut() else {
      return;
   };
   if !editor.confirm_clear {
      editor.confirm_clear = true;
      let (shown, page) = (editor.shown, page(editor));
      drop(slot);
      modal::replace_page(shown, page);
      return;
   }
   drop(slot);
   let _turn = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
   PENDING.lock().unwrap_or_else(PoisonError::into_inner).take();
   let result = mana_theme::set_quick_css("");
   let mut slot = EDITOR.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(editor) = slot.as_mut() else {
      return;
   };
   editor.text.clear();
   editor.problems.clear();
   editor.confirm_clear = false;
   editor.failed = result.err();
   let (shown, page) = (editor.shown, page(editor));
   drop(slot);
   // The box shows what it holds until refilled from the page.
   modal::refill_page_fields();
   modal::replace_page(shown, page);
}

/// Saves [`PENDING`] once keystrokes stop for [`QUICK_AFTER`]. One worker
/// runs at a time and takes what is typed while it sleeps.
fn save_soon() {
   ASKED.fetch_add(1, Ordering::AcqRel);
   if SAVING.swap(true, Ordering::AcqRel) {
      return;
   }
   std::thread::spawn(|| {
      loop {
         let asked = ASKED.load(Ordering::Acquire);
         std::thread::sleep(QUICK_AFTER);
         if ASKED.load(Ordering::Acquire) != asked {
            continue;
         }
         save_pending();
         SAVING.store(false, Ordering::Release);
         // A keystroke between the check and the store saw this worker still
         // running, so it goes on, unless a new worker took over.
         if ASKED.load(Ordering::Acquire) == asked || SAVING.swap(true, Ordering::AcqRel) {
            break;
         }
      }
   });
}

/// Saves the text typed and not saved yet, then shows its problems.
fn save_pending() {
   let _turn = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(text) = PENDING.lock().unwrap_or_else(PoisonError::into_inner).take() else {
      return;
   };
   let result = mana_theme::set_quick_css(&text);
   if let Err(err) = &result {
      log::warn!("quick css: saving: {err}");
   }
   let found = problems(active_theme().as_ref(), &text);
   let mut slot = EDITOR.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(editor) = slot.as_mut() else {
      if result.is_err() {
         phoenix_ui_desktop::toast("Quick CSS couldn't be saved");
      }
      return;
   };
   editor.failed = result.err();
   // Typing went on: the next save shows the newer text's problems.
   if editor.text == text {
      editor.problems = found;
   }
   let (shown, page) = (editor.shown, page(editor));
   drop(slot);
   modal::replace_page(shown, page);
}

/// The saved theme in effect with its picks, which Quick CSS is read over.
fn active_theme() -> Option<ThemeSpec> {
   let file = looks::active_file()?;
   let raw = read_contained_theme(&looks::themes_dir(), &file).ok()?;
   let spec = ThemeSpec::parse_file(&file, &raw).ok()?;
   Some(spec.with_picked(mana_theme::theme_settings(&file)))
}

/// What `css` gets wrong, read over `theme` as the apply reads it, so a
/// variable the theme sets is no problem. Only Quick CSS's own lines show,
/// the first [`SHOWN_PROBLEMS`] and then a count.
fn problems(theme: Option<&ThemeSpec>, css: &str) -> Vec<String> {
   if css.trim().is_empty() {
      return Vec::new();
   }
   let quick = ThemeSpec::parse_css(css);
   let found: Vec<_> = theme.map_or_else(
      || quick.elements().problems,
      |theme| {
         theme
            .merge(&quick)
            .elements()
            .problems
            .into_iter()
            .filter(|problem| problem.text != 0)
            .collect()
      },
   );
   let mut lines: Vec<String> = found
      .iter()
      .take(SHOWN_PROBLEMS)
      .map(ToString::to_string)
      .collect();
   if found.len() > SHOWN_PROBLEMS {
      lines.push(format!("+{} more", found.len() - SHOWN_PROBLEMS));
   }
   lines
}

fn page(editor: &Editor) -> PageModalSpec {
   let mut header = node(10, PageKind::Row {
      gap:   Space::Md,
      align: Align::Center,
      wrap:  true,
   });
   header.children = vec![
      text(
         11,
         "Phoenix CSS: color variables and #element rules. Browser and Vencord snippets won't \
          work.",
         TextStyle::Muted,
         None,
      ),
      node(KEY_REFERENCE, PageKind::Button {
         label:    "Reference".to_owned(),
         icon:     None,
         style:    ButtonStyle::Secondary,
         active:   false,
         disabled: false,
      }),
      node(KEY_SWITCH, PageKind::Toggle {
         label: "On".to_owned(),
         on:    editor.on,
      }),
   ];
   let mut root = node(0, PageKind::Column {
      gap:   Space::Md,
      align: Align::Stretch,
   });
   root.children = vec![header, field(&editor.text)];
   let mut key = 100;
   let mut line = |words: String, color: Option<u32>| {
      key += 1;
      text(key, &words, TextStyle::Muted, color)
   };
   if let Some(failed) = &editor.failed {
      root.children.push(line(format!("Couldn't save: {failed}"), Some(DANGER)));
   }
   if !editor.on {
      root.children.push(line(
         "Quick CSS is off, so the theme shows without it.".to_owned(),
         None,
      ));
   } else if editor.problems.is_empty() && !editor.text.trim().is_empty() {
      root.children.push(line("Quick CSS loaded with no problems.".to_owned(), None));
   }
   for problem in &editor.problems {
      root.children.push(line(problem.clone(), Some(DANGER)));
   }
   let on_event: Arc<dyn Fn(PageEvent) + Send + Sync> = Arc::new(change);
   PageModalSpec {
      title:    "Quick CSS".to_owned(),
      sections: vec![
         ModalSection::Tree {
            page: TREE,
            root,
            on_event,
         },
         ModalSection::Dialog {
            subtitle: Some("Applies on top of your theme as you type.".to_owned()),
            size:     DialogSize::Large,
         },
         ModalSection::Footer(vec![
            ModalButton {
               label:    if editor.confirm_clear { "Really clear?" } else { "Clear" }.to_owned(),
               danger:   true,
               primary:  false,
               on_press: Arc::new(clear),
            },
            ModalButton {
               label:    "Done".to_owned(),
               danger:   false,
               primary:  true,
               on_press: Arc::new(done),
            },
         ]),
      ],
   }
}

/// The text box, or the CSS as text where this build can't draw one.
fn field(css: &str) -> PageNode {
   if modal::has_entities() {
      node(KEY_FIELD, PageKind::Input {
         text:        css.to_owned(),
         placeholder: ":root { --background-base-low: #111; }".to_owned(),
         search:      false,
         multiline:   true,
      })
   } else {
      let mut column = node(KEY_FIELD, PageKind::Column {
         gap:   Space::Xs,
         align: Align::Stretch,
      });
      column.children = vec![
         text(
            20,
            if css.trim().is_empty() { "No Quick CSS yet." } else { css },
            TextStyle::Code { highlight: true },
            None,
         ),
         text(21, "This Discord build can't edit it here.", TextStyle::Muted, None),
      ];
      column
   }
}

fn text(key: u32, words: &str, style: TextStyle, color: Option<u32>) -> PageNode {
   node(key, PageKind::Text {
      text: words.to_owned(),
      style,
      color,
   })
}

const fn node(key: u32, kind: PageKind) -> PageNode {
   PageNode {
      key,
      kind,
      children: Vec::new(),
   }
}

#[cfg(test)]
mod tests {
   use phoenix_themes::ThemeSpec;

   use super::problems;

   #[test]
   fn problems_name_the_line() {
      let found = problems(None, "#x { colour: red; }");
      assert_eq!(found.len(), 1, "{found:?}");
      assert!(found[0].starts_with("line 1: "), "{found:?}");
   }

   #[test]
   fn problems_cap_at_ten() {
      let css = "#x { colour: red; }\n".repeat(12);
      let found = problems(None, &css);
      assert_eq!(found.len(), 11, "{found:?}");
      assert_eq!(found[10], "+2 more");
   }

   #[test]
   fn empty_css_has_no_problems() {
      assert_eq!(problems(None, "  \n"), Vec::<String>::new());
   }

   #[test]
   fn only_quick_css_problems_show_over_a_theme() {
      let theme = ThemeSpec::parse_css(":root { --panel: #111; }\n#a { colour: red; }");
      let found = problems(Some(&theme), "#b { background: var(--panel); }\n#c { colour: red; }");
      assert_eq!(found, ["line 2: unknown property \"colour\""]);
   }
}
