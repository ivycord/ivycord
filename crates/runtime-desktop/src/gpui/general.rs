//! The General and Updater tabs: Ivycord's own switches and its update state.

use std::sync::{
   Arc,
   OnceLock,
   PoisonError,
};

use phoenix_runtime::update::{
   self,
   Channel,
};

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   ChannelStep,
   DevTeam,
   RELEASE,
   RawDiv,
   SVG,
   UI_STATE,
   chrome::Theme,
   fraction,
   gpui_px,
   image_any,
   svg_icon,
};
#[cfg(any(windows, target_os = "linux"))]
use super::{
   DiscordStep,
   SELECT_FN_VTBL,
   native_select,
   register_action,
};

const SOURCE: &str = "https://github.com/ivycord/ivycord";
const RELEASES: &str = "https://github.com/ivycord/ivycord/releases";
const ISSUES: &str = "https://github.com/ivycord/ivycord/issues";
/// The creator's picture on the DEV Team card, 160px so it stays sharp at
/// 48px on high-DPI screens.
const AVATAR: &[u8] = include_bytes!("../ivy-avatar.png");
const AVATAR_PX: f32 = 48.0;
/// Taffy's `JustifyContent::Center`.
const JUSTIFY_CENTER: u8 = 4;

const CODE_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                        fill=\"currentColor\" d=\"M8.7 16.3 4.4 12l4.3-4.3-1.4-1.4L1.6 12l5.7 \
                        5.7zm6.6 0 1.4 1.4 5.7-5.7-5.7-5.7-1.4 1.4 4.3 4.3z\"/></svg>";
const TAG_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                       fill=\"currentColor\" d=\"M21.4 11.6 12.4 2.6A2 2 0 0 0 11 2H4a2 2 0 0 0-2 \
                       2v7a2 2 0 0 0 .6 1.4l9 9a2 2 0 0 0 2.8 0l7-7a2 2 0 0 0 0-2.8zM6.5 \
                       8A1.5 1.5 0 1 1 6.5 5a1.5 1.5 0 0 1 0 3z\"/></svg>";
const RELOAD_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                          fill=\"currentColor\" d=\"M17.7 6.3A8 8 0 1 0 19.7 14h-2.1a6 6 0 1 \
                          1-1.4-6.2L13 11h7V4z\"/></svg>";
const HEART_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                         fill=\"currentColor\" d=\"M12 21.4 10.6 20C5.4 15.4 2 12.3 2 8.5A5.4 \
                         5.4 0 0 1 7.5 3 6 6 0 0 1 12 5.1 6 6 0 0 1 16.5 3 5.4 5.4 0 0 1 22 \
                         8.5c0 3.8-3.4 6.9-8.6 11.5z\"/></svg>";
const CROWN_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                         fill=\"currentColor\" d=\"M3 7l4.5 4L12 4l4.5 7L21 7l-2 11H5zm2 \
                         13h14v2H5z\"/></svg>";
const CHAT_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                        fill=\"currentColor\" d=\"M4 3h16a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H8l-4 \
                        4V5a2 2 0 0 1 2-2zm4 7a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zm8 0a1.5 \
                        1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z\"/></svg>";

/// Laid out like Nightcord's main tab: quick action tiles with the DEV Team
/// card under them, then the client settings.
pub(super) fn render_tab(b: &Builder, mut root: RawDiv) -> RawDiv {
   root = section(b, root, "Quick Actions", "Common actions, one click away.");
   root = b.push_div(root, quick_actions(b));
   let dev_team = UI_STATE
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .dev_team;
   if dev_team == DevTeam::Shown {
      root = b.push_div(root, dev_team_card(b));
   }
   root = b.push_div(root, b.divider());
   root = section(
      b,
      root,
      "Client Settings",
      "How Ivycord behaves and starts with Discord.",
   );
   root = b.push_div(root, developer_card(b));
   root = b.push_div(root, startup_card(b));
   root
}

