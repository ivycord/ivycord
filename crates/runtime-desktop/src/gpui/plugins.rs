//! The Plugins tab: one toolbar for search, install and bulk actions, then an
//! equal-height card grid.

use phoenix_runtime::PluginInfo;

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   DesktopCompat,
   PluginFilter,
   RawDiv,
   UiState,
   chain,
   chrome::Theme,
   fraction,
   gpui_px,
   matches_query,
};

/// Settings' gear, for a card whose plugin or theme has settings.
pub(super) const GEAR_SVG: &str =
   "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path fill-rule=\"evenodd\" \
    d=\"M19.90 9.81 L22.64 10.17 L22.64 13.83 L19.90 14.19 L19.13 16.04 L20.82 18.23 L18.23 20.82 \
    L16.04 19.13 L14.19 19.90 L13.83 22.64 L10.17 22.64 L9.81 19.90 L7.96 19.13 L5.77 20.82 L3.18 \
    18.23 L4.87 16.04 L4.10 14.19 L1.36 13.83 L1.36 10.17 L4.10 9.81 L4.87 7.96 L3.18 5.77 L5.77 \
    3.18 L7.96 4.87 L9.81 4.10 L10.17 1.36 L13.83 1.36 L14.19 4.10 L16.04 4.87 L18.23 3.18 L20.82 \
    5.77 L19.13 7.96Z M12 8.6 A3.4 3.4 0 1 0 12 15.4 A3.4 3.4 0 1 0 12 8.6Z\"/></svg>";

/// An `i` in a ring, for a card whose plugin has only details.
const INFO_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                        fill-rule=\"evenodd\" d=\"M12 2 A10 10 0 1 0 12 22 A10 10 0 1 0 12 2Z M12 \
                        3.8 A8.2 8.2 0 1 1 12 20.2 A8.2 8.2 0 1 1 12 3.8Z M10.9 10.5 H13.1 V17 \
                        H10.9Z M12 6.4 A1.35 1.35 0 1 0 12 9.1 A1.35 1.35 0 1 0 12 6.4Z\"/></svg>";

/// The filters, the install buttons and the bulk controls, then the plugin
/// grid.
pub(super) fn render_tab(
   b: &Builder,
   root: RawDiv,
   plugins: &[PluginInfo],
   ui: &UiState,
   search: Option<crate::modal::PageField>,
) -> RawDiv {
   const FILTERS: [PluginFilter; 3] = [
      PluginFilter::All,
      PluginFilter::Enabled,
      PluginFilter::Disabled,
   ];
   let shown: Vec<&PluginInfo> = plugins.iter().filter(|plugin| usable(plugin)).collect();
   let tabs: Vec<(String, bool, Action)> = FILTERS
      .into_iter()
      .map(|filter| {
         let count = shown.iter().filter(|plugin| filter.keeps(plugin)).count();
         (format!("{} ({count})", filter.label()), filter == ui.filter, Action::SetFilter(filter))
      })
      .collect();
   let (root, query) = super::page::tab_toolbar(b, root, search, &tabs, toolbar_actions(b));

   let cards = shown
      .into_iter()
      .filter(|plugin| {
         ui.filter.keeps(plugin)
            && matches_query(&plugin.name, plugin.header.description.as_deref(), &query)
      })
      .map(|plugin| card(b, plugin))
      .collect();
   let empty = if plugins.is_empty() {
      "Open Plugin Catalog to install plugins."
   } else {
      "No plugins match the current filters."
   };
   b.push_div(root, grid_cols(b, "Plugins", cards, empty, 3))
}

/// Whether a plugin belongs in the list: this platform runs it and this
/// Discord build has what it hooks. The rest come back once a build fits.
fn usable(plugin: &PluginInfo) -> bool {
   DesktopCompat::of(&plugin.name, &plugin.header.platform) != DesktopCompat::Unsupported
      && !plugin
         .state
         .error()
         .is_some_and(|err| err.contains("not-found-in-this-build"))
}

/// Shows Ivycord's plugins folder in the file manager. The opener waits for
/// its child, so it runs off Discord's UI thread.
pub(super) fn open_folder() {
   let Some(dir) = phoenix_runtime::state().map(phoenix_runtime::State::plugins_dir) else {
      return;
   };
   std::thread::spawn(move || crate::gpui_theme::open_dir(&dir));
}

/// The install buttons, the folder button and the bulk switches beside the
/// filter.
fn toolbar_actions(b: &Builder) -> RawDiv {
   let mut actions = b.h_row(6.0, false);
   actions = b.push_button(
      actions,
      "ivycord-toolbar-install-url",
      "+ URL",
      BtnVariant::Primary,
      BtnSize::Small,
      Action::OpenInstallUrl,
   );
   actions = b.push_button(
      actions,
      "ivycord-toolbar-install-file",
      "+ File",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::InstallFromFile,
   );
   actions = b.push_button(
      actions,
      "ivycord-plugins-folder",
      "Open Folder",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::OpenPluginsFolder,
   );

   actions = b.push_button(
      actions,
      "ivycord-bulk-enable",
      "Enable All",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::SetAllPlugins(true),
   );
   actions = b.push_button(
      actions,
      "ivycord-bulk-disable",
      "Disable All",
      BtnVariant::Secondary,
      BtnSize::Small,
      Action::SetAllPlugins(false),
   );
   actions
}

