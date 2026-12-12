//! Reads the message a decoration is for. The other plugins that decorate
//! messages by their content or author include this file too.

use crate::sunbird::plugin::{
   entities::Message,
   host::sleep,
   stores::find_message,
};

/// Waits between looks, in milliseconds. A message can draw before the cache
/// holds it, and builds that don't share drawn messages only have the cache.
const RETRIES_MS: [u32; 5] = [250, 750, 2_000, 6_000, 20_000];

/// Message `id`, once the client knows it.
pub async fn message(id: u64) -> Option<Message> {
   for wait in RETRIES_MS {
      if let Some(message) = find_message(id).await {
         return Some(message);
      }
      sleep(wait).await;
   }
   find_message(id).await
}
