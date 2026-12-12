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
      key = "name",
      title = "Signature",
      description = "Added on its own line at the end of every message you send",
      default = "a chronic discord user"
   )]
   name:   String,
   #[setting(
      key = "textHeader",
      title = "Prefix",
      description = "Markdown put before the signature, like > for a quote or -# for small text",
      default = ">"
   )]
   header: String,
}

thread_local! {
   static SEND: RefCell<Option<SendHook>> = const { RefCell::new(None) };
}

fn sign(text: &str, name: &str, header: &str) -> Option<String> {
   let name = name.trim();
   if name.is_empty() || text.trim().is_empty() {
      return None;
   }
   let header = header.trim();
   Some(if header.is_empty() {
      format!("{text}\n{name}")
   } else {
      format!("{text}\n{header} {name}")
   })
}

struct Signature;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [messages],
   description: "Adds a signature line to the end of your messages (from Nightcord)",
   version: "1.0.0",
   author: "Vendicated, Rini, ImBanana and KrystalSkull, ported by ivycord",
)]
impl Plugin for Signature {
   async fn init() -> Result<(), String> {
      SEND.set(Some(hook_send(0)));
      Ok(())
   }

   fn send(_tag: u32, text: String, _place: Place) -> Verdict {
      let options = Options::load();
      sign(&text, &options.name, &options.header).map_or(Verdict::Keep, Verdict::Replace)
   }
}

