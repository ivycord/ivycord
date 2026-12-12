use std::cell::RefCell;

use exports::sunbird::plugin::messages_handler::Verdict;
use sunbird::plugin::{
   messages::{
      SendHook,
      hook_send,
   },
   types::Place,
};

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "fixApostrophes",
      title = "Fix apostrophes",
      description = "Puts the apostrophe back in contractions, like dont to don't",
      default = true
   )]
   fix_apostrophes:     bool,
   #[setting(
      key = "expandContractions",
      title = "Expand contractions",
      description = "Writes contractions out in full, like don't to do not",
      default = false
   )]
   expand_contractions: bool,
   #[setting(
      key = "fixCapitalization",
      title = "Capitalize sentences",
      description = "Capitalizes each sentence and a lone i",
      default = false
   )]
   fix_capitalization:  bool,
   #[setting(
      key = "fixPunctuation",
      title = "End lines with a period",
      description = "Adds a period to lines that end in a letter or digit, links aside",
      default = false
   )]
   fix_punctuation:     bool,
   #[setting(
      key = "blockedWords",
      title = "Words to leave lowercase",
      description = "Sentences starting with one of these keep their case, separated by commas",
      default = ""
   )]
   blocked_words:       String,
}

thread_local! {
   static SEND: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

/// Contractions and what they expand to. Ones whose apostrophe-less spelling
/// is a word of its own (ill, shed, wed, were, its) are left out, so fixing
/// apostrophes never changes a word that was meant.
const CONTRACTIONS: &[(&str, &str)] = &[
   ("wasn't", "was not"),
   ("can't", "cannot"),
   ("don't", "do not"),
   ("won't", "will not"),
   ("isn't", "is not"),
   ("aren't", "are not"),
   ("haven't", "have not"),
   ("hasn't", "has not"),
   ("hadn't", "had not"),
   ("doesn't", "does not"),
   ("didn't", "did not"),
   ("shouldn't", "should not"),
   ("wouldn't", "would not"),
   ("couldn't", "could not"),
   ("that's", "that is"),
   ("what's", "what is"),
   ("there's", "there is"),
   ("how's", "how is"),
   ("where's", "where is"),
   ("when's", "when is"),
   ("who's", "who is"),
   ("why's", "why is"),
   ("you'll", "you will"),
   ("they'll", "they will"),
   ("it'll", "it will"),
   ("i'm", "I am"),
   ("you're", "you are"),
   ("they're", "they are"),
   ("i've", "I have"),
   ("you've", "you have"),
   ("we've", "we have"),
   ("they've", "they have"),
   ("you'd", "you would"),
   ("it'd", "it would"),
   ("they'd", "they would"),
   ("y'all", "you all"),
   ("here's", "here is"),
];

/// `to` cased like `from`: all caps stays all caps, a capital first letter
/// stays capital, and lowercase keeps `to` as written (so I stays I).
fn cased(from: &str, to: &str) -> String {
   let letters = from.chars().filter(char::is_ascii_alphabetic).collect::<Vec<_>>();
   if letters.len() > 1 && letters.iter().all(char::is_ascii_uppercase) {
      return to.to_ascii_uppercase();
   }
   if letters.first().is_some_and(char::is_ascii_uppercase) {
      let mut chars = to.chars();
      return chars
         .next()
         .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
         .unwrap_or_default();
   }
   to.to_owned()
}

/// `word` with its apostrophe restored or its contraction expanded.
fn reword(word: &str, options: &Options) -> Option<String> {
   let lower = word.to_ascii_lowercase();
   let (contraction, expanded) = CONTRACTIONS.iter().find(|(contraction, _)| {
      *contraction == lower || (options.fix_apostrophes && contraction.replace('\'', "") == lower)
   })?;
   if options.expand_contractions {
      return Some(cased(word, expanded));
   }
   let fixed = cased(word, contraction);
   // `i'm` keeps a lowercase i unless capitalizing is on.
   (fixed != word).then_some(fixed)
}

/// `text` (with no code in it) run through the word fixes.
fn polish_words(text: &str, options: &Options) -> String {
   let mut out = String::with_capacity(text.len());
   let mut word = String::new();
   let flush = |word: &mut String, out: &mut String| {
      if word.is_empty() {
         return;
      }
      let mut fixed = reword(word, options).unwrap_or_else(|| word.clone());
      if options.fix_capitalization && fixed == "i" {
         fixed = "I".to_owned();
      } else if options.fix_capitalization && fixed.starts_with("i'") {
         fixed.replace_range(..1, "I");
      }
      out.push_str(&fixed);
      word.clear();
   };
   for c in text.chars() {
      if c.is_ascii_alphabetic() || (c == '\'' && !word.is_empty()) {
         word.push(c);
      } else {
         flush(&mut word, &mut out);
         out.push(c);
      }
   }
   flush(&mut word, &mut out);
   out
}

/// The first letter of each sentence capitalized, leaving links, mentions and
/// blocked words.
fn capitalize(text: &str, blocked: &[String]) -> String {
   let mut out = String::with_capacity(text.len());
   let (mut start, mut ended) = (true, false);
   for (at, c) in text.char_indices() {
      if c == '\n' {
         start = true;
      }
      if c.is_whitespace() {
         start |= ended;
         ended = false;
         out.push(c);
         continue;
      }
      if start {
         start = false;
         let rest = text[at..].to_ascii_lowercase();
         let first = rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '\'').next().unwrap_or("");
         let skip = rest.starts_with("http")
            || matches!(c, '<' | ':' | '/' | '@' | '#')
            || blocked.iter().any(|word| word == first);
         if c.is_lowercase() && !skip {
            out.extend(c.to_uppercase());
            continue;
         }
      }
      ended = matches!(c, '.' | '!' | '?') && !text[..at].ends_with('.');
      out.push(c);
   }
   out
}