/// A section's title and the line under it.
fn section(b: &Builder, mut root: RawDiv, title: &str, about: &str) -> RawDiv {
   if let Some(label) = b.text_line_weighted(title, b.theme.text, 16.0, Some(600.0)) {
      root = b.push_div(root, label);
   }
   if let Some(line) = b.text_line(about, b.theme.muted, 13.0) {
      root = b.push_div(root, line);
   }
   root
}

/// Six tiles in two rows of three, like Nightcord's quick actions. Discord
/// Server waits greyed out until Ivycord has one.
fn quick_actions(b: &Builder) -> RawDiv {
   let tiles = [
      (CODE_SVG, "Source Code", Some(Action::OpenLink(SOURCE))),
      (TAG_SVG, "Releases", Some(Action::OpenLink(RELEASES))),
      (RELOAD_SVG, "Quick Reload", Some(Action::ReloadAll)),
      (HEART_SVG, "Contribute", Some(Action::OpenLink(ISSUES))),
      (CROWN_SVG, "DEV Team", Some(Action::ToggleDevTeam)),
      (CHAT_SVG, "Discord Server", None),
   ];
   let mut card = b.card(8.0, 8.0, 8.0, 0.20);
   let mut row = b.h_row(8.0, false);
   for (index, (svg, label, action)) in tiles.into_iter().enumerate() {
      if let Some(tile) = tile(b, svg, label, action) {
         row = b.push_div(row, tile);
      }
      if index % 3 == 2 {
         card = b.push_div(card, row);
         row = b.h_row(8.0, false);
      }
   }
   card
}

/// One quick action: an icon and a label on a filled pill, pressable unless
/// `action` is none.
fn tile(b: &Builder, svg: &str, label: &str, action: Option<Action>) -> Option<RawDiv> {
   let color = if action.is_some() {
      b.theme.text
   } else {
      Theme::alpha(b.theme.muted, 0.55)
   };
   let fill = Theme::alpha(b.theme.muted, if action.is_some() { 0.16 } else { 0.08 });
   let mut pill = b.h_row(8.0, false);
   b.style_div(&mut pill, |s| {
      s.set(s.at.justify_content, JUSTIFY_CENTER);
      s.length(s.at.size[0], fraction(1.0 / 3.0));
      s.lengths(&s.at.corner_radii, gpui_px(8.0));
      s.pad_xy(12.0, 10.0);
      s.solid_background(fill);
   });
   if let (Some(svgs), Some(path)) = (SVG.get(), crate::icons::register(svg)) {
      let mut icon = svg_icon(b, svgs, path, gpui_px(22.0), color);
      b.push_any(&mut pill, &mut icon);
   }
   pill = b.push_div(pill, b.text_line_weighted(label, color, 14.0, Some(500.0))?);
   Some(match action {
      Some(action) => b.clickable(pill, action),
      None => pill,
   })
}

/// The creator's card: picture, name and username, and role, at half width
/// like Nightcord's two-column DEV Team grid.
fn dev_team_card(b: &Builder) -> RawDiv {
   let mut card = b.card(0.0, 12.0, 8.0, 0.20);
   b.style_div(&mut card, |s| s.length(s.at.size[0], fraction(0.5)));
   let mut row = b.h_row(12.0, false);
   if let Some(path) = crate::icons::register_asset("ivy-avatar.png", AVATAR)
      && let Some(mut picture) = image_any(path, AVATAR_PX, AVATAR_PX, AVATAR_PX / 2.0)
   {
      b.push_any(&mut row, &mut picture);
   }
   let mut names = b.v_stack(2.0);
   b.style_div(&mut names, |s| s.length(s.at.size[0], fraction(1.0)));
   let mut top = b.h_row(8.0, true);
   for (text, size) in [("ivy", 14.0), ("Creator", 12.0)] {
      if let Some(line) = b.text_line_weighted(text, b.theme.text, size, Some(700.0)) {
         top = b.push_div(top, line);
      }
   }
   names = b.push_div(names, top);
   if let Some(handle) = b.text_line("@claudeskids", b.theme.muted, 12.0) {
      names = b.push_div(names, handle);
   }
   row = b.push_div(row, names);
   b.push_div(card, row)
}