/// HSLA red for a plugin whose patch this Discord build lacks.
const BROKEN: [f32; 4] = [0.0, 0.85, 0.68, 1.0];

/// Nightcord's plugin glyph, drawn before every card's name.
const PUZZLE_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                          d=\"M20.5 11H19V7c0-1.1-.9-2-2-2h-4V3.5C13 2.12 11.88 1 10.5 1S8 2.12 8 \
                          3.5V5H4c-1.1 0-1.99.9-1.99 2v3.8H3.5c1.49 0 2.7 1.21 2.7 2.7s-1.21 \
                          2.7-2.7 2.7H2V20c0 1.1.9 2 2 2h3.8v-1.5c0-1.49 1.21-2.7 2.7-2.7 1.49 0 \
                          2.7 1.21 2.7 2.7V22H17c1.1 0 2-.9 2-2v-4h1.5c1.38 0 2.5-1.12 \
                          2.5-2.5S21.88 11 20.5 11z\"/></svg>";

/// A plugin's card laid out like Nightcord's: icon and name on top, the
/// description under them, then the info and settings buttons on the left
/// and the switch on the right of the bottom row.
fn card(b: &Builder, plugin: &PluginInfo) -> RawDiv {
   const ALIGN_CENTER: u8 = 4;
   // Space-between pins the bottom row to the foot of a card stretched to
   // its row's tallest, as Nightcord's flex: 1 note does.
   const JUSTIFY_SPACE_BETWEEN: u8 = 6;
   let mut desc = plugin.header.description.clone().unwrap_or_default();
   // The modal shows the whole error; a stack trace would stretch the card.
   if let Some(err) = plugin.state.error().and_then(|err| err.lines().next()) {
      if !desc.is_empty() {
         desc.push_str(" · ");
      }
      desc.push_str("Error: ");
      desc.push_str(err);
   }

   let mut top = b.h_row(12.0, false);
   if let (Some(svgs), Some(path)) = (super::SVG.get(), crate::icons::register(PUZZLE_SVG)) {
      let mut icon_box = b.raw_div();
      b.style_div(&mut icon_box, |s| {
         s.length(s.at.size[0], gpui_px(20.0));
         s.length(s.at.size[1], gpui_px(20.0));
         s.float(s.at.flex_shrink, 0.0);
         s.set(s.at.align_items, ALIGN_CENTER);
      });
      let mut icon = super::svg_icon(b, svgs, path, gpui_px(18.0), b.theme.muted);
      b.push_any(&mut icon_box, &mut icon);
      top = b.push_div(top, icon_box);
   }
   match b.text_line_weighted(&plugin.name, b.theme.text, 15.0, Some(700.0)) {
      Some(name) => top = b.push_div(top, name),
      None => top = b.push_div(top, b.text_block(&plugin.name, "")),
   }

   let mut note = b
      .text_line(&desc, b.theme.muted, 13.0)
      .unwrap_or_else(|| b.text_block("", &desc));
   b.style_div(&mut note, |s| s.pad_xy(0.0, 12.0));

   let mut actions = b.h_row(8.0, false);
   let broken = plugin.state.is_on() && !crate::holds::missing(&plugin.name).is_empty();
   let badge = if broken {
      b.chip("Broken on this build", BROKEN, 0.14)
   } else {
      b.compat_badge(DesktopCompat::of(&plugin.name, &plugin.header.platform))
   };
   if let Some(badge) = badge {
      actions = b.push_div(actions, badge);
   }
   if let Some(info) = b.icon_button(INFO_SVG, "i", Action::OpenPlugin(plugin.name.clone())) {
      actions = b.push_div(actions, info);
   }
   if !plugin.settings.is_empty()
      && let Some(gear) = b.icon_button(GEAR_SVG, "\u{2699}", Action::OpenPlugin(plugin.name.clone()))
   {
      actions = b.push_div(actions, gear);
   }
   let mut bottom = b.h_row(8.0, true);
   b.style_div(&mut bottom, |s| s.length(s.at.size[0], super::W_FULL));
   bottom = b.push_div(bottom, actions);
   if plugin.state.supported() {
      bottom = b.push_div(
         bottom,
         b.switch_row(
            &format!("ivycord-plugin-{}", plugin.name),
            "",
            None,
            plugin.state.is_on(),
            Action::TogglePlugin(plugin.name.clone()),
         ),
      );
   }

   let mut card = b.v_stack(0.0);
   b.style_div(&mut card, |s| {
      s.set(s.at.justify_content, JUSTIFY_SPACE_BETWEEN);
      s.lengths(&s.at.border_widths, gpui_px(1.0));
      s.lengths(&s.at.corner_radii, gpui_px(8.0));
      s.lengths(&s.at.padding, gpui_px(12.0));
      s.hsla(s.at.border_color, Theme::alpha(b.theme.border, 0.24));
      s.solid_background(Theme::alpha(b.theme.text, 0.03));
      s.length(s.at.size[0], fraction(1.0 / 3.0));
      s.length(s.at.min_size[0], gpui_px(0.0));
   });
   card = b.push_div(card, top);
   card = b.push_div(card, note);
   b.push_div(card, bottom)
}

