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

/// Hosts whose links open the same place as `discord.com`'s.
const HOSTS: [&str; 4] = [
   "https://canary.discord.com/",
   "https://ptb.discord.com/",
   "https://discordapp.com/",
   "https://www.discord.com/",
];

/// `text` with Canary, PTB and old `discordapp.com` links pointed at
/// `discord.com`, or `None` when it has none.
fn normalize(text: &str) -> Option<String> {
   let mut out = text.to_owned();
   for host in HOSTS {
      out = out.replace(host, "https://discord.com/");
   }
   (out != text).then_some(out)
}

struct NormalizeMessageLinks;

#[ivycord_sdk::plugin(
   grants: [messages],
   description: "Strips canary and ptb from the Discord links you send (from Nightcord)",
   version: "1.0.0",
   author: "bb010g, ported by ivycord",
)]
impl Plugin for NormalizeMessageLinks {
   async fn init() -> Result<(), String> {
      SEND.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> Verdict {
      normalize(&text).map_or(Verdict::Keep, Verdict::Replace)
   }
}

