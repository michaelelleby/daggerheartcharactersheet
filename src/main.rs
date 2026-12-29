#![windows_subsystem = "windows"]
//! The Windows program: a window around [`sheetwright::app::App`].

#[cfg(windows)]
fn main() {
    if let Err(e) = windows::run() {
        rfd::MessageDialog::new().set_title("Sheetwright").set_level(rfd::MessageLevel::Error).set_description(format!("Sheetwright could not start.\n\n{e}")).show();
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Sheetwright is a Windows program. `cargo test` runs everywhere.");
}

#[cfg(windows)]
mod windows {
    use eframe::egui;
    use sheetwright::app::{App, Platform};
    use sheetwright::ui::theme;
    use std::path::{Path, PathBuf};

    struct Desktop;
    impl Platform for Desktop {
        fn open_file(&self) -> Option<PathBuf> {
            rfd::FileDialog::new().add_filter("Sheetwright character", &["json"]).pick_file()
        }
        fn save_file(&self, suggested: &str) -> Option<PathBuf> {
            let safe: String = suggested.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
            rfd::FileDialog::new().add_filter("Sheetwright character", &["json"]).set_file_name(format!("{safe}.json")).save_file()
        }
        fn recycle(&self, path: &Path) -> Result<(), String> {
            trash::delete(path).map_err(|e| e.to_string())
        }
        fn show_folder(&self, path: &Path) {
            let _ = std::process::Command::new("explorer").arg(path).spawn(); // nothing useful to do if Explorer is missing
        }
    }

    struct Window(App);
    impl eframe::App for Window {
        fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
            let dark = self.0.settings.dark;
            self.0.frame(ui);
            if dark != self.0.settings.dark { set_title_bar(ui.ctx(), self.0.settings.dark); }
        }
        fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
            self.0.checkpoint();
        }
    }
    fn set_title_bar(ctx: &egui::Context, dark: bool) {
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light }));
    }

    pub fn run() -> eframe::Result {
        // SHEETWRIGHT_HOME allows a portable or test folder.
        let home = std::env::var_os("SHEETWRIGHT_HOME").map(PathBuf::from).or_else(dirs::document_dir).unwrap_or_else(|| ".".into());
        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_title("Sheetwright").with_icon(icon).with_inner_size([1380.0, 900.0]).with_min_inner_size([1080.0, 640.0]),
            centered: true,
            ..Default::default()
        };
        eframe::run_native("Sheetwright", options, Box::new(move |cc| {
            let fonts = std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts").join("segoeui.ttf"));
            theme::install_fonts(&cc.egui_ctx, fonts.and_then(|f| std::fs::read(f).ok()));
            let app = App::new(home.join("Sheetwright"), Box::new(Desktop));
            set_title_bar(&cc.egui_ctx, app.settings.dark);
            Ok(Box::new(Window(app)))
        }))
    }
}
