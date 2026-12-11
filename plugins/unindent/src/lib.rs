use std::cell::RefCell;

use exports::sunbird::plugin::messages_handler::Verdict;
use sunbird::plugin::{
   messages::{
      SendHook,
      hook_send,
   },
   types::Place,
};

thread_local! {
   static SEND: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

/// `code` with the indentation every non-blank line shares taken off. Tabs
/// count as four spaces, as Discord's composer turns them into spaces anyway.
fn unindent(code: &str) -> String {
   let code = code.replace('\t', "    ");
   let shared = code
      .lines()
      .filter(|line| !line.trim().is_empty())
      .map(|line| line.len() - line.trim_start_matches(' ').len())
      .min()
      .unwrap_or(0);
   if shared == 0 {
      return code;
   }
   code
      .split('\n')
      // Blank lines may hold fewer spaces than the rest share.
      .map(|line| match line.get(..shared) {
         Some(lead) if lead.bytes().all(|byte| byte == b' ') => &line[shared..],
         _ => line.trim_start_matches(' '),
      })
      .collect::<Vec<_>>()
      .join("\n")
}

/// `text` with every fenced code block's body unindented, or `None` when
/// nothing changed. A fence on one line is inline code and stays.
fn unindent_blocks(text: &str) -> Option<String> {
   let mut out = String::with_capacity(text.len());
   let mut rest = text;
   while let Some(open) = rest.find("```") {
      let after = &rest[open + 3..];
      let Some(close) = after.find("```") else {
         break;
      };
      out.push_str(&rest[..open + 3]);
      let block = &after[..close];
      match block.split_once('\n') {
         Some((language, body)) => {
            let (body, tail) = body.strip_suffix('\n').map_or((body, ""), |body| (body, "\n"));
            out.push_str(language);
            out.push('\n');
            out.push_str(&unindent(body));
            out.push_str(tail);
         },
         None => out.push_str(block),
      }
      out.push_str("```");
      rest = &after[close + 3..];
   }
   out.push_str(rest);
   (out != text).then_some(out)
}

struct Unindent;

#[ivycord_sdk::plugin(
   grants: [messages],
   description: "Trims the indentation code blocks share when you send them (from Nightcord)",
   version: "1.0.0",
   author: "Vendicated, ported by ivycord",
)]
impl Plugin for Unindent {
   async fn init() -> Result<(), String> {
      SEND.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> Verdict {
      unindent_blocks(&text).map_or(Verdict::Keep, Verdict::Replace)
   }
}

