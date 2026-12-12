use std::{
   cell::RefCell,
   collections::HashMap,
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

mod tones;
#[path = "../../role-color-everywhere/src/lookup.rs"]
mod lookup;

/// Messages kept before all are looked up again.
const MAX_MESSAGES: usize = 4096;

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "prefix",
      title = "Prefix",
      description = "What an indicator starts with",
      default = "/"
   )]
   prefix: String,
   #[setting(
      key = "customIndicators",
      title = "Your indicators",
      description = "Your own, or other meanings for known ones, like jk=Joking; srs=Serious",
      default = ""
   )]
   custom: String,
}

#[derive(Clone, Copy, ivycord_sdk::Tag)]
enum Hook {
   Meaning,
   Edited,
}

#[derive(Default)]
struct State {
   prefix:   String,
   custom:   Vec<(String, String)>,
   /// What each message's indicators mean, `None` without any or while it is
   /// being read.
   meanings: HashMap<u64, Option<String>>,
   meaning:  Option<Decorator>,
   edited:   Option<Subscription>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn remember(id: u64, content: &str) {
   STATE.with_borrow_mut(|state| {
      let meanings = tones::meanings(content, &state.prefix, &state.custom);
      let text = (!meanings.is_empty()).then(|| meanings.join(", "));
      let old = state.meanings.insert(id, text.clone()).flatten();
      if old != text
         && let Some(meaning) = &state.meaning
      {
         meaning.invalidate(Some(id));
      }
   });
}

/// Takes the options, and reads every message again with them.
fn apply(options: &Options) {
   STATE.with_borrow_mut(|state| {
      options.prefix.trim().clone_into(&mut state.prefix);
      state.custom = tones::custom(&options.custom);
      state.meanings.clear();
      if let Some(meaning) = &state.meaning {
         meaning.invalidate(None);
      }
   });
}

struct ToneIndicators;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [gateway],
   description: "Spells out tone indicators like /srs and /j beside the message (from Nightcord)",
   version: "0.1.0",
   author: "justjxke, ported by ivycord",
   tags: Hook,
)]
impl Plugin for ToneIndicators {
   async fn init() -> Result<(), String> {
      apply(&Options::load());
      let edited = subscribe(Hook::Edited.into(), Event::MessageUpdate.name(), Filter {
         channel: None,
         guild:   None,
         author:  None,
      })?;
      let meaning = decorate(
         Hook::Meaning.into(),
         Decoration::MessageTrailing.name(),
         10,
      )
      .map_err(|err| format!("no text beside messages: {}", err.name()))?;
      STATE.with_borrow_mut(|state| {
         state.edited = Some(edited);
         state.meaning = Some(meaning);
      });
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, options: Options) {
      apply(&options);
   }

   async fn gateway_event(_tag: Hook, payload: &Payload) {
      let Some(message) = payload.message() else {
         return;
      };
      // An update that only adds embeds has no content.
      if let (Some(id), Some(content)) = (message.id(), message.content())
         && STATE.with_borrow(|state| state.meanings.contains_key(&id))
      {
         remember(id, &content);
      }
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let text = STATE.with_borrow_mut(|state| {
         if let Some(text) = state.meanings.get(&id) {
            return text.clone();
         }
         if state.meanings.len() >= MAX_MESSAGES {
            state.meanings.clear();
         }
         state.meanings.insert(id, None);
         defer(tag.into(), id);
         None
      })?;
      Some(Rendered {
         pieces: vec![Piece {
            text,
            color: None,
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