/// A card's name over its description, with `badge` under them.
pub(super) fn card_text(b: &Builder, name: &str, desc: &str, badge: Option<RawDiv>) -> RawDiv {
   let mut text = b.v_stack(6.0);
   // The styled lines need optional symbols; a build without them still names
   // the plugin and shows its description through the required text block.
   match (
      b.text_line_weighted(name, b.theme.text, 15.0, Some(600.0)),
      b.text_line(desc, b.theme.muted, 13.0),
   ) {
      (Some(title), Some(line)) => {
         text = b.push_div(text, title);
         text = b.push_div(text, line);
      },
      _ => text = b.push_div(text, b.text_block(name, desc)),
   }
   match badge {
      Some(badge) => b.push_div(text, badge),
      None => text,
   }
}

/// `title` and its count over `cards`, two to a row and as tall as the
/// tallest in their row, or `empty` when there are none.
pub(super) fn grid(b: &Builder, title: &str, cards: Vec<RawDiv>, empty: &str) -> RawDiv {
   grid_cols(b, title, cards, empty, 2)
}

/// [`grid`] with `cols` cards to a row, each as tall as the tallest in it.
pub(super) fn grid_cols(
   b: &Builder,
   title: &str,
   cards: Vec<RawDiv>,
   empty: &str,
   cols: usize,
) -> RawDiv {
   const ALIGN_STRETCH: u8 = 6;
   let mut body = b.v_stack(10.0);
   if let Some(label) = b.text_line_weighted(
      &format!("{title} ({})", cards.len()),
      b.theme.text,
      16.0,
      Some(600.0),
   ) {
      body = b.push_div(body, label);
   }
   if cards.is_empty() {
      let mut message = b.card(8.0, 16.0, 8.0, 0.18);
      message = b.push_div(message, b.text_block("Nothing here", empty));
      return b.push_div(body, message);
   }
   let cols = cols.max(1);
   let gap = if cols > 2 { 16.0 } else { 12.0 };
   let mut rows = b.v_stack(gap);
   let mut cards = cards.into_iter().peekable();
   while cards.peek().is_some() {
      let mut row = b.h_row(gap, false);
      b.style_div(&mut row, |s| s.set(s.at.align_items, ALIGN_STRETCH));
      let mut placed = 0;
      for card in cards.by_ref().take(cols) {
         row = b.push_div(row, card);
         placed += 1;
      }
      // Empty slots keep a short last row's cards as wide as the others.
      #[expect(clippy::cast_precision_loss, reason = "a handful of columns")]
      let share = 1.0 / cols as f32;
      for _ in placed..cols {
         let mut spacer = b.raw_div();
         b.style_div(&mut spacer, |s| {
            s.length(s.at.size[0], fraction(share));
            s.float(s.at.flex_shrink, 1.0);
            s.length(s.at.min_size[0], gpui_px(0.0));
         });
         row = b.push_div(row, spacer);
      }
      rows = b.push_div(rows, row);
   }
   b.push_div(body, rows)
}

/// A half-width card: `body` on the left, `controls` on the right.
pub(super) fn frame(b: &Builder, body: RawDiv, controls: RawDiv) -> RawDiv {
   const ALIGN_START: u8 = 2;
   const JUSTIFY_SPACE_BETWEEN: u8 = 6;
   let mut card = chain(b.sym.div_flex, b.raw_div());
   b.style_div(&mut card, |s| {
      s.lengths(&s.at.gap, gpui_px(12.0));
      s.set(s.at.align_items, ALIGN_START);
      s.set(s.at.justify_content, JUSTIFY_SPACE_BETWEEN);
      s.lengths(&s.at.border_widths, gpui_px(1.0));
      s.lengths(&s.at.corner_radii, gpui_px(10.0));
      s.lengths(&s.at.padding, gpui_px(14.0));
      s.hsla(s.at.border_color, Theme::alpha(b.theme.border, 0.24));
      // A faint tint of the text color lifts the card off whatever the theme
      // paints behind it, where a solid surface gray clashed with dark themes.
      s.solid_background(Theme::alpha(b.theme.text, 0.03));
      s.length(s.at.size[0], fraction(0.5));
      // Flex items keep their content's width unless allowed below it, which
      // pushed the pair past the page and the text past the controls.
      s.length(s.at.min_size[0], gpui_px(0.0));
   });
   let mut body = body;
   b.style_div(&mut body, |s| {
      s.length(s.at.min_size[0], gpui_px(0.0));
      s.float(s.at.flex_shrink, 1.0);
   });
   card = b.push_div(card, body);
   let mut controls = controls;
   b.style_div(&mut controls, |s| s.float(s.at.flex_shrink, 0.0));
   b.push_div(card, controls)
}