/// Discord's staff switches, Ivycord's developer mode, and the runtime
/// controls.
fn developer_card(b: &Builder) -> RawDiv {
   let mut dev_card = b.card(12.0, 16.0, 8.0, 0.20);
   dev_card = b.push_div(
      dev_card,
      b.switch_row(
         "ivycord-staff-unlock",
         "Staff Unlock",
         Some("Unlock Discord staff-only settings, experiments, and internal developer menus."),
         phoenix_runtime::staff_enabled(),
         Action::ToggleStaff,
      ),
   );
   dev_card = b.push_div(dev_card, b.divider());
   dev_card = b.push_div(
      dev_card,
      b.switch_row(
         "ivycord-developer-mode",
         "Developer Mode",
         Some(
            "Unlock unsupported options such as installing any Windows Discord build from \
             manifests. You will not receive support while this is enabled.",
         ),
         crate::config::load().developer_mode,
         Action::ToggleDeveloperMode,
      ),
   );
   dev_card = b.push_div(dev_card, b.divider());
   dev_card = b.push_div(
      dev_card,
      b.action_row(
         "ivycord-open-devtools",
         "Runtime Console & DevTools",
         &format!(
            "Evaluate JavaScript in QuickJS and view live runtime logs ({}).",
            phoenix_ui_desktop::DEVTOOLS_SHORTCUT
         ),
         "Open DevTools",
         BtnVariant::Secondary,
         BtnSize::Medium,
         Action::OpenDevTools,
      ),
   );
   dev_card = b.push_div(dev_card, b.divider());
   let (desc, button, action) = if crate::safe_mode::reason().is_some() {
      (
         "Plugins are off for this start. Restart to load them again.",
         "Restart Normally",
         Action::RestartIvycord,
      )
   } else {
      (
         "Restart Discord with every plugin off for one start, to find one that crashes or \
          freezes it. Your plugin choices are kept.",
         "Restart Without Plugins",
         Action::RestartWithoutPlugins,
      )
   };
   dev_card = b.push_div(
      dev_card,
      b.action_row(
         "ivycord-safe-mode",
         "Safe Mode",
         desc,
         button,
         BtnVariant::Secondary,
         BtnSize::Medium,
         action,
      ),
   );
   dev_card
}

/// How the launcher starts Ivycord (`launcher.conf`), and what failed to hook.
fn startup_card(b: &Builder) -> RawDiv {
   let config = crate::config::load();
   let mut start_card = b.card(12.0, 16.0, 8.0, 0.20);
   start_card = b.push_div(
      start_card,
      b.switch_row(
         "ivycord-auto-start",
         "Start Ivycord on login",
         Some("Open Discord with Ivycord when you sign in to your computer."),
         config.auto_start,
         Action::SetStartupSetting(|config, on| config.auto_start = on),
      ),
   );
   #[cfg(windows)]
   {
      start_card = b.push_div(start_card, b.divider());
      start_card = b.push_div(
         start_card,
         b.switch_row(
            "ivycord-start-minimized",
            "Start minimized on login",
            Some("Open Discord in the system tray when Ivycord starts at Windows sign-in."),
            config.start_minimized,
            Action::SetStartupSetting(|config, on| config.start_minimized = on),
         ),
      );
   }
   start_card = b.push_div(start_card, b.divider());
   start_card = b.push_div(
      start_card,
      b.switch_row(
         "ivycord-auto-update",
         "Auto-update Ivycord on launch",
         Some("Download the newest Ivycord loader each time the launcher starts Discord."),
         config.auto_update,
         Action::SetStartupSetting(|config, on| config.auto_update = on),
      ),
   );
   let failed = crate::health::snapshot().feature_failures();
   if !failed.is_empty() {
      let names = failed
         .iter()
         .map(|patch| patch.name)
         .collect::<Vec<_>>()
         .join(", ");
      start_card = b.push_div(start_card, b.divider());
      start_card = b.push_div(
         start_card,
         b.text_block(
            "Patch Health",
            &format!(
               "Some features did not hook on this Discord build and are off: {names}. The rest \
                of Ivycord works."
            ),
         ),
      );
   }
   start_card
}

