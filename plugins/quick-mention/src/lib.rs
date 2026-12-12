use std::cell::RefCell;

use sunbird::plugin::{
   entities::Message,
   types::Icon,
   ui::{
      Action,
      Choice,
      MessageAction,
      add_message_action,
      insert_composer,
      toast,
   },
};

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

struct QuickMention;

#[ivycord_sdk::plugin(
   description: "Adds Mention to the message menu, which puts a mention of the author in your message box (from Nightcord)",
   version: "1.0.0",
   author: "kemo, ported by ivycord",
)]
impl Plugin for QuickMention {
   async fn init() -> Result<(), String> {
      let action = add_message_action(0, &MessageAction {
         row:         Choice {
            label:  "Mention".to_owned(),
            icon:   Some(Icon::Mana("AngleBrackets".to_owned())),
            danger: false,
         },
         priority:    0,
         conditional: false,
         children:    Vec::new(),
      })
      .map_err(|err| format!("no message menu row: {}", err.name()))?;
      ACTION.set(Some(action));
      Ok(())
   }

   async fn message_action(_tag: u32, _child: Option<u32>, message: &Message) {
      let Some(author) = message.author().and_then(|author| author.id()) else {
         toast("This message has no author to mention");
         return;
      };
      if insert_composer(&format!("<@{author}> ")).is_err() {
         toast("Could not reach the message box");
      }
   }
}
