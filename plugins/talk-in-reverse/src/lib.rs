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

struct TalkInReverse;

#[ivycord_sdk::plugin(
   grants: [messages],
   description: "Sends your messages backwards while it is on (from Nightcord)",
   version: "1.0.0",
   author: "Tolgchu, ported by ivycord",
   enabled: false,
)]
impl Plugin for TalkInReverse {
   async fn init() -> Result<(), String> {
      SEND.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> Verdict {
      if text.trim().is_empty() {
         return Verdict::Keep;
      }
      Verdict::Replace(text.chars().rev().collect())
   }
}
