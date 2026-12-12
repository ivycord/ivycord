//! `ivycord-loader.exe`: point it at Discord Phoenix's `Discord.exe` and it
//! installs Ivycord for it. It carries the launcher (`ivycord.exe`, from
//! `crates/inject`), `phoenix.dll` and the plugins, writes them where the
//! launcher and the runtime look, and hands off to the launcher, which saves
//! the chosen Discord, adds Start Menu and Desktop shortcuts and starts
//! Discord with Ivycord injected. Later starts go through those shortcuts.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)] mod install;

#[cfg(not(windows))]
fn main() {
   eprintln!("ivycord-loader only runs on Windows");
}

#[cfg(windows)]
fn main() -> eframe::Result {
   // `--install <Discord.exe>` installs without a window, for scripts.
   let args: Vec<_> = std::env::args_os().skip(1).collect();
   if args.first().is_some_and(|arg| arg == "--install") {
      let code = match args.get(1).map(|exe| install::install(std::path::Path::new(exe), &|_| {})) {
         Some(Ok(())) => 0,
         Some(Err(err)) => {
            eprintln!("{err}");
            1
         },
         None => {
            eprintln!("--install needs the path to Discord.exe");
            2
         },
      };
      std::process::exit(code);
   }
   let options = eframe::NativeOptions {
      viewport: eframe::egui::ViewportBuilder::default()
         .with_title("Ivycord Loader")
         .with_inner_size([560.0, 460.0])
         .with_resizable(false)
         .with_maximize_button(false),
      ..Default::default()
   };
   eframe::run_native("Ivycord Loader", options, Box::new(|cc| Ok(Box::new(ui::Loader::new(cc)))))
}

#[cfg(windows)]
mod ui {
   use std::{
      path::PathBuf,
      sync::mpsc::{
         Receiver,
         Sender,
         channel,
      },
      thread,
   };

   use eframe::egui::{
      self,
      Color32,
      CornerRadius,
      RichText,
      Stroke,
   };

   use crate::install::{
      self,
      Found,
   };

   const BACKGROUND: Color32 = Color32::from_rgb(0x1e, 0x1f, 0x22);
   const PANEL: Color32 = Color32::from_rgb(0x2b, 0x2d, 0x31);
   const FIELD: Color32 = Color32::from_rgb(0x1e, 0x1f, 0x22);
   const BORDER: Color32 = Color32::from_rgb(0x3f, 0x41, 0x47);
   const TEXT: Color32 = Color32::from_rgb(0xf2, 0xf3, 0xf5);
   const MUTED: Color32 = Color32::from_rgb(0x94, 0x9b, 0xa4);
   const ACCENT: Color32 = Color32::from_rgb(0x3b, 0xa5, 0x5d);
   const DANGER: Color32 = Color32::from_rgb(0xda, 0x37, 0x3c);

   /// What a background job reports back.
   enum Report {
      Step(String),
      Done(String),
      Failed(String),
   }

   pub struct Loader {
      found:    Vec<Found>,
      exe:      Option<PathBuf>,
      status:   Option<(String, Color32)>,
      busy:     bool,
      reports:  Option<Receiver<Report>>,
      installed: bool,
   }

   impl Loader {
      pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
         style(&cc.egui_ctx);
         let found = install::discover();
         let exe = found.first().map(|found| found.exe.clone());
         Self {
            found,
            exe,
            status: None,
            busy: false,
            reports: None,
            installed: install::launcher().is_some(),
         }
      }

      /// Runs `job` off the UI thread, showing its steps as it goes.
      fn spawn(&mut self, ctx: &egui::Context, job: impl FnOnce(&Sender<Report>) + Send + 'static) {
         let (tx, rx) = channel();
         let ctx = ctx.clone();
         self.busy = true;
         self.reports = Some(rx);
         thread::spawn(move || {
            job(&tx);
            ctx.request_repaint();
         });
      }

      fn poll(&mut self) {
         let Some(rx) = &self.reports else {
            return;
         };
         while let Ok(report) = rx.try_recv() {
            match report {
               Report::Step(step) => self.status = Some((format!("{step}..."), MUTED)),
               Report::Done(text) => {
                  self.status = Some((text, ACCENT));
                  self.busy = false;
               },
               Report::Failed(text) => {
                  self.status = Some((text, DANGER));
                  self.busy = false;
               },
            }
         }
         if !self.busy {
            self.reports = None;
            self.installed = install::launcher().is_some();
         }
      }

      fn install(&mut self, ctx: &egui::Context) {
         let Some(exe) = self.exe.clone() else {
            return;
         };
         let repaint = ctx.clone();
         self.spawn(ctx, move |tx| {
            let step = |text: &str| {
               let _ = tx.send(Report::Step(text.to_owned()));
               repaint.request_repaint();
            };
            let _ = tx.send(match install::install(&exe, &step) {
               Ok(()) => Report::Done(
                  "Installed. Discord is starting with Ivycord, and the Ivycord shortcut starts it \
                   from now on."
                     .to_owned(),
               ),
               Err(err) => Report::Failed(format!("Couldn't install: {err}")),
            });
         });
      }

      fn uninstall(&mut self, ctx: &egui::Context) {
         self.spawn(ctx, |tx| {
            let _ = tx.send(Report::Step("Removing Ivycord".to_owned()));
            let _ = tx.send(match install::uninstall() {
               Ok(()) => Report::Done(
                  "Removed Ivycord's launcher and shortcuts. Discord itself is untouched.".to_owned(),
               ),
               Err(err) => Report::Failed(format!("Couldn't uninstall: {err}")),
            });
         });
      }

