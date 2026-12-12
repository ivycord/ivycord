//! Servers, their roles and who holds them, read from the client's cache.
//! `irc-colors` and `more-user-tags` include this file too.

use std::{
   cell::RefCell,
   collections::HashMap,
   rc::Rc,
};

use crate::sunbird::plugin::{
   entities::Message,
   host::now,
   json::{
      Kind,
      Value,
   },
   stores::{
      Cell,
      sql,
   },
};

/// How long a row read stays good, so role changes show without a restart.
const FRESH_MS: u64 = 5 * 60_000;
/// Rows kept before all are read again, so the maps stay bounded.
const MAX_ROWS: usize = 4096;

#[derive(Clone, Copy)]
pub struct Role {
   pub id:          u64,
   pub position:    u64,
   /// `0xRRGGBB`, 0 for a role without a color.
   pub color:       u32,
   pub permissions: u64,
}

pub struct Server {
   pub id:    u64,
   pub owner: u64,
   pub roles: Vec<Role>,
}

impl Server {
   /// The roles among `held`, the highest first.
   pub fn held(&self, held: &[u64]) -> Vec<Role> {
      let mut roles = self
         .roles
         .iter()
         .filter(|role| held.contains(&role.id))
         .copied()
         .collect::<Vec<_>>();
      roles.sort_by_key(|role| std::cmp::Reverse((role.position, std::cmp::Reverse(role.id))));
      roles
   }

   /// The color Discord gives the name of someone holding `held`.
   pub fn color(&self, held: &[u64]) -> Option<u32> {
      self
         .held(held)
         .iter()
         .map(|role| role.color)
         .find(|color| *color != 0)
   }

   /// The server-wide permissions of someone holding `held`, with `@everyone`.
   pub fn permissions(&self, held: &[u64]) -> u64 {
      self
         .roles
         .iter()
         .filter(|role| role.id == self.id || held.contains(&role.id))
         .fold(0, |all, role| all | role.permissions)
   }
}

/// A row by key with when it was read.
type Cache<K, V> = RefCell<HashMap<K, (u64, V)>>;

thread_local! {
   static SERVERS: Cache<u64, Rc<Server>> = RefCell::new(HashMap::new());
   static MEMBERS: Cache<(u64, u64), Rc<[u64]>> = RefCell::new(HashMap::new());
   static CHANNELS: Cache<u64, Option<u64>> = RefCell::new(HashMap::new());
}

fn kept<K: std::hash::Hash + Eq, V: Clone>(cache: &Cache<K, V>, key: &K) -> Option<V> {
   let cache = cache.borrow();
   let (read, value) = cache.get(key)?;
   (now().saturating_sub(*read) < FRESH_MS).then(|| value.clone())
}

fn keep<K: std::hash::Hash + Eq, V>(cache: &Cache<K, V>, key: K, value: V) {
   let mut cache = cache.borrow_mut();
   if cache.len() >= MAX_ROWS {
      cache.clear();
   }
   cache.insert(key, (now(), value));
}

async fn first_text(query: &str, key: String) -> Option<String> {
   let rows = sql(query.to_owned(), vec![key]).await.ok()?;
   match rows.rows.into_iter().next()?.into_iter().next()? {
      Cell::Text(text) => Some(text),
      Cell::Blob(bytes) => String::from_utf8(bytes).ok(),
      _ => None,
   }
}

fn number(value: &Value, key: &str) -> Option<u64> {
   value.get(key)?.unsigned()
}

/// The ids in the array at `key` of `value`.
fn ids(value: &Value, key: &str) -> Option<Vec<u64>> {
   let list = value.get(key)?;
   (list.kind() == Kind::Array).then(|| list.items().iter().filter_map(Value::unsigned).collect())
}

/// Server `id` from the client's cache.
pub async fn server(id: u64) -> Option<Rc<Server>> {
   if let Some(server) = SERVERS.with(|cache| kept(cache, &id)) {
      return Some(server);
   }
   let text = first_text(
      "SELECT CAST(v AS TEXT) FROM guilds WHERE k = ? LIMIT 1",
      format!("{id:020}"),
   )
   .await?;
   let guild = Value::parse(&text)?;
   let roles = guild.get("roles").map_or_else(Vec::new, |roles| {
      if roles.kind() == Kind::Object {
         roles.entries().into_iter().map(|(_, role)| role).collect()
      } else {
         roles.items()
      }
   });
   let server = Rc::new(Server {
      id,
      owner: number(&guild, "owner_id")
         .or_else(|| number(&guild.get("properties")?, "owner_id"))
         .unwrap_or(0),
      roles: roles
         .iter()
         .filter_map(|role| {
            Some(Role {
               id:          number(role, "id")?,
               position:    number(role, "position").unwrap_or(0),
               color:       number(role, "color")
                  .and_then(|color| u32::try_from(color).ok())
                  .unwrap_or(0),
               permissions: number(role, "permissions").unwrap_or(0),
            })
         })
         .collect(),
   });
   SERVERS.with(|cache| keep(cache, id, Rc::clone(&server)));
   Some(server)
}

/// The server `message` was sent in, `None` in DMs.
pub async fn server_of(message: &Message) -> Option<u64> {
   if let Some(guild) = message.guild() {
      return Some(guild);
   }
   let channel = message.channel()?;
   if let Some(guild) = CHANNELS.with(|cache| kept(cache, &channel)) {
      return guild;
   }
   // Channel keys are `guild:channel`, with a guild of 0 for DMs.
   let key = first_text(
      "SELECT k FROM channels WHERE k LIKE ? LIMIT 1",
      format!("%:{channel:020}"),
   )
   .await?;
   let guild = key
      .split(':')
      .next()
      .and_then(|guild| guild.parse().ok())
      .filter(|guild| *guild != 0);
   CHANNELS.with(|cache| keep(cache, channel, guild));
   guild
}

/// The roles `user` holds in `guild`: those on the message itself when Discord
/// sent them along, else the cached member's. `None` when neither is known.
pub async fn roles_of(message: &Message, guild: u64, user: u64) -> Option<Rc<[u64]>> {
   if let Some(roles) = message
      .json()
      .get("member")
      .and_then(|member| ids(&member, "roles"))
   {
      let roles: Rc<[u64]> = roles.into();
      MEMBERS.with(|cache| keep(cache, (guild, user), Rc::clone(&roles)));
      return Some(roles);
   }
   if let Some(roles) = MEMBERS.with(|cache| kept(cache, &(guild, user))) {
      return Some(roles);
   }
   let text = first_text(
      "SELECT CAST(v AS TEXT) FROM members WHERE k = ? LIMIT 1",
      format!("{guild:020}:{user:020}"),
   )
   .await?;
   let roles: Rc<[u64]> = ids(&Value::parse(&text)?, "roles")?.into();
   MEMBERS.with(|cache| keep(cache, (guild, user), Rc::clone(&roles)));
   Some(roles)
}
