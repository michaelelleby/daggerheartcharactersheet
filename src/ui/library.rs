//! The list of characters.
use super::theme::{BODY, BOLD, HEAD, body, domain_color, font, theme};
use super::widgets::*;
use crate::app::{App, Dialog, Screen};
use egui::{Align2, Color32, CornerRadius, CursorIcon, Shape, Stroke, Ui, pos2, vec2};

impl App {
    pub(crate) fn view_library(&mut self, ui: &mut Ui) {
        let screen = ui.ctx().content_rect();
        let side = ((screen.width() - 1160.0) / 2.0).max(28.0);
        let (mut open, mut delete) = (None, None);
        scroll_region(ui, "library", screen, vec2(side, 30.0), |ui| {
            ui.horizontal(|ui| {
                heading(ui, "Sheetwright", 40.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "About").clicked() { self.dialog = Some(Dialog::About); }
                    if button(ui, if self.settings.dark { "Light" } else { "Dark" }).clicked() { self.toggle_theme(); }
                    if button(ui, "Open folder").clicked() { self.platform.show_folder(&self.folder); }
                    if button(ui, "Import").clicked() && let Some(p) = self.platform.open_file() { self.import(&p); }
                    if primary_if(ui, true, "New character").clicked() { self.start_creation(); }
                });
            });
            ui.add_space(14.0);
            if !self.unreadable.is_empty() {
                warn(ui, format!("These files could not be read: {}", self.unreadable.join(", ")));
            }
            if self.files.is_empty() {
                ui.add_space(50.0);
                heading(ui, "No characters yet", 26.0);
                text(ui, "Create one from any of the 13 classes. Characters are saved as files in Documents\\Sheetwright.", body(BODY), theme().soft);
            }
            let files = &self.files;
            masonry(ui, "files", files.len(), 262.0, true, |ui, i, tile| {
                let (t, f) = (theme(), &files[i]);
                let class = self.rules.class(&f.class);
                let color = |i: usize| domain_color(class.map_or("", |c| c.domains[i].as_str()));
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 138.0), egui::Sense::hover());
                let (a, b, p) = (rect.min, rect.max, ui.painter());
                let bar = egui::Rect::from_min_size(a, vec2(rect.width(), 40.0));
                p.rect_filled(bar, CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, color(1));
                p.add(Shape::convex_polygon(vec![a, pos2(b.x - 86.0, a.y), pos2(b.x - 108.0, a.y + 40.0), pos2(a.x, a.y + 40.0)], color(0), Stroke::NONE));
                p.text(a + vec2(14.0, 20.0), Align2::LEFT_CENTER, &f.class, font(HEAD, 20.0), Color32::WHITE);
                p.text(pos2(b.x - 40.0, a.y + 20.0), Align2::CENTER_CENTER, format!("Level {}", f.level), font(BOLD, 14.0), Color32::WHITE);
                let w = rect.width() - 28.0;
                paint_fitted(ui, a + vec2(14.0, 48.0), &f.name, font(HEAD, 22.0), t.ink, w);
                paint_fitted(ui, a + vec2(14.0, 80.0), &f.subclass, body(14.0), t.soft, w);
                paint_fitted(ui, a + vec2(14.0, 102.0), &f.heritage, body(14.0), t.soft, w - 62.0);
                let corner = egui::Rect::from_min_size(b - vec2(68.0, 34.0), vec2(60.0, 28.0));
                region(ui, ("delete", i), corner, egui::Vec2::ZERO, |ui| if quiet(ui, "Delete").clicked() { delete = Some(i); });
                if tile.clone().on_hover_cursor(CursorIcon::PointingHand).clicked() { open = Some(f.path.clone()); }
                Look::choice(tile, false)
            });
        });
        if let Some(i) = delete { self.dialog = Some(Dialog::Delete(i)); }
        if let Some(p) = open { self.open(&p); }
    }
    pub(crate) fn toggle_theme(&mut self) {
        self.settings.dark ^= true;
        self.save_settings();
    }
    pub(crate) fn start_creation(&mut self) {
        self.ch = crate::character::Character { experiences: vec![Default::default(); 2], ..Default::default() };
        self.path = None;
        self.step = 0;
        self.gear = [0; 2];
        self.mixed = false;
        self.purpose = 0;
        self.screen = Screen::Create;
    }
}
