use std::cell::RefCell;

use sunbird::plugin::{
   commands::{
      Argument,
      Command,
      Outcome,
      Parameter,
      ParameterKind,
      Value,
      declare,
   },
   types::Place,
};

#[derive(Clone, Copy, ivycord_sdk::Choice)]
enum Engine {
   #[choice(value = "google", label = "Google")]
   Google,
   #[choice(value = "bing", label = "Bing")]
   Bing,
   #[choice(value = "duckduckgo", label = "DuckDuckGo")]
   DuckDuckGo,
   #[choice(value = "ecosia", label = "Ecosia")]
   Ecosia,
   #[choice(value = "yandex", label = "Yandex")]
   Yandex,
   #[choice(value = "lmgtfy", label = "Let Me Google That For You")]
   Lmgtfy,
}

impl Engine {
   const fn base(self) -> &'static str {
      match self {
         Self::Google => "https://www.google.com/search?q=",
         Self::Bing => "https://www.bing.com/search?q=",
         Self::DuckDuckGo => "https://duckduckgo.com/?q=",
         Self::Ecosia => "https://www.ecosia.org/search?q=",
         Self::Yandex => "https://yandex.com/search/?text=",
         Self::Lmgtfy => "https://letmegooglethat.com/?q=",
      }
   }
}

#[derive(ivycord_sdk::Settings)]
struct Options {
   #[setting(key = "defaultEngine", title = "Search engine", description = "Where the link searches", default = Engine::Google)]
   engine:    Engine,
   #[setting(
      key = "customEngineURL",
      title = "Custom search URL",
      description = "Used in place of the engine when set, with the query added to its end",
      default = ""
   )]
   custom:    String,
   #[setting(
      key = "hyperlink",
      title = "Link the query",
      description = "Sends the query as the link's text instead of the bare link",
      default = false
   )]
   hyperlink: bool,
   #[setting(key = "embed", title = "Show an embed", description = "Lets Discord show the page's preview", default = true)]
   embed:     bool,
}

thread_local! {
   static COMMAND: RefCell<Option<Command>> = const { RefCell::new(None) };
}

/// `query` percent-encoded for a URL's query string.
fn encode(query: &str) -> String {
   let mut out = String::with_capacity(query.len() * 3);
   for byte in query.bytes() {
      match byte {
         b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
         b' ' => out.push('+'),
         _ => out.push_str(&format!("%{byte:02X}")),
      }
   }
   out
}

fn message(query: &str, options: &Options) -> String {
   let base = if options.custom.trim().is_empty() { options.engine.base() } else { options.custom.trim() };
   let url = format!("{base}{}", encode(query));
   let link = if options.embed { url } else { format!("<{url}>") };
   if options.hyperlink {
      // Brackets in the label would end the link early.
      let label = query.replace(['[', ']'], "");
      format!("[{label}]({link})")
   } else {
      link
   }
}

struct GoogleThat;

#[ivycord_sdk::plugin(
   settings: Options,
   description: "Adds /google, which sends a search link for what you type (from Nightcord)",
   version: "1.0.0",
   author: "Nightcord contributors, ported by ivycord",
)]
impl Plugin for GoogleThat {
   async fn init() -> Result<(), String> {
      let command = declare(0, "google", "Sends a search link for your query", None, &[Parameter {
         name:        "input".to_owned(),
         description: "What to search for".to_owned(),
         kind:        ParameterKind::Text,
         required:    true,
      }])
      .map_err(|err| format!("no /google command: {err:?}"))?;
      COMMAND.set(Some(command));
      Ok(())
   }

   async fn command_with(_tag: u32, arguments: Vec<Argument>, _place: Place) -> Outcome {
      let query = arguments.into_iter().find_map(|argument| match argument.value {
         Value::Text(text) => Some(text),
         _ => None,
      });
      match query.filter(|query| !query.trim().is_empty()) {
         Some(query) => Outcome::Send(message(query.trim(), &Options::load())),
         None => Outcome::Reply("Type something to search for".to_owned()),
      }
   }
}
