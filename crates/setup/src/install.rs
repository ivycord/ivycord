//! What the loader does to a machine: finds Discord Phoenix installs, lays
//! down the launcher, `phoenix.dll` and the plugins, and hands off to the
//! launcher (`crates/inject`), which saves the chosen Discord, makes the
//! shortcuts and starts Discord with Ivycord injected.

use std::{
   env,
   fs,
   io,
   path::{
      Path,
      PathBuf,
   },
   process::Command,
};

mod embedded {
   include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

#[path = "../../inject/src/channel.rs"]
mod channel;

/// A Discord Phoenix found on this machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
   /// What the picker shows, like `Discord (Stable) 2.0.101321`.
   pub label: String,
   pub exe:   PathBuf,
}

/// Whether this loader carries files to install.
pub fn has_files() -> bool {
   !embedded::FILES.is_empty()
}

pub const fn loader_version() -> &'static str {
   embedded::LOADER_VERSION
}

pub fn plugin_count() -> usize {
   embedded::FILES
      .iter()
      .filter(|(name, _)| name.starts_with("plugins/"))
      .count()
}

fn local() -> io::Result<PathBuf> {
   env::var_os("LOCALAPPDATA")
      .filter(|dir| !dir.is_empty())
      .map(PathBuf::from)
      .ok_or_else(|| io::Error::other("Windows didn't say where your AppData folder is"))
}

/// Where the launcher and `phoenix.dll` live.
pub fn home() -> io::Result<PathBuf> {
   local().map(|local| local.join("Ivycord"))
}

/// The installed launcher, when there is one.
pub fn launcher() -> Option<PathBuf> {
   home()
      .ok()
      .map(|home| home.join("ivycord.exe"))
      .filter(|path| path.is_file())
}

/// Whether `dir` holds Discord Phoenix rather than Electron Discord: the
/// launcher counts a folder with `discord_media.exe` or
/// `discord-packaging.json` beside the exe and no `Update.exe`.
fn is_phoenix(dir: &Path) -> bool {
   (dir.join("discord_media.exe").is_file() || dir.join("discord-packaging.json").is_file())
      && !dir.join("Update.exe").is_file()
}

/// The Discord executable in a Phoenix folder.
fn exe_in(dir: &Path) -> Option<PathBuf> {
   ["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe", "DiscordDevelopment.exe"]
      .into_iter()
      .map(|name| dir.join(name))
      .find(|path| path.is_file())
}

/// The Discord Phoenix installs under `%LOCALAPPDATA%`: each channel
/// install's newest `phoenix-<version>` build and the standalone installer's.
pub fn discover() -> Vec<Found> {
   let Ok(local) = local() else {
      return Vec::new();
   };
   let mut found = Vec::new();
   for (folder, label) in [
      ("Discord", "Discord (Stable)"),
      ("DiscordPTB", "Discord PTB"),
      ("DiscordCanary", "Discord Canary"),
      ("DiscordDevelopment", "Discord Development"),
   ] {
      let root = local.join(folder);
      let newest = fs::read_dir(&root)
         .into_iter()
         .flatten()
         .filter_map(Result::ok)
         .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let version = channel::build_version(&name)?;
            let dir = entry.path();
            (is_phoenix(&dir)).then_some((version, name, dir))
         })
         .max_by(|a, b| a.0.cmp(&b.0));
      if let Some((_, name, dir)) = newest
         && let Some(exe) = exe_in(&dir)
      {
         let version = name.trim_start_matches("phoenix-");
         found.push(Found { label: format!("{label} {version}"), exe });
      }
   }
   let standalone = local.join(r"DiscordPhoenix\app");
   if is_phoenix(&standalone)
      && let Some(exe) = exe_in(&standalone)
   {
      found.push(Found { label: "Discord Phoenix".to_owned(), exe });
   }
   found
}

