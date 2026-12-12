use std::cell::RefCell;

use sunbird::plugin::{
   appearance::{
      Look,
      LookError,
      theme_css,
   },
   log::{
      Level,
      write,
   },
};

mod palette;

#[derive(Clone, Copy, ivycord_sdk::Choice)]
enum Preset {
   #[choice(value = "custom", label = "Your own")]
   Custom,
   #[choice(value = "charcoal", label = "Charcoal")]
   Charcoal,
   #[choice(value = "midnight", label = "Midnight blue")]
   Midnight,
   #[choice(value = "ocean", label = "Deep ocean")]
   Ocean,
   #[choice(value = "forest", label = "Forest")]
   Forest,
   #[choice(value = "ivy", label = "Ivy")]
   Ivy,
   #[choice(value = "wine", label = "Wine")]
   Wine,
   #[choice(value = "plum", label = "Plum")]
   Plum,
   #[choice(value = "coffee", label = "Coffee")]
   Coffee,
   #[choice(value = "black", label = "Pure black")]
   Black,
   #[choice(value = "lavender", label = "Lavender (light)")]
   Lavender,
   #[choice(value = "mint", label = "Mint (light)")]
   Mint,
   #[choice(value = "peach", label = "Peach (light)")]
   Peach,
}

impl Preset {
   const fn color(self) -> Option<&'static str> {
      Some(match self {
         Self::Custom => return None,
         Self::Charcoal => "#26282c",
         Self::Midnight => "#141a33",
         Self::Ocean => "#0f2a3a",
         Self::Forest => "#17291d",
         Self::Ivy => "#12302a",
         Self::Wine => "#33141d",
         Self::Plum => "#2a1838",
         Self::Coffee => "#2e231c",
         Self::Black => "#000000",
         Self::Lavender => "#e9e1fb",
         Self::Mint => "#dcf3e6",
         Self::Peach => "#fde6d8",
      })
   }
}

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(
      key = "preset",
      title = "Color",
      description = "The color every part of Discord takes a shade of",
      default = Preset::Midnight
   )]
   preset: Preset,
   #[setting(
      key = "color",
      title = "Your own color",
      description = "A hex color like #313338, used while Color is Your own",
      default = "#313338"
   )]
   color:  String,
   #[setting(
      key = "accent",
      title = "Accent",
      description = "A hex color for buttons and links. Empty keeps Discord's",
      default = ""
   )]
   accent: String,
}

thread_local! {
   static SHOWN: RefCell<Option<Look>> = const { RefCell::new(None) };
}

fn apply(options: &Options) {
   // A color is half typed on every key before its last, so the old look stays
   // until it is whole.
   let Some(base) = palette::hex(options.preset.color().unwrap_or(&options.color)) else {
      return;
   };
   // The old look goes first, so dropping it cannot take back the new one.
   SHOWN.set(None);
   match theme_css(&palette::css(base, palette::hex(&options.accent))) {
      Ok(look) => SHOWN.set(Some(look)),
      Err(LookError::Failed(why)) => write(Level::Warn, &why),
      Err(LookError::NotOnThisPlatform) => {},
   }
}

struct ClientTheme;

#[ivycord_sdk::plugin(
   settings: Options,
   description: "Recolors all of Discord from one color you pick (from Nightcord)",
   version: "0.1.0",
   author: "Nuckyz, ported by ivycord",
   platform: "desktop",
   enabled: false,
)]
impl Plugin for ClientTheme {
   async fn init() -> Result<(), String> {
      apply(&Options::load());
      Ok(())
   }

   async fn setting_changed(_key: OptionsKey, options: Options) {
      apply(&options);
   }
}
