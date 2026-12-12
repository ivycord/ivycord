use std::{
   cell::RefCell,
   collections::HashMap,
   rc::Rc,
};

use ivycord_sdk::{
   Decoration,
   Event,
};
use sunbird::plugin::{
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   host::defer,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};

mod codes;
#[path = "../../role-color-everywhere/src/lookup.rs"]
mod lookup;

use codes::Code;

/// Messages kept before all are looked up again.
const MAX_MESSAGES: usize = 4096;

/// Each swatch is a decoration of its own, since one draws in a single color.
#[derive(Clone, Copy, ivycord_sdk::Tag)]
enum Hook {
   First,
   Second,
   Third,
   Fourth,
   Fifth,
   Sixth,
   Edited,
}

const SWATCHES: [Hook; 6] =
   [Hook::First, Hook::Second, Hook::Third, Hook::Fourth, Hook::Fifth, Hook::Sixth];

#[derive(Default)]
struct State {
   /// The codes in each message, `None` while they are being read.
   codes:    HashMap<u64, Option<Rc<[Code]>>>,
   swatches: Vec<Decorator>,
   edited:   Option<Subscription>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn remember(id: u64, content: &str) {
   let codes: Rc<[Code]> = codes::find(content, SWATCHES.len()).into();
   STATE.with_borrow_mut(|state| {
      let old = state.codes.insert(id, Some(Rc::clone(&codes))).flatten();
      if old.as_deref().unwrap_or_default() != &*codes {
         for swatch in &state.swatches {
            swatch.invalidate(Some(id));
         }
      }
   });
}

struct MessageColors;

#[ivycord_sdk::plugin(
   grants: [gateway],
   description: "Shows a swatch beside color codes in messages, like #ff8800 (from Nightcord)",
   version: "0.1.0",
   author: "Hen, ported by ivycord",
   tags: Hook,
)]
impl Plugin for MessageColors {
   async fn init() -> Result<(), String> {
      let edited = subscribe(Hook::Edited.into(), Event::MessageUpdate.name(), Filter {
         channel: None,
         guild:   None,
         author:  None,
      })?;
      let swatches = SWATCHES
         .into_iter()
         .zip(0..)
         .map(|(hook, priority)| {
            decorate(hook.into(), Decoration::MessageTrailing.name(), priority)
         })
         .collect::<Result<Vec<_>, _>>()
         .map_err(|err| format!("no swatches: {}", err.name()))?;
      STATE.with_borrow_mut(|state| {
         state.edited = Some(edited);
         state.swatches = swatches;
      });
      Ok(())
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      let Some(message) = payload.message() else {
         return;
      };
      // An update that only adds embeds has no content.
      if let (Some(id), Some(content)) = (message.id(), message.content())
         && STATE.with_borrow(|state| state.codes.contains_key(&id))
      {
         remember(id, &content);
      }
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let at = u32::from(tag) as usize;
      let code = STATE.with_borrow_mut(|state| {
         if let Some(codes) = state.codes.get(&id) {
            return codes.as_ref()?.get(at).cloned();
         }
         if state.codes.len() >= MAX_MESSAGES {
            state.codes.clear();
         }
         state.codes.insert(id, None);
         defer(tag.into(), id);
         None
      })?;
      Some(Rendered {
         pieces: vec![Piece {
            text:  format!("\u{25A0} {}", code.text),
            color: Some(code.color),
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }

   async fn deferred(_tag: Hook, id: u64) {
      if let Some(content) = lookup::message(id)
         .await
         .and_then(|message| message.content())
      {
         remember(id, &content);
      }
   }
}