/// Why `exe` can't be installed to, or `None` when it can.
pub fn check(exe: &Path) -> Option<String> {
   let Some(dir) = exe.parent() else {
      return Some("Pick Discord's .exe file.".to_owned());
   };
   if !exe.is_file() {
      return Some(format!("{} doesn't exist.", exe.display()));
   }
   if dir.join("Update.exe").is_file() || dir.join("resources").join("app.asar").is_file() {
      return Some("That's the old Electron Discord. Ivycord runs on Discord Phoenix only.".to_owned());
   }
   (!is_phoenix(dir)).then(|| "That folder doesn't look like Discord Phoenix.".to_owned())
}

/// Ivycord's data folder for the Discord in `app`: the channel install's
/// `phoenix\ivycord`, else the standalone installer's.
fn data_home(app: &Path) -> io::Result<PathBuf> {
   channel::data_dir(app).map_or_else(
      || local().map(|local| local.join(r"DiscordPhoenix\ivycord")),
      |dir| Ok(dir.join("ivycord")),
   )
}

/// Writes `bytes` to `path`, moving a file Windows holds open (a running
/// Discord maps `phoenix.dll`) aside first, as the launcher does.
fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
   if let Some(parent) = path.parent() {
      fs::create_dir_all(parent)?;
   }
   match fs::write(path, bytes) {
      Ok(()) => Ok(()),
      Err(_) if path.is_file() => {
         let aside = path.with_extension(format!(
            "{}.old",
            path.extension().map_or_else(Default::default, |ext| ext.to_string_lossy())
         ));
         let _ = fs::remove_file(&aside);
         fs::rename(path, &aside)?;
         fs::write(path, bytes)
      },
      Err(err) => Err(err),
   }
}

/// Installs Ivycord for the Discord at `exe` and starts it, reporting each
/// step through `progress`.
pub fn install(exe: &Path, progress: &dyn Fn(&str)) -> io::Result<()> {
   if let Some(why) = check(exe) {
      return Err(io::Error::other(why));
   }
   let app = exe.parent().ok_or_else(|| io::Error::other("no folder"))?;
   let home = home()?;
   let mut launcher = None;
   progress("Copying Ivycord's loader");
   for (name, bytes) in embedded::FILES {
      match *name {
         "ivycord.exe" => launcher = Some(*bytes),
         "phoenix.dll" => put(&home.join("phoenix.dll"), bytes)?,
         _ => {},
      }
   }
   // The launcher fetches a loader only when the site's version differs.
   if !loader_version().is_empty() {
      fs::write(home.join("version.txt"), loader_version())?;
   }
   let plugins = data_home(app)?.join("plugins");
   progress(&format!("Installing {} plugins", plugin_count()));
   for (name, bytes) in embedded::FILES {
      if let Some(file) = name.strip_prefix("plugins/") {
         put(&plugins.join(file), bytes)?;
      }
   }
   let launcher = launcher.ok_or_else(|| io::Error::other("this loader carries no launcher"))?;
   // Run from outside its home, the launcher installs itself there, saves this
   // Discord, makes the shortcuts and starts Discord with Ivycord.
   progress("Starting Discord with Ivycord");
   let staged = env::temp_dir().join("ivycord-loader").join("ivycord.exe");
   put(&staged, launcher)?;
   Command::new(&staged).arg("--discord").arg(app).spawn()?;
   Ok(())
}

/// Starts the installed launcher, which starts the saved Discord.
pub fn launch() -> io::Result<()> {
   let launcher = launcher().ok_or_else(|| io::Error::other("Ivycord isn't installed yet"))?;
   Command::new(launcher).spawn().map(drop)
}

/// Has the installed launcher remove its shortcuts and its folder. Discord
/// and its data are left alone.
pub fn uninstall() -> io::Result<()> {
   let launcher = launcher().ok_or_else(|| io::Error::other("Ivycord isn't installed"))?;
   let status = Command::new(launcher).arg("--uninstall").status()?;
   if status.success() { Ok(()) } else { Err(io::Error::other(format!("uninstall exited with {status}"))) }
}
