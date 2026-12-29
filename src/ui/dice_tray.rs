//! The dice tray beside the sheet.
use super::theme::{BOLD, HEAD, SMALL, body, font, mix, theme};
use super::widgets::*;
use crate::app::App;
use crate::rules::TRAITS;
use egui::{Align2, Color32, Key, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, Ui, pos2, vec2};
use std::f32::consts::{FRAC_PI_2, PI};

const TUMBLE: f64 = 0.45;

fn d12(ui: &Ui, center: Pos2, radius: f32, color: Color32, value: i32, spin: f32) {
    let ring = |n: usize, r: f32| (0..n).map(move |i| center + r * egui::Vec2::angled(i as f32 * 2.0 * PI / n as f32 - FRAC_PI_2 + spin)).collect::<Vec<_>>();
    let (outer, inner) = (ring(10, radius), ring(5, radius * 0.64));
    let line = Stroke::new(1.5, Color32::from_white_alpha(90));
    let p = ui.painter();
    p.add(Shape::convex_polygon(outer.clone(), color, Stroke::NONE));
    for (i, q) in inner.iter().enumerate() { p.line_segment([*q, outer[i * 2]], line); }
    p.add(Shape::closed_line(inner, line));
    p.text(center, Align2::CENTER_CENTER, value.to_string(), font(HEAD, 26.0), Color32::WHITE);
}

impl App {
    pub(crate) fn dice_tray(&mut self, ui: &mut Ui) {
        let t = theme();
        let w = ui.available_width();
        let count = self.ch.experiences.len();
        self.roller.experiences.retain(|i| *i < count);
        heading(ui, "Dice", 22.0);

        // The Duality Dice, tumbling briefly after a roll.
        let age = self.now - self.roller.rolled_at;
        let tumbling = self.roller.last.is_some() && age < TUMBLE;
        if tumbling { ui.ctx().request_repaint(); }
        let radius = 36.0;
        let (area, _) = ui.allocate_exact_size(vec2(w, radius * 2.0 + 2.0), Sense::hover());
        let (spin, seed) = if tumbling { (((TUMBLE - age) * 9.0) as f32, (age * 28.0) as i32) } else { (0.0, 0) };
        let roll = self.roller.last;
        let fade = |c: Color32| if roll.is_some() { c } else { mix(c, t.panel, 0.45) };
        let show = |v: i32, k: i32| if tumbling { 1 + (seed * k + v) % 12 } else { v };
        let (hope, fear) = roll.map_or((12, 12), |r| (r.hope, r.fear));
        let y = area.top() + radius;
        d12(ui, pos2(area.left() + radius + 4.0, y), radius, fade(mix(t.hope, Color32::from_rgb(106, 67, 0), 0.25)), show(hope, 7), spin);
        d12(ui, pos2(area.left() + radius * 3.0 + 14.0, y), radius, fade(mix(t.fear, Color32::from_rgb(32, 16, 64), 0.3)), show(fear, 5), -spin);
        if let Some(r) = roll.filter(|_| !tumbling) {
            let x = (area.left() + radius * 4.0 + 20.0 + area.right()) / 2.0;
            let (kind, color) = if r.critical() { ("Critical", t.good) } else if r.with_hope() { ("With Hope", t.hope) } else { ("With Fear", t.fear) };
            ui.painter().text(pos2(x, y - 7.0), Align2::CENTER_CENTER, r.total().to_string(), font(HEAD, 40.0), t.ink);
            ui.painter().text(pos2(x, y + 25.0), Align2::CENTER_CENTER, kind, font(BOLD, 14.0), color);
        }
        let note = if roll.is_none() { "Click a trait or a weapon to load a roll." } else if tumbling || self.roller.note.is_empty() { "\u{a0}" } else { &self.roller.note };
        rich_sized(ui, note, 13.5, t.soft);
        ui.add_space(2.0);

        // What the next roll is.
        let mut name = self.roller.trait_index.map_or("No trait", |i| TRAITS[i]).to_owned();
        if choice(ui, "trait", &mut name, ["No trait"].into_iter().chain(TRAITS), "", w) { self.load_roll(crate::rules::trait_index(&name), "", 0); }
        if !self.roller.what.is_empty() {
            let bonus = if self.roller.bonus == 0 { String::new() } else { format!(", {}", signed(self.roller.bonus)) };
            fitted(ui, format!("For {}{bonus}", self.roller.what), body(SMALL), t.soft);
        }
        if let Some(s) = self.stats.spellcast.filter(|s| self.roller.trait_index != Some(*s)) && quiet(ui, format!("Use Spellcast ({})", TRAITS[s])).clicked() {
            self.load_roll(Some(s), "Spellcast Roll", 0);
        }
        ui.horizontal(|ui| for (s, v) in [("Advantage", 1), ("Disadvantage", -1)] {
            let on = self.roller.advantage == v;
            if chip(ui, s, on).clicked() { self.roller.advantage = if on { 0 } else { v }; }
        });
        ui.horizontal(|ui| {
            label(ui, "Other modifier");
            ui.add_space((ui.available_width() - 92.0).max(0.0));
            stepper(ui, &mut self.roller.modifier, -20..=20, true);
        });
        for i in &self.roller.experiences {
            let e = &self.ch.experiences[*i];
            fitted(ui, format!("{} {} (1 Hope)", if e.name.is_empty() { "Experience" } else { &e.name }, signed(e.bonus)), body(SMALL), t.soft);
        }
        ui.checkbox(&mut self.roller.reaction, "Reaction roll").tip("Reaction rolls don't generate Hope or Fear.");
        let m = self.roll_modifier();
        let mut s = String::from("Roll 2d12");
        if m != 0 { s += &format!(" {}", signed(m)); }
        s += match self.roller.advantage { 1 => " +d6", -1 => " −d6", _ => "" };
        if primary_sized(ui, true, s, vec2(w, 36.0)).clicked() { self.roll_duality(); }
        if self.roller.critical { text(ui, "Next damage roll counts as critical.", body(SMALL), t.good); }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let r = field(ui, &mut self.roller.free, "2d6+3", w - 62.0);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if button(ui, "Roll").clicked() || enter {
                let dice = self.roller.free.clone();
                self.roll_dice(&dice, &dice);
            }
        });

        if self.roller.log.is_empty() { return; }
        ui.horizontal(|ui| {
            small_strong(ui, "History");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if quiet(ui, "Clear").clicked() { self.roller.log.clear(); });
        });
        ScrollArea::vertical().id_salt("log").auto_shrink(false).show(ui, |ui| {
            // Don't give the result away while the dice tumble.
            for e in self.roller.log.iter().skip(usize::from(tumbling)) {
                let width = ui.available_width() - 6.0;
                let number = ui.painter().layout_no_wrap(e.result.clone(), font(HEAD, 21.0), e.color);
                let left = width - number.size().x - if e.result.is_empty() { 0.0 } else { 8.0 };
                let start = ui.cursor().min;
                ui.painter().galley(pos2(start.x + width - number.size().x, start.y - 2.0), number, e.color);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(start, vec2(left, UNBOUNDED))));
                child.spacing_mut().item_spacing.y = 1.0;
                fitted(&mut child, &e.title, font(BOLD, 14.0), t.ink);
                rich_sized(&mut child, &e.detail, 13.0, t.soft);
                let used = child.min_rect();
                ui.allocate_rect(used, Sense::hover());
                ui.add_space(4.0);
            }
        });
    }
}
