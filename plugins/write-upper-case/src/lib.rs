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
      key = "blockedWords",
      title = "Words to leave alone",
      description = "Sentences starting with one of these stay as typed, separated by commas",
      default = "http, https, ok"
   )]
   blocked_words: String,
}

thread_local! {
   static SEND: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

/// `text` with the first letter of each sentence capitalized, or `None` when
/// nothing changed. A sentence starts the message or follows `.`, `!` or `?`
/// (and any closing quotes or brackets) and whitespace. Code spans, mentions,
/// emojis and links are left as they are.
fn capitalize(text: &str, blocked: &[String]) -> Option<String> {
   let mut out = String::with_capacity(text.len());
   let mut start = true;
   let mut ended = false;
   let mut in_code = false;
   for (at, c) in text.char_indices() {
      if c == '`' {
         in_code = !in_code;
      }
      if in_code {
         out.push(c);
         continue;
      }
      if c.is_whitespace() {
         start |= ended;
         ended = false;
         out.push(c);
         continue;
      }
      if start {
         start = false;
         let rest = &text[at..];
         let lower = rest.to_lowercase();
         let skip = matches!(c, '<' | ':' | '/' | '@' | '#')
            || blocked.iter().any(|word| !word.is_empty() && lower.starts_with(word.as_str()));
         if c.is_lowercase() && !skip {
            out.extend(c.to_uppercase());
            ended = false;
            continue;
         }
      }
      ended = matches!(c, '.' | '!' | '?')
         || (ended && matches!(c, '"' | '\'' | ')' | ']'));
      out.push(c);
   }
   (out != text).then_some(out)
}

struct WriteUpperCase;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [messages],
   description: "Capitalizes the first letter of each sentence you send (from Nightcord)",
   version: "1.0.0",
   author: "Samwich and KrystalSkull, ported by ivycord",
)]
impl Plugin for WriteUpperCase {
   async fn init() -> Result<(), String> {
      SEND.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> Verdict {
      let blocked = Options::load()
         .blocked_words
         .split(',')
         .map(|word| word.trim().to_lowercase())
         .collect::<Vec<_>>();
      capitalize(&text, &blocked).map_or(Verdict::Keep, Verdict::Replace)
   }
}