/// Each line ending in a letter or digit, and not in a link, given a period.
fn add_periods(text: &str) -> String {
   text
      .split('\n')
      .map(|line| {
         let trimmed = line.trim_end();
         let last_word = trimmed.rsplit(char::is_whitespace).next().unwrap_or("");
         let link = last_word.starts_with("http://")
            || last_word.starts_with("https://")
            || last_word.starts_with("www.");
         if trimmed.ends_with(|c: char| c.is_ascii_alphanumeric()) && !link {
            format!("{trimmed}.")
         } else {
            line.to_owned()
         }
      })
      .collect::<Vec<_>>()
      .join("\n")
}

/// `text` split into prose and code spans, prose first; code is `true`.
fn spans(text: &str) -> Vec<(&str, bool)> {
   let mut spans = Vec::new();
   let mut rest = text;
   while let Some(open) = rest.find('`') {
      let fence = if rest[open..].starts_with("```") { "```" } else { "`" };
      let after = &rest[open + fence.len()..];
      let Some(close) = after.find(fence) else {
         break;
      };
      spans.push((&rest[..open], false));
      let end = open + fence.len() + close + fence.len();
      spans.push((&rest[open..end], true));
      rest = &rest[end..];
   }
   spans.push((rest, false));
   spans
}

fn polish(text: &str, options: &Options) -> Option<String> {
   // Code is replaced by placeholders so sentences read across it.
   let mut placeholders = Vec::new();
   let mut prose = String::with_capacity(text.len());
   for (span, code) in spans(text) {
      if code {
         prose.push_str(&format!("\u{E000}{}\u{E001}", placeholders.len()));
         placeholders.push(span);
      } else {
         prose.push_str(&polish_words(span, options));
      }
   }
   if options.fix_capitalization {
      let blocked = options
         .blocked_words
         .split(',')
         .map(|word| word.trim().to_ascii_lowercase())
         .filter(|word| !word.is_empty())
         .collect::<Vec<_>>();
      prose = capitalize(&prose, &blocked);
   }
   if options.fix_punctuation {
      prose = add_periods(&prose);
   }
   for (index, code) in placeholders.iter().enumerate() {
      prose = prose.replace(&format!("\u{E000}{index}\u{E001}"), code);
   }
   (prose != text).then_some(prose)
}

struct PolishWording;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [messages],
   description: "Tidies the grammar of what you send: apostrophes, capitals and periods, each in settings (from Nightcord)",
   version: "1.0.0",
   author: "Samwich and WKoA, ported by ivycord",
)]
impl Plugin for PolishWording {
   async fn init() -> Result<(), String> {
      SEND.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> Verdict {
      polish(&text, &Options::load()).map_or(Verdict::Keep, Verdict::Replace)
   }
}