/// Ivycord's own update check and release channel, and Discord's own update
/// on Windows and Linux.
pub(super) fn updater_card(b: &Builder) -> RawDiv {
   let (desc, button, variant, action) = update_state();
   let mut card = b.card(10.0, 16.0, 8.0, 0.20);
   card = b.push_div(
      card,
      b.action_row(
         "ivycord-updates",
         "Ivycord Updates",
         &desc,
         button,
         variant,
         BtnSize::Medium,
         action,
      ),
   );
   card = b.push_div(b.push_div(card, b.divider()), channel_row(b));
   #[cfg(any(windows, target_os = "linux"))]
   {
      // A switch to prerelease shows its download under the switch.
      if !matches!(crate::channel_gate::gate(), crate::channel_gate::Gate::Staging(_)) {
         card = b.push_div(b.push_div(card, b.divider()), discord_row(b));
      }
      if crate::config::load().developer_mode {
         card = b.push_div(b.push_div(card, b.divider()), discord_manifest_row(b));
      }
   }
   #[cfg(target_os = "macos")]
   if let Some(row) = discord_info_row(b) {
      card = b.push_div(b.push_div(card, b.divider()), row);
   }
   card
}

/// The Stable/Prerelease switch. The launcher fetches the chosen channel's
/// loader when it next starts Discord, and this run keeps the channel it
/// started with until then, so a switch shows a restart. A switch to
/// prerelease waits for the Discord build prerelease needs
/// (`channel_gate`), and the switch stays off meanwhile.
fn channel_row(b: &Builder) -> RawDiv {
   use crate::channel_gate::Gate;

   let chosen = crate::config::load().channel;
   let active = update::channel();
   let gate = crate::channel_gate::gate();
   let desc = match (&gate, chosen, active) {
      (Gate::Checking, ..) => "Checking which Discord build Prerelease needs...".to_owned(),
      (_, Channel::Stable, Channel::Stable) => {
         "Get Ivycord builds from the prerelease branch before they reach a release. They can \
          break: if one won't start, run Ivycord's installer or launcher with --channel stable."
            .to_owned()
      },
      (_, Channel::Prerelease, Channel::Prerelease) => {
         format!(
            "On the prerelease channel (build {}). Turn this off to go back to Stable.",
            update::VERSION
         )
      },
      _ => {
         format!(
            "On {} until Discord restarts, then {}.",
            active.label(),
            chosen.label()
         )
      },
   };
   let switch = b.switch_row(
      "ivycord-prerelease",
      "Prerelease Channel",
      Some(&desc),
      chosen == Channel::Prerelease,
      Action::SetPrerelease,
   );
   let mut stack = b.v_stack(8.0);
   stack = b.push_div(stack, switch);
   stack = channel_prompt(b, stack, &gate);
   if chosen == active {
      return stack;
   }
   // A Discord staged for the switch goes in through the launcher's own
   // restart, which a stale launcher wouldn't do.
   #[cfg(any(windows, target_os = "linux"))]
   let restart = if matches!(
      crate::discord_update::state(),
      crate::discord_update::State::Ready(_)
   ) {
      Action::DiscordUpdate(DiscordStep::Restart)
   } else {
      Action::RestartIvycord
   };
   #[cfg(not(any(windows, target_os = "linux")))]
   let restart = Action::RestartIvycord;
   b.push_div(
      stack,
      b.action_row(
         "ivycord-channel-restart",
         "Restart Needed",
         &format!(
            "The launcher fetches Ivycord from {} when it starts Discord again.",
            chosen.label()
         ),
         "Restart Discord",
         BtnVariant::Primary,
         BtnSize::Medium,
         restart,
      ),
   )
}

