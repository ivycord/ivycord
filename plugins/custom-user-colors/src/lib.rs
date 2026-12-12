use std::{
   cell::RefCell,
   collections::HashMap,
};

use ivycord_sdk::Decoration;
use sunbird::plugin::{
   host::defer,
   json::Value,
   log::{
      Level,
      write,
   },
   storage,
   types::Icon,
   ui::{
      Action,
      Choice,
      Decorator,
      MenuAction,
      MenuTarget,
      Rendered,
      add_menu_action,
      decorate,
      toast,
   },
};

#[path = "../../role-color-everywhere/src/lookup.rs"]
mod lookup;

const STORED: &str = "colors";
/// Messages kept before all are looked up again.
const MAX_MESSAGES: usize = 4096;
/// Over irc-colors, so a color picked by hand wins over a generated one.
const PRIORITY: i32 = 100;

/// The submenu's colors, by index. The row after them is the color from the
/// settings, and the one after that takes the color off.
const PALETTE: [(&str, u32); 10] = [
   ("Red", 0xF2_3F43),
   ("Orange", 0xFF_8C42),
   ("Yellow", 0xF0_C232),
   ("Green", 0x3B_A55D),
   ("Teal", 0x1A_BC9C),
   ("Sky", 0x4F_B8FF),
   ("Blue", 0x58_65F2),
   ("Purple", 0xA8_6BFF),
   ("Pink", 0xEB_6FBC),
   ("White", 0xFF_FFFF),
];

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "custom",
      title = "Your color",
      description = "A hex color like #ff8800, used by Your Color in the Name Color menu",
      default = "#ff8800"
   )]
   custom: String,
}

#[derive(Clone, Copy, PartialEq, Eq, ivycord_sdk::Tag)]
enum Hook {
   Name,
   Menu,
}

#[derive(Default)]
struct State {
   /// `0xRRGGBB` by user.
   colors:  HashMap<u64, u32>,
   /// Who wrote each message, `None` while that is being read.
   authors: HashMap<u64, Option<u64>>,
   name:    Option<Decorator>,
   menu:    Option<Action>,
}

thread_local! {
   static STATE: RefCell<State> = RefCell::new(State::default());
}

fn hex(text: &str) -> Option<u32> {
   let digits = text.trim().trim_start_matches('#');
   (digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit()))
      .then(|| u32::from_str_radix(digits, 16).ok())?
}

fn restore() -> HashMap<u64, u32> {
   storage::get(STORED)
      .and_then(|json| Value::parse(&json))
      .map(|saved| {
         saved
            .entries()
            .into_iter()
            .filter_map(|(user, color)| Some((user.parse().ok()?, hex(&color.text()?)?)))
            .collect()
      })
      .unwrap_or_default()
}

fn save(colors: &HashMap<u64, u32>) {
   let rows = colors
      .iter()
      .map(|(user, color)| format!(r##""{user}":"#{color:06x}""##))
      .collect::<Vec<_>>();
   if let Err(err) = storage::set(STORED, &format!("{{{}}}", rows.join(","))) {
      write(Level::Warn, &format!("saving name colors: {}", err.name()));
   }
}

fn row(label: &str, icon: Option<&str>, danger: bool) -> Choice {
   Choice {
      label: label.to_owned(),
      icon: icon.map(|name| Icon::Mana(name.to_owned())),
      danger,
   }
}

struct CustomUserColors;

#[ivycord_sdk::plugin(
   settings: Options,
   grants: [gateway],
   description: "Lets you pick the color of anyone's name in chat from their menu (from Nightcord)",
   version: "0.1.0",
   author: "mochienya, ported by ivycord",
   platform: "desktop",
   tags: Hook,
)]
impl Plugin for CustomUserColors {
   async fn init() -> Result<(), String> {
      let colors = restore();
      let name = decorate(Hook::Name.into(), Decoration::AuthorColor.name(), PRIORITY)
         .map_err(|err| format!("no name colors: {}", err.name()))?;
      let action = add_menu_action(Hook::Menu.into(), MenuTarget::User, &MenuAction {
         row:         row("Name Color", Some("PaintPalette"), false),
         priority:    0,
         conditional: false,
         children:    PALETTE
            .iter()
            .map(|(label, _)| row(label, None, false))
            .chain([row("Your Color", None, false), row("Reset", None, true)])
            .collect(),
      })
      .map_err(|err| format!("no menu row on people: {}", err.name()))?;
      STATE.with_borrow_mut(|state| {
         state.colors = colors;
         state.name = Some(name);
         state.menu = Some(action);
      });
      Ok(())
   }

   fn render(tag: Hook, id: u64) -> Option<Rendered> {
      let color = STATE.with_borrow_mut(|state| {
         if state.colors.is_empty() {
            return None;
         }
         if let Some(author) = state.authors.get(&id) {
            return state.colors.get(&(*author)?).copied();
         }
         if state.authors.len() >= MAX_MESSAGES {
            state.authors.clear();
         }
         state.authors.insert(id, None);
         defer(tag.into(), id);
         None
      })?;
      Some(Rendered {
         pieces: Vec::new(),
         tint:   Some(0xFF00_0000 | color),
      })
   }

   async fn deferred(_tag: Hook, id: u64) {
      let Some(user) = lookup::message(id)
         .await
         .and_then(|message| message.author()?.id())
      else {
         return;
      };
      STATE.with_borrow_mut(|state| {
         state.authors.insert(id, Some(user));
         if state.colors.contains_key(&user)
            && let Some(name) = &state.name
         {
            name.invalidate(Some(id));
         }
      });
   }

   async fn menu_action(_tag: Hook, child: Option<u32>, _target: MenuTarget, id: u64) {
      let Some(child) = child.and_then(|child| usize::try_from(child).ok()) else {
         return;
      };
      let color = match PALETTE.get(child) {
         Some((_, color)) => Some(*color),
         None if child == PALETTE.len() => {
            let Some(color) = hex(&Options::load().custom) else {
               toast("Your Color in the plugin's settings is not a hex color like #ff8800");
               return;
            };
            Some(color)
         },
         None => None,
      };
      STATE.with_borrow_mut(|state| {
         match color {
            Some(color) => state.colors.insert(id, color),
            None => state.colors.remove(&id),
         };
         save(&state.colors);
         if let Some(name) = &state.name {
            name.invalidate(None);
         }
      });
   }
}
