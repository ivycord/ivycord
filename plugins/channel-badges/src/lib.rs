use std::{
   cell::RefCell,
   collections::HashMap,
};

use ivycord_sdk::Decoration;
use sunbird::plugin::{
   host::defer,
   json::Value,
   stores::{
      Cell,
      sql,
   },
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};

/// Channels kept before all are read again.
const MAX_CHANNELS: usize = 4096;

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "showSpecial",
      title = "Special channels",
      description = "Badges news, stage, forum and media channels",
      default = true
   )]
   special: bool,
   #[setting(
      key = "showNsfw",
      title = "NSFW",
      description = "Badges age-restricted channels",
      default = true
   )]
   nsfw:    bool,
   #[setting(
      key = "showPlain",
      title = "Text and voice",
      description = "Badges text and voice channels too",
      default = false
   )]
   plain:   bool,
}

#[derive(Clone, Copy, ivycord_sdk::Tag)]
enum Hook {
   Row,
}

#[derive(Clone, Copy)]
struct Channel {
   kind: u64,
   nsfw: bool,
}

impl Channel {
   /// The one badge that says the most about the channel, with its color.
   const fn badge(self, options: &Options) -> Option<(&'static str, u32)> {
      if self.nsfw && options.nsfw {
         return Some(("NSFW", 0xFFF2_3F43));
      }
      match self.kind {
         0 if options.plain => Some(("Text", 0xFF94_9BA4)),
         2 if options.plain => Some(("Voice", 0xFF3B_A55D)),
         5 if options.special => Some(("News", 0xFFF0_B232)),
         13 if options.special => Some(("Stage", 0xFFEB_6FBC)),
         15 if options.special => Some(("Forum", 0xFF4F_B8FF)),
         16 if options.special => Some(("Media", 0xFFA8_6BFF)),
         _ => None,
      }
   }
}

thread_local! {
   static ROW: RefCell<Option<Decorator>> = const { RefCell::new(None) };
   static OPTIONS: RefCell<Option<Options>> = const { RefCell::new(None) };
   /// Each channel drawn, `None` while it is being read.
   static CHANNELS: RefCell<HashMap<u64, Option<Channel>>> = RefCell::new(HashMap::new());
}

fn redraw(id: Option<u64>) {
   ROW.with_borrow(|row| {
      if let Some(row) = row {
         row.invalidate(id);
      }
   });
}

async fn channel(id: u64) -> Option<Channel> {
   let rows = sql(
      "SELECT CAST(v AS TEXT) FROM channels WHERE k LIKE ? LIMIT 1".to_owned(),
      vec![format!("%:{id:020}")],
   )
   .await
   .ok()?;
   let text = match rows.rows.into_iter().next()?.into_iter().next()? {
      Cell::Text(text) => text,
      Cell::Blob(bytes) => String::from_utf8(bytes).ok()?,
      _ => return None,
   };
   let channel = Value::parse(&text)?;
   Some(Channel {
      kind: channel.get("type")?.unsigned()?,
      nsfw: channel
         .get("nsfw")
         .and_then(|nsfw| nsfw.boolean())
         .unwrap_or(false),
   })
}

struct ChannelBadges;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [gateway],
   description: "Labels news, stage, forum, media and NSFW channels (from Nightcord)",
   version: "0.1.0",
   author: "creations and thororen, ported by ivycord",
   platform: "desktop",
   tags: Hook,
)]
impl Plugin for ChannelBadges {
   async fn init() -> Result<(), String> {
      OPTIONS.set(Some(Options::load()));
      let row = decorate(Hook::Row.into(), Decoration::ChannelEnd.name(), 0)
         .map_err(|err| format!("no badges in channel rows: {}", err.name()))?;
      ROW.set(Some(row));
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, options: Options) {
      OPTIONS.set(Some(options));
      redraw(None);
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let channel = CHANNELS.with_borrow_mut(|channels| {
         if let Some(channel) = channels.get(&id) {
            return *channel;
         }
         if channels.len() >= MAX_CHANNELS {
            channels.clear();
         }
         channels.insert(id, None);
         defer(tag.into(), id);
         None
      })?;
      let (text, color) = OPTIONS.with_borrow(|options| channel.badge(options.as_ref()?))?;
      Some(Rendered {
         pieces: vec![Piece {
            text:  text.to_owned(),
            color: Some(color),
            icons: Vec::new(),
         }],
         tint:   None,
      })
   }

   async fn deferred(_tag: Hook, id: u64) {
      let Some(channel) = channel(id).await else {
         return;
      };
      CHANNELS.with_borrow_mut(|channels| channels.insert(id, Some(channel)));
      redraw(Some(id));
   }
}