/// What a switch to prerelease waits on or found, under the switch.
fn channel_prompt(b: &Builder, mut stack: RawDiv, gate: &crate::channel_gate::Gate) -> RawDiv {
   use crate::channel_gate::Gate;

   match gate {
      Gate::Offer(pin) => {
         let (title, body) = crate::channel_gate::offer_text(pin);
         stack = b.push_div(stack, b.text_block(&title, &body));
         let mut buttons = b.h_row(8.0, false);
         buttons = b.push_button(
            buttons,
            "ivycord-channel-download",
            "Download",
            BtnVariant::Primary,
            BtnSize::Medium,
            Action::ChannelStep(ChannelStep::Download),
         );
         buttons = b.push_button(
            buttons,
            "ivycord-channel-cancel",
            "Cancel",
            BtnVariant::Secondary,
            BtnSize::Medium,
            Action::ChannelStep(ChannelStep::Cancel),
         );
         stack = b.push_div(stack, buttons);
      },
      #[cfg(any(windows, target_os = "linux"))]
      Gate::Staging(pin) => {
         let (line, fraction) =
            crate::discord_update::describe(&crate::discord_update::state());
         stack = b.push_div(
            stack,
            b.action_row(
               "ivycord-channel-staging",
               &format!("Downloading Discord {} for Prerelease", pin.version),
               &line,
               "Cancel",
               BtnVariant::Secondary,
               BtnSize::Medium,
               Action::ChannelStep(ChannelStep::Cancel),
            ),
         );
         stack = b.push_div(stack, b.progress_bar(fraction.unwrap_or(0.0)));
      },
      Gate::Refused(why) => {
         stack = b.push_div(stack, b.text_block("Channel not switched", why));
      },
      Gate::Note(note) => {
         stack = b.push_div(stack, b.text_block("Discord", note));
      },
      _ => {},
   }
   stack
}

/// Asks for explicit confirmation before enabling Ivycord Developer Mode.
pub(super) fn confirm_developer_mode() {
   use crate::modal::{
      ModalButton,
      ModalSection,
      PageModalSpec,
   };

   let page_id = Arc::new(OnceLock::<u64>::new());
   let close_id = Arc::clone(&page_id);
   let id = crate::modal::open_page(PageModalSpec {
      title:    "Enable Ivycord Developer Mode?".to_owned(),
      sections: vec![
         ModalSection::Text {
            title: Some("No support while enabled".to_owned()),
            text:  "Developer Mode unlocks unsupported tools such as installing unverified or \
                    older Discord builds from manifests. Builds installed this way can break \
                    Ivycord patches or crash Discord.\n\nYou will not receive support while \
                    Developer Mode is enabled."
               .to_owned(),
         },
         ModalSection::Footer(vec![ModalButton {
            label:    "Enable Developer Mode".to_owned(),
            danger:   true,
            primary:  false,
            on_press: Arc::new(move || {
               if let Some(&id) = close_id.get() {
                  crate::modal::close_page(id);
               }
               crate::config::update(|config| config.developer_mode = true);
               std::thread::spawn(crate::config::save_or_report);
               log::warn!("ivycord developer mode enabled");
               crate::settings::refresh();
            }),
         }]),
      ],
   });
   let _ = page_id.set(id);
}