      fn browse(&mut self) {
         let picked = rfd::FileDialog::new()
            .set_title("Pick Discord Phoenix's Discord.exe")
            .add_filter("Discord", &["exe"])
            .pick_file();
         if let Some(exe) = picked {
            self.status = install::check(&exe).map(|why| (why, DANGER));
            self.exe = Some(exe);
         }
      }
   }

   impl eframe::App for Loader {
      fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
         self.poll();
         let ctx = ui.ctx().clone();
         egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BACKGROUND).inner_margin(28.0))
            .show(ui, |ui| {
               header(ui);
               ui.add_space(20.0);
               self.picker(ui);
               ui.add_space(16.0);
               self.actions(ui, &ctx);
               ui.add_space(14.0);
               if let Some((text, color)) = &self.status {
                  ui.label(RichText::new(text).color(*color).size(13.0));
               }
               ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                  footer(ui);
               });
            });
      }
   }

   impl Loader {
      fn picker(&mut self, ui: &mut egui::Ui) {
         card(ui, |ui| {
            ui.label(RichText::new("DISCORD PHOENIX").color(MUTED).size(11.0).strong());
            ui.add_space(6.0);
            let shown = self
               .exe
               .as_ref()
               .map_or_else(|| "Nothing picked yet".to_owned(), |exe| exe.display().to_string());
            ui.horizontal(|ui| {
               egui::Frame::NONE
                  .fill(FIELD)
                  .stroke(Stroke::new(1.0, BORDER))
                  .corner_radius(CornerRadius::same(6))
                  .inner_margin(egui::Margin::symmetric(10, 8))
                  .show(ui, |ui| {
                     ui.set_width(ui.available_width() - 96.0);
                     ui.add(egui::Label::new(RichText::new(shown).color(TEXT).size(13.0)).truncate());
                  });
               if ui
                  .add_enabled(!self.busy, button("Browse", PANEL).min_size(egui::vec2(84.0, 34.0)))
                  .clicked()
               {
                  self.browse();
               }
            });
            if !self.found.is_empty() {
               ui.add_space(10.0);
               ui.label(RichText::new("Found on this PC").color(MUTED).size(12.0));
               let found = self.found.clone();
               for item in found {
                  let chosen = self.exe.as_ref() == Some(&item.exe);
                  let text = RichText::new(&item.label).color(if chosen { TEXT } else { MUTED }).size(13.0);
                  if ui.add_enabled(!self.busy, egui::Button::selectable(chosen, text)).clicked() {
                     self.status = None;
                     self.exe = Some(item.exe);
                  }
               }
            }
         });
      }

      fn actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
         let ready = install::has_files()
            && !self.busy
            && self.exe.as_deref().is_some_and(|exe| install::check(exe).is_none());
         ui.horizontal(|ui| {
            let label = if self.installed { "Reinstall" } else { "Install" };
            if ui.add_enabled(ready, button(label, ACCENT).min_size(egui::vec2(140.0, 38.0))).clicked() {
               self.install(ctx);
            }
            if self.installed {
               if ui
                  .add_enabled(!self.busy, button("Launch", PANEL).min_size(egui::vec2(100.0, 38.0)))
                  .clicked()
               {
                  self.status = Some(match install::launch() {
                     Ok(()) => ("Starting Discord with Ivycord.".to_owned(), ACCENT),
                     Err(err) => (format!("Couldn't start: {err}"), DANGER),
                  });
               }
               ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                  if ui
                     .add_enabled(!self.busy, button("Uninstall", DANGER).min_size(egui::vec2(100.0, 38.0)))
                     .clicked()
                  {
                     self.uninstall(ctx);
                  }
               });
            }
            if self.busy {
               ui.spinner();
            }
         });
         if !install::has_files() {
            ui.label(
               RichText::new("This build of the loader carries no Ivycord files to install.")
                  .color(DANGER)
                  .size(13.0),
            );
         }
      }
   }

   fn header(ui: &mut egui::Ui) {
      ui.horizontal(|ui| {
         let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
         ui.painter().rect_filled(rect, CornerRadius::same(10), ACCENT);
         ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "I",
            egui::FontId::proportional(24.0),
            Color32::WHITE,
         );
         ui.add_space(6.0);
         ui.vertical(|ui| {
            ui.label(RichText::new("Ivycord").color(TEXT).size(24.0).strong());
            ui.label(RichText::new("Plugins and tweaks for Discord Phoenix").color(MUTED).size(13.0));
         });
      });
   }

   fn footer(ui: &mut egui::Ui) {
      let version = install::loader_version();
      let text = if version.is_empty() {
         format!("{} plugins", install::plugin_count())
      } else {
         format!("Loader {version} with {} plugins", install::plugin_count())
      };
      ui.label(RichText::new(text).color(MUTED).size(11.0));
   }

   fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
      egui::Frame::NONE
         .fill(PANEL)
         .stroke(Stroke::new(1.0, BORDER))
         .corner_radius(CornerRadius::same(8))
         .inner_margin(16.0)
         .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
         });
   }

   fn button(text: &str, fill: Color32) -> egui::Button<'_> {
      egui::Button::new(RichText::new(text).color(Color32::WHITE).size(14.0).strong())
         .fill(fill)
         .stroke(Stroke::NONE)
         .corner_radius(CornerRadius::same(6))
   }

   fn style(ctx: &egui::Context) {
      let mut visuals = egui::Visuals::dark();
      visuals.panel_fill = BACKGROUND;
      visuals.window_fill = BACKGROUND;
      visuals.override_text_color = Some(TEXT);
      visuals.selection.bg_fill = Color32::from_rgb(0x40, 0x42, 0x49);
      visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x35, 0x37, 0x3c);
      ctx.set_visuals(visuals);
   }
}
