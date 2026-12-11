use std::cell::RefCell;

use sunbird::plugin::{
   types::Icon,
   ui::{
      Action,
      Choice,
      MenuAction,
      MenuTarget,
      add_menu_action,
      copy,
      toast,
   },
};

#[derive(Clone, Copy, PartialEq, Eq, ivycord_sdk::Tag)]
enum Hook {
   Copy,
}

/// The submenu's rows, by index.
const ROWS: [&str; 3] = ["User URL", "Mention", "User ID"];

thread_local! {
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

fn row(label: &str, icon: Option<&str>) -> Choice {
   Choice {
      label:  label.to_owned(),
      icon:   icon.map(|name| Icon::Mana(name.to_owned())),
      danger: false,
   }
}

fn text(row: u32, user: u64) -> Option<String> {
   Some(match row {
      0 => format!("https://discord.com/users/{user}"),
      1 => format!("<@{user}>"),
      2 => user.to_string(),
      _ => return None,
   })
}

struct CopyUserUrls;

#[ivycord_sdk::plugin(
   description: "Adds Copy User URL, Mention and ID to the menu on people (from Nightcord)",
   version: "1.0.0",
   author: "castdrian and Nightcord contributors, ported by ivycord",
   tags: Hook,
)]
impl Plugin for CopyUserUrls {
   async fn init() -> Result<(), String> {
      let menu = MenuAction {
         row:         row("Copy", Some("Id")),
         priority:    0,
         conditional: false,
         children:    ROWS.iter().map(|label| row(label, None)).collect(),
      };
      let action = add_menu_action(Hook::Copy.into(), MenuTarget::User, &menu)
         .map_err(|err| format!("no menu row on people: {}", err.name()))?;
      ACTION.set(Some(action));
      Ok(())
   }

   async fn menu_action(_tag: Hook, child: Option<u32>, _target: MenuTarget, id: u64) {
      let Some(text) = text(child.unwrap_or(0), id) else {
         return;
      };
      copy(&text);
      toast("Copied to clipboard");
   }
}