#[cfg(any(windows, target_os = "linux"))]
pub(super) fn run_discord_step(step: DiscordStep) {
   use crate::discord_update as discord;
   match step {
      DiscordStep::Check => discord::check(),
      DiscordStep::Download => discord::download(),
      DiscordStep::Cancel => discord::cancel(),
      DiscordStep::Restart => discord::restart(),
      DiscordStep::RefreshManifests => discord::refresh_manifests(),
      DiscordStep::SelectManifest(index) => {
         UI_STATE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .manifest_open = false;
         discord::select_manifest(index);
      },
      DiscordStep::ToggleManifestMenu => {
         let mut ui = UI_STATE.lock().unwrap_or_else(PoisonError::into_inner);
         ui.manifest_open = !ui.manifest_open;
         drop(ui);
         crate::settings::refresh();
      },
      DiscordStep::InstallSelected => discord::install_selected_manifest(),
      DiscordStep::CustomManifest => open_custom_manifest_prompt(),
   }
}

/// Developer-mode inline select and controls to install any Discord
/// build from live manifests or a custom channel/version.
#[cfg(any(windows, target_os = "linux"))]
fn discord_manifest_row(b: &Builder) -> RawDiv {
   use crate::discord_update::{
      self as discord,
      ManifestState,
   };

   let state = discord::manifests();
   if matches!(state, ManifestState::Unchecked) {
      discord::refresh_manifests();
   }
   let busy = discord::busy();
   let mut stack = b.v_stack(10.0);

   match state {
      ManifestState::Unchecked | ManifestState::Loading => {
         b.push_div(
            stack,
            b.action_row(
               "ivycord-discord-manifest-loading",
               "Discord Manifest Builds",
               "Fetching live Discord manifests (canary, development, ptb, stable) and Ivycord's \
                pinned build...",
               "Loading...",
               BtnVariant::Secondary,
               BtnSize::Medium,
               Action::DiscordUpdate(DiscordStep::RefreshManifests),
            ),
         )
      },
      ManifestState::Loaded { catalog, selected } => {
         let desc = "Developer Mode: select any Discord build from live manifests (including \
                     downgrades and channel switches) or enter a custom channel and version.";
         stack = b.push_div(stack, b.text_block("Discord Manifest Builds", desc));
         let actions = discord_manifest_actions(b, !catalog.entries.is_empty(), busy);
         if catalog.entries.is_empty() {
            return b.push_div(stack, actions);
         }
         discord_manifest_picker(b, stack, &catalog.entries, selected, actions)
      },
   }
}

#[cfg(any(windows, target_os = "linux"))]
fn discord_manifest_actions(b: &Builder, has_entries: bool, busy: bool) -> RawDiv {
   let mut actions = b.h_row(8.0, true);
   if has_entries {
      let install_label = if busy { "Working..." } else { "Install" };
      actions = b.push_button(
         actions,
         "ivycord-discord-manifest-install",
         install_label,
         BtnVariant::Primary,
         BtnSize::Medium,
         Action::DiscordUpdate(DiscordStep::InstallSelected),
      );
   }
   actions = b.push_button(
      actions,
      "ivycord-discord-manifest-custom",
      "Custom...",
      BtnVariant::Secondary,
      BtnSize::Medium,
      Action::DiscordUpdate(DiscordStep::CustomManifest),
   );
   b.push_button(
      actions,
      "ivycord-discord-manifest-refresh",
      "Refresh",
      BtnVariant::Secondary,
      BtnSize::Medium,
      Action::DiscordUpdate(DiscordStep::RefreshManifests),
   )
}

