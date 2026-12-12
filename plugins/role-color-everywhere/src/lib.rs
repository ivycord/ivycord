use std::{
   cell::RefCell,
   collections::HashMap,
};

use ivycord_sdk::Decoration;
use sunbird::plugin::{
   host::defer,
   ui::{
      Decorator,
      Rendered,
      decorate,
   },
};

mod lookup;
#[allow(dead_code, reason = "shared with plugins that read other fields")]
mod server;

/// Messages kept before all are looked up again.
const MAX_MESSAGES: usize = 4096;

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "strength",
      title = "Strength",
      description = "How much of the role color goes into the text, from 0 to 100 percent",
      default = 40.0
   )]
   strength: f64,
}

#[derive(Clone, Copy, ivycord_sdk::Tag)]
enum Hook {
   Text,
}

thread_local! {
   static TEXT: RefCell<Option<Decorator>> = const { RefCell::new(None) };
   /// The author's role color by message, `None` for one without or being read.
   static COLORS: RefCell<HashMap<u64, Option<u32>>> = RefCell::new(HashMap::new());
   static SHARE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[expect(
   clippy::cast_possible_truncation,
   clippy::cast_sign_loss,
   reason = "a share clamped to a byte"
)]
fn load() {
   let strength = Options::load().strength.clamp(0.0, 100.0);
   SHARE.set((strength * 2.55).round() as u32);
}

async fn role_color(id: u64) -> Option<u32> {
   let message = lookup::message(id).await?;
   let user = message.author()?.id()?;
   let guild = server::server_of(&message).await?;
   let held = server::roles_of(&message, guild, user).await?;
   server::server(guild).await?.color(&held)
}

struct RoleColorEverywhere;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [gateway],
   description: "Tints messages with the color of their author's top role (from Nightcord)",
   version: "0.1.0",
   author: "KingFish, lewisakura, AutumnVN, Kyuuhachi and jamesbt365, ported by ivycord",
   platform: "desktop",
   tags: Hook,
   enabled: false,
)]
impl Plugin for RoleColorEverywhere {
   async fn init() -> Result<(), String> {
      load();
      let text = decorate(Hook::Text.into(), Decoration::MessageText.name(), 0)
         .map_err(|err| format!("no message colors: {}", err.name()))?;
      TEXT.set(Some(text));
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, _options: Options) {
      load();
      TEXT.with_borrow(|text| {
         if let Some(text) = text {
            text.invalidate(None);
         }
      });
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let color = COLORS.with_borrow_mut(|colors| {
         if let Some(color) = colors.get(&id) {
            return *color;
         }
         if colors.len() >= MAX_MESSAGES {
            colors.clear();
         }
         colors.insert(id, None);
         defer(tag.into(), id);
         None
      })?;
      Some(Rendered {
         pieces: Vec::new(),
         tint:   Some((SHARE.get() << 24) | color),
      })
   }

   async fn deferred(_tag: Hook, id: u64) {
      let Some(color) = role_color(id).await else {
         return;
      };
      COLORS.with_borrow_mut(|colors| colors.insert(id, Some(color)));
      TEXT.with_borrow(|text| {
         if let Some(text) = text {
            text.invalidate(Some(id));
         }
      });
   }
}
