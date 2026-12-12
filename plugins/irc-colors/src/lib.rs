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

mod color;
#[path = "../../role-color-everywhere/src/lookup.rs"]
mod lookup;
#[allow(dead_code, reason = "shared with plugins that read other fields")]
#[path = "../../role-color-everywhere/src/server.rs"]
mod server;

/// Messages kept before all are looked up again.
const MAX_MESSAGES: usize = 4096;

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "lightness",
      title = "Lightness",
      description = "In percent. Change it if the colors are too light or too dark",
      default = 70.0
   )]
   lightness:     f64,
   #[setting(
      key = "saturation",
      title = "Saturation",
      description = "In percent. Change it if the colors are too vivid or too dull",
      default = 100.0
   )]
   saturation:    f64,
   #[setting(
      key = "seed",
      title = "Seed",
      description = "Any text. Changing it gives everyone another color",
      default = ""
   )]
   seed:          String,
   #[setting(
      key = "applyColorOnlyToUsersWithoutColor",
      title = "Keep role colors",
      description = "Only colors people who have no role color",
      default = false
   )]
   without_color: bool,
   #[setting(
      key = "applyColorOnlyInDms",
      title = "Only in DMs",
      description = "Leaves names in servers as they are",
      default = false
   )]
   only_dms:      bool,
}

#[derive(Clone, Copy, ivycord_sdk::Tag)]
enum Hook {
   Name,
}

#[derive(Clone, Copy)]
struct Author {
   user:      u64,
   in_server: bool,
   colored:   bool,
}

thread_local! {
   static NAME: RefCell<Option<Decorator>> = const { RefCell::new(None) };
   static OPTIONS: RefCell<Option<Options>> = const { RefCell::new(None) };
   /// Who wrote each message, `None` while that is being read.
   static AUTHORS: RefCell<HashMap<u64, Option<Author>>> = RefCell::new(HashMap::new());
}

fn redraw(id: Option<u64>) {
   NAME.with_borrow(|name| {
      if let Some(name) = name {
         name.invalidate(id);
      }
   });
}

async fn author(id: u64) -> Option<Author> {
   let message = lookup::message(id).await?;
   let user = message.author()?.id()?;
   let guild = server::server_of(&message).await;
   let mut colored = false;
   if let Some(guild) = guild
      && let Some(held) = server::roles_of(&message, guild, user).await
      && let Some(server) = server::server(guild).await
   {
      colored = server.color(&held).is_some();
   }
   Some(Author {
      user,
      in_server: guild.is_some(),
      colored,
   })
}

struct IrcColors;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [gateway],
   description: "Gives everyone's name in chat its own color, like IRC clients (from Nightcord)",
   version: "0.1.0",
   author: "Grzesiek11 and jamesbt365, ported by ivycord",
   platform: "desktop",
   tags: Hook,
   enabled: false,
)]
impl Plugin for IrcColors {
   async fn init() -> Result<(), String> {
      OPTIONS.set(Some(Options::load()));
      let name = decorate(Hook::Name.into(), Decoration::AuthorColor.name(), 0)
         .map_err(|err| format!("no name colors: {}", err.name()))?;
      NAME.set(Some(name));
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, options: Options) {
      OPTIONS.set(Some(options));
      redraw(None);
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let author = AUTHORS.with_borrow_mut(|authors| {
         if let Some(author) = authors.get(&id) {
            return *author;
         }
         if authors.len() >= MAX_MESSAGES {
            authors.clear();
         }
         authors.insert(id, None);
         defer(tag.into(), id);
         None
      })?;
      let tint = OPTIONS.with_borrow(|options| {
         let options = options.as_ref()?;
         let skipped =
            (options.only_dms && author.in_server) || (options.without_color && author.colored);
         (!skipped).then(|| {
            color::of(
               author.user,
               &options.seed,
               options.saturation,
               options.lightness,
            )
         })
      })?;
      Some(Rendered {
         pieces: Vec::new(),
         tint:   Some(tint),
      })
   }

   async fn deferred(_tag: Hook, id: u64) {
      let Some(author) = author(id).await else {
         return;
      };
      AUTHORS.with_borrow_mut(|authors| authors.insert(id, Some(author)));
      redraw(Some(id));
   }
}