#[cfg(any(windows, target_os = "linux"))]
fn discord_manifest_picker(
   b: &Builder,
   mut stack: RawDiv,
   entries: &[crate::discord_update::ManifestEntry],
   selected: usize,
   actions: RawDiv,
) -> RawDiv {
   let chosen = selected.min(entries.len().saturating_sub(1));
   let names: Vec<&str> = entries.iter().map(|entry| entry.label.as_str()).collect();
   let choose = register_action(Action::Choose(
      (0..entries.len())
         .map(|idx| Action::DiscordUpdate(DiscordStep::SelectManifest(idx)))
         .collect(),
   ));

   let mut controls = b.h_row(12.0, true);
   if b.sym.div_push_any.is_some()
      && let Some(mut select) = native_select(
         "ivycord-discord-manifest-select",
         &names,
         Some(chosen),
         &raw const SELECT_FN_VTBL,
         choose,
      )
   {
      let mut wrap = b.raw_div();
      b.style_div(&mut wrap, |s| s.length(s.at.size[0], fraction(0.55)));
      if b.push_any(&mut wrap, &mut select) {
         controls = b.push_div(controls, wrap);
         controls = b.push_div(controls, actions);
         return b.push_div(stack, controls);
      }
   }

   let open = UI_STATE
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .manifest_open;
   let labels: Vec<(&str, bool)> = names
      .iter()
      .enumerate()
      .map(|(idx, &label)| (label, idx == chosen))
      .collect();
   let current_label = names.get(chosen).copied().unwrap_or("Select build");
   let (picker, menu) = b.dropdown(current_label, open, &labels, false, |div, at| {
      let action = at.map_or(
         Action::DiscordUpdate(DiscordStep::ToggleManifestMenu),
         |idx| Action::DiscordUpdate(DiscordStep::SelectManifest(idx)),
      );
      b.clickable(div, action)
   });
   controls = b.push_div(controls, picker);
   controls = b.push_div(controls, actions);
   stack = b.push_div(stack, controls);
   if let Some(menu) = menu {
      stack = b.push_div(stack, menu);
   }
   stack
}

#[cfg(any(windows, target_os = "linux"))]
fn open_custom_manifest_prompt() {
   use crate::modal::Prompt;

   if crate::discord_update::busy() {
      phoenix_ui_desktop::toast("A Discord download is already in progress.");
      return;
   }
   let known = crate::discord_update::known_manifests();
   crate::modal::open_prompt(Prompt {
      title:     "Channel & version (e.g. canary 2.0.100809 or development 2.0.1)".to_owned(),
      on_submit: Arc::new(move |text| {
         match crate::discord_update::parse_custom_manifest(&text, &known) {
            Ok(entry) => crate::discord_update::install_manifest(entry),
            Err(err) => phoenix_ui_desktop::toast(&err),
         }
      }),
   });
}

/// Discord's own update: the pinned build, downloaded only on a press, with
/// a bar while it downloads.
#[cfg(any(windows, target_os = "linux"))]
fn discord_row(b: &Builder) -> RawDiv {
   use crate::discord_update::{
      self as discord,
      State,
   };
   let state = discord::state();
   if matches!(state, State::Unchecked) {
      discord::check();
   }
   let (line, fraction) = discord::describe(&state);
   let (label, variant, step) = match state {
      State::Unchecked | State::Checking => {
         ("Checking...", BtnVariant::Secondary, DiscordStep::Check)
      },
      State::Current => ("Check Again", BtnVariant::Secondary, DiscordStep::Check),
      #[cfg(target_os = "linux")]
      State::Unmanaged => ("Check Again", BtnVariant::Secondary, DiscordStep::Check),
      #[cfg(windows)]
      State::ChannelInstall => ("Check Again", BtnVariant::Secondary, DiscordStep::Check),
      State::Available(_) => ("Download", BtnVariant::Primary, DiscordStep::Download),
      State::Downloading { .. } => ("Cancel", BtnVariant::Secondary, DiscordStep::Cancel),
      State::Unpacking(_) => ("Working...", BtnVariant::Secondary, DiscordStep::Check),
      State::Ready(_) => ("Restart Discord", BtnVariant::Primary, DiscordStep::Restart),
      State::Failed(_) => ("Try Again", BtnVariant::Secondary, DiscordStep::Check),
   };
   let row = b.action_row(
      "ivycord-discord-update",
      "Discord",
      &line,
      label,
      variant,
      BtnSize::Medium,
      Action::DiscordUpdate(step),
   );
   let Some(fraction) = fraction else {
      return row;
   };
   let mut stack = b.v_stack(8.0);
   stack = b.push_div(stack, row);
   b.push_div(stack, b.progress_bar(fraction))
}

