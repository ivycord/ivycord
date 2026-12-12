use std::{
   cell::RefCell,
   collections::HashMap,
};

use ivycord_sdk::Decoration;
use sunbird::plugin::{
   host::defer,
   ui::{
      Decorator,
      Piece,
      Rendered,
      decorate,
   },
};

#[path = "../../role-color-everywhere/src/lookup.rs"]
mod lookup;
#[allow(dead_code, reason = "shared with plugins that read other fields")]
#[path = "../../role-color-everywhere/src/server.rs"]
mod server;

/// Messages kept before all are looked up again.
const MAX_MESSAGES: usize = 4096;

const KICK_MEMBERS: u64 = 1 << 1;
const BAN_MEMBERS: u64 = 1 << 2;
const ADMINISTRATOR: u64 = 1 << 3;
const MANAGE_CHANNELS: u64 = 1 << 4;
const MANAGE_GUILD: u64 = 1 << 5;
const MANAGE_MESSAGES: u64 = 1 << 13;
const MUTE_MEMBERS: u64 = 1 << 22;
const DEAFEN_MEMBERS: u64 = 1 << 23;
const MOVE_MEMBERS: u64 = 1 << 24;
const MANAGE_ROLES: u64 = 1 << 28;
const MODERATE_MEMBERS: u64 = 1 << 40;

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "dontShowForBots",
      title = "Skip bots",
      description = "Leaves bots without a staff tag",
      default = true
   )]
   skip_bots:  bool,
   #[setting(
      key = "showWebhooks",
      title = "Webhooks",
      description = "Tags messages a webhook sent",
      default = true
   )]
   webhooks:   bool,
   #[setting(
      key = "showModerators",
      title = "Moderators",
      description = "Tags mods, voice mods and chat mods, not just the owner, admins and staff",
      default = true
   )]
   moderators: bool,
}

#[derive(Clone, Copy, ivycord_sdk::Tag)]
enum Hook {
   Header,
}

#[derive(Clone, Copy)]
enum Standing {
   Webhook,
   Owner,
   Admin,
   Staff,
   Mod,
   VoiceMod,
   ChatMod,
}

impl Standing {
   const fn label(self) -> &'static str {
      match self {
         Self::Webhook => "Webhook",
         Self::Owner => "Owner",
         Self::Admin => "Admin",
         Self::Staff => "Staff",
         Self::Mod => "Mod",
         Self::VoiceMod => "VC Mod",
         Self::ChatMod => "Chat Mod",
      }
   }

   const fn color(self) -> u32 {
      match self {
         Self::Webhook => 0xFF94_9BA4,
         Self::Owner => 0xFFF0_B232,
         Self::Admin => 0xFFF2_3F43,
         Self::Staff => 0xFFEB_6FBC,
         Self::Mod => 0xFF3B_A55D,
         Self::VoiceMod => 0xFF4F_B8FF,
         Self::ChatMod => 0xFF1A_BC9C,
      }
   }

   /// What server `permissions` make someone, the strongest first.
   fn earned(permissions: u64) -> Option<Self> {
      [
         (ADMINISTRATOR, Self::Admin),
         (MANAGE_GUILD | MANAGE_CHANNELS | MANAGE_ROLES, Self::Staff),
         (MANAGE_MESSAGES | KICK_MEMBERS | BAN_MEMBERS, Self::Mod),
         (
            MOVE_MEMBERS | MUTE_MEMBERS | DEAFEN_MEMBERS,
            Self::VoiceMod,
         ),
         (MODERATE_MEMBERS, Self::ChatMod),
      ]
      .into_iter()
      .find_map(|(any, standing)| (permissions & any != 0).then_some(standing))
   }
}

#[derive(Clone, Copy)]
struct Author {
   standing: Standing,
   bot:      bool,
}

impl Author {
   const fn shown(self, options: &Options) -> bool {
      match self.standing {
         Standing::Webhook => options.webhooks,
         Standing::Mod | Standing::VoiceMod | Standing::ChatMod if !options.moderators => false,
         _ => !(self.bot && options.skip_bots),
      }
   }
}

thread_local! {
   static HEADER: RefCell<Option<Decorator>> = const { RefCell::new(None) };
   static OPTIONS: RefCell<Option<Options>> = const { RefCell::new(None) };
   /// Who wrote each message, `None` for someone without a tag or while that
   /// is being read.
   static AUTHORS: RefCell<HashMap<u64, Option<Author>>> = RefCell::new(HashMap::new());
}

fn redraw(id: Option<u64>) {
   HEADER.with_borrow(|header| {
      if let Some(header) = header {
         header.invalidate(id);
      }
   });
}

async fn author(id: u64) -> Option<Author> {
   let message = lookup::message(id).await?;
   let author = message.author()?;
   let (user, bot) = (author.id()?, author.bot());
   let webhook = message
      .json()
      .get("webhook_id")
      .and_then(|webhook| webhook.unsigned());
   // A bot's replies name a webhook too, with the bot as their author.
   let standing = if webhook == Some(user) {
      Standing::Webhook
   } else {
      let guild = server::server_of(&message).await?;
      let server = server::server(guild).await?;
      if server.owner == user {
         Standing::Owner
      } else {
         let held = server::roles_of(&message, guild, user).await?;
         // What everyone may do says nothing about this person.
         Standing::earned(server.permissions(&held) & !server.permissions(&[]))?
      }
   };
   Some(Author { standing, bot })
}

struct MoreUserTags;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [gateway],
   description: "Tags owners, admins, mods and webhooks after their name (from Nightcord)",
   version: "0.1.0",
   author: "Cyn, TheSun, RyanCaoDev, LordElias, AutumnVN, Hen and meowabyte, ported by ivycord",
   tags: Hook,
)]
impl Plugin for MoreUserTags {
   async fn init() -> Result<(), String> {
      OPTIONS.set(Some(Options::load()));
      let header = decorate(Hook::Header.into(), Decoration::MessageHeader.name(), -10)
         .map_err(|err| format!("no tags after names: {}", err.name()))?;
      HEADER.set(Some(header));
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
      let shown = |options: &Option<Options>| options.as_ref().is_some_and(|all| author.shown(all));
      if !OPTIONS.with_borrow(shown) {
         return None;
      }
      Some(Rendered {
         pieces: vec![Piece {
            text:  author.standing.label().to_owned(),
            color: Some(author.standing.color()),
            icons: Vec::new(),
         }],
         tint:   None,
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