/// The installed Discord and the builds Ivycord is tested with. Discord's
/// own updater keeps it current on macOS, so there is nothing to download.
#[cfg(target_os = "macos")]
fn discord_info_row(b: &Builder) -> Option<RawDiv> {
   static FETCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

   let Some(pins) = crate::discord_pins::last() else {
      if !FETCHING.swap(true, std::sync::atomic::Ordering::Relaxed) {
         std::thread::spawn(|| {
            if crate::discord_pins::fetch().is_ok() {
               crate::settings::refresh();
            }
         });
      }
      return None;
   };
   let line = pins.summary(crate::discord_version::installed().as_deref());
   (!line.is_empty()).then(|| b.text_block("Discord", &line))
}

fn update_state() -> (String, &'static str, BtnVariant, Action) {
   let status = update::status();
   if update::busy() {
      return (
         status.unwrap_or_else(|| "Checking for updates...".to_owned()),
         "Working...",
         BtnVariant::Secondary,
         Action::CheckUpdates,
      );
   }
   if let Some(found) = update::found() {
      if let Some(version) = &found.loader
         && crate::update_is_staged(&found)
      {
         return (
            format!("Ivycord {version} is ready. Restart to apply it."),
            "Restart Ivycord",
            BtnVariant::Primary,
            Action::RestartIvycord,
         );
      }
      if let Some(version) = &found.loader
         && let Some(why) = crate::managed::kept(version)
         && !crate::loader_is_installed(version)
      {
         return (
            status.unwrap_or_else(|| {
               format!(
                  "Ivycord {version} was installed, but the restart did not load it: {}.",
                  why.describe()
               )
            }),
            "Apply Updates",
            BtnVariant::Primary,
            Action::ApplyUpdates,
         );
      }
      if !found.plugins.is_empty() {
         let plugins = found.plugins.join(", ");
         let desc = found.loader.as_ref().map_or_else(
            || {
               development_note().map_or_else(
                  || format!("Plugin updates ready: {plugins}"),
                  |note| format!("Plugin updates ready: {plugins} · {note}"),
               )
            },
            |version| {
               let hint = if crate::loader_is_installed(version) {
                  " (restart to apply)"
               } else if crate::recovery::installs_loader() {
                  ""
               } else {
                  " (restart to update)"
               };
               format!("Plugin updates ready: {plugins} · Ivycord {version} available{hint}")
            },
         );
         return (
            desc,
            "Apply Updates",
            BtnVariant::Primary,
            Action::ApplyUpdates,
         );
      }
      if let Some(version) = found.loader {
         if crate::recovery::installs_loader() {
            return (
               status.unwrap_or_else(|| format!("Ivycord {version} is available.")),
               "Apply Updates",
               BtnVariant::Primary,
               Action::ApplyUpdates,
            );
         }
         return (
            format!("Ivycord {version} is available — restart Ivycord to update."),
            "Check for Updates",
            BtnVariant::Secondary,
            Action::CheckUpdates,
         );
      }
   }
   (
      status.unwrap_or_else(|| {
         development_note().map_or_else(
            || {
               format!(
                  "Ivycord {RELEASE} is up to date (build {}).",
                  update::VERSION
               )
            },
            |note| format!("{note}. Ivycord {RELEASE} (build {}).", update::VERSION),
         )
      }),
      "Check for Updates",
      BtnVariant::Secondary,
      Action::CheckUpdates,
   )
}

/// The update page's line for a development build, which never takes the
/// site's loader.
fn development_note() -> Option<String> {
   crate::managed::loader().updates().development_note()
}
