//! The running program: which character is open, saving, undo, and the dice roller's state.
use crate::character::{Character, Weapon};
use crate::dice::{Dice, DualityRoll, Outcome};
use crate::level::Plan;
use crate::rules::{Rules, TRAITS};
use crate::stats::{Derived, derive};
use crate::storage::{self, Entry, Settings};
use crate::trackers;
use crate::ui::theme::{self, Theme};
use egui::{Color32, Context, Key, Modifiers, Ui};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// What only the operating system can do. The tests supply a stand-in.
pub trait Platform {
    fn open_file(&self) -> Option<PathBuf>;
    fn save_file(&self, suggested: &str) -> Option<PathBuf>;
    fn recycle(&self, path: &Path) -> Result<(), String>;
    fn show_folder(&self, path: &Path);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen { Library, Create, Sheet, LevelUp }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab { Sheet, Cards, Features, Beastform, Companion, Story, Advancement }

/// Where a card picked from the catalogue goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardTarget { Add, PlanMain, PlanExtra(usize), PlanSwap }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand { Primary, Secondary }

/// Filters shared by the catalogue dialogs.
#[derive(Clone, Default, Debug)]
pub struct Filter {
    pub query: String,
    pub tier: i32,
    pub book: usize,
    pub domain: String,
    pub level: String,
    pub everything: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pause { Scene, Short, Long, Session }

#[derive(Clone, Debug)]
pub enum Dialog {
    Damage { amount: i32, armor: bool },
    Rest { pause: Pause, moves: [usize; 3], together: bool, efficient: bool },
    Death { result: String, pool: i32 },
    Weapon(Hand, Filter),
    Armor(Filter),
    Item(Filter),
    Card(CardTarget, Filter),
    Homebrew { name: String, text: String, limit: String },
    Delete(usize),
    About,
}

pub struct LogEntry {
    pub title: String,
    pub result: String,
    pub detail: String,
    pub color: Color32,
}

/// The dice tray.
#[derive(Default)]
pub struct Roller {
    /// What the roll is for; empty means it is named after the trait.
    pub what: String,
    pub trait_index: Option<usize>,
    pub bonus: i32,
    pub modifier: i32,
    pub advantage: i32,
    pub experiences: BTreeSet<usize>,
    pub reaction: bool,
    /// The last action roll was a critical, so the next damage roll is too.
    pub critical: bool,
    pub free: String,
    pub last: Option<DualityRoll>,
    pub rolled_at: f64,
    pub note: String,
    pub log: Vec<LogEntry>,
}

pub struct App {
    pub rules: &'static Rules,
    pub platform: Box<dyn Platform>,
    pub folder: PathBuf,
    pub settings: Settings,
    pub screen: Screen,
    pub files: Vec<Entry>,
    pub unreadable: Vec<String>,
    pub ch: Character,
    pub stats: Derived,
    pub path: Option<PathBuf>,
    pub tab: Tab,
    pub step: usize,
    pub plan: Plan,
    pub roller: Roller,
    pub dialog: Option<Dialog>,
    /// Creation: which of the two "choose one" items, mixed ancestry, and Clank's favoured Experience.
    pub gear: [usize; 2],
    pub mixed: bool,
    pub purpose: usize,
    /// Which equipment is being edited in place: primary, secondary, armor.
    pub editing: [bool; 3],
    /// Tokens chosen to spend, by card name. Unset means all of them.
    pub spend: HashMap<String, i32>,
    toasts: Vec<(String, f64)>,
    undo: Vec<Character>,
    baseline: Character,
    saved: Option<Character>,
    next_save: f64,
    save_failed: bool,
    seen_zoom: Option<f32>,
    pub now: f64,
}

impl App {
    pub fn new(folder: PathBuf, platform: Box<dyn Platform>) -> Self {
        let _ = std::fs::create_dir_all(&folder); // a failure shows up as a failed save
        let settings = Settings::load(&folder);
        let mut app = Self {
            rules: Rules::embedded(), platform, folder, settings, screen: Screen::Library, files: vec![], unreadable: vec![], ch: Character::default(),
            stats: Derived::default(), path: None, tab: Tab::Sheet, step: 0, plan: Plan::default(), roller: Roller::default(), dialog: None, gear: [0; 2],
            mixed: false, purpose: 0, editing: [false; 3], spend: HashMap::new(), toasts: vec![], undo: vec![], baseline: Character::default(),
            saved: None, next_save: 0.0, save_failed: false, seen_zoom: None, now: 0.0,
        };
        app.rescan();
        app
    }

    // ---- files ----
    pub fn rescan(&mut self) {
        (self.files, self.unreadable) = storage::scan(&self.folder);
    }
    pub fn open(&mut self, path: &Path) {
        match storage::read(path) {
            Ok(c) => {
                self.baseline = c.clone();
                self.saved = Some(c.clone());
                self.ch = c;
                self.path = Some(path.to_owned());
                self.screen = Screen::Sheet;
                self.tab = Tab::Sheet;
                self.roller = Roller { free: "d20".into(), ..Roller::default() };
                self.undo.clear();
                self.spend.clear();
                self.editing = [false; 3];
                self.save_failed = false;
            }
            Err(e) => self.toast(e),
        }
    }
    /// Saves the current character under a new name and lists it.
    pub fn save_new(&mut self) -> PathBuf {
        let path = storage::new_path(&self.folder, &mut self.ch);
        self.path = Some(path.clone());
        self.saved = None;
        self.save();
        self.rescan();
        path
    }
    pub fn import(&mut self, path: &Path) {
        match storage::read(path) {
            Ok(c) => {
                self.toast(format!("Imported {}.", c.name));
                self.ch = c;
                self.save_new();
            }
            Err(e) => self.toast(e),
        }
    }
    pub fn save(&mut self) {
        let Some(path) = &self.path else { return };
        if self.saved.as_ref() == Some(&self.ch) { return; }
        match storage::write(path, &self.ch.to_json()) {
            Ok(()) => {
                self.saved = Some(self.ch.clone());
                self.save_failed = false;
            }
            Err(e) if !self.save_failed => {
                self.save_failed = true;
                self.toast(format!("Saving failed: {e}. Check that the Sheetwright folder in Documents is writable."));
            }
            Err(_) => {}
        }
    }
    fn remember(&mut self) {
        if self.ch != self.baseline {
            self.undo.push(std::mem::replace(&mut self.baseline, self.ch.clone()));
            if self.undo.len() > 100 { self.undo.remove(0); }
        }
    }
    pub fn undo(&mut self) {
        self.remember();
        let Some(before) = self.undo.pop() else { return self.toast("Nothing to undo.") };
        self.ch = before.clone();
        self.baseline = before;
        self.roller.experiences.clear();
        self.save();
    }
    /// Saves now and marks this as a step to undo to. Called when leaving the sheet and on exit.
    pub fn checkpoint(&mut self) {
        if matches!(self.screen, Screen::Sheet | Screen::LevelUp) {
            self.remember();
            self.save();
        }
    }
    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.folder) { self.toast(format!("Settings could not be saved: {e}.")); }
    }

    // ---- frame ----
    pub fn theme(&self) -> Theme {
        let mut t = if self.settings.dark { Theme::dark() } else { Theme::light() };
        if let (Some(class), false) = (self.rules.class(&self.ch.class), self.screen == Screen::Library) {
            t.accent = theme::domain_color(&class.domains[0]);
            if t.dark && class.domains[0] == "midnight" { t.accent = Color32::from_rgb(0x64, 0x70, 0xA8); }
        }
        t
    }
    pub fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        self.refresh();
        theme::apply(&ctx, self.theme());
        ui.painter().rect_filled(ctx.content_rect(), 0.0, theme::theme().bg);
        match self.screen {
            Screen::Library => self.view_library(ui),
            Screen::Create => self.view_create(ui),
            Screen::Sheet => self.view_sheet(ui),
            Screen::LevelUp => self.view_level_up(ui),
        }
        self.view_dialog(&ctx);
        self.view_toasts(&ctx);

        let typing = ctx.memory(|m| m.focused().is_some()) && ctx.egui_wants_keyboard_input();
        if self.screen == Screen::Sheet {
            if !typing && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) { self.undo(); }
            if self.ch != self.baseline || self.saved.as_ref() != Some(&self.ch) {
                if self.now >= self.next_save {
                    self.next_save = self.now + 0.5;
                    if !typing { self.remember(); }
                    self.save();
                }
                ctx.request_repaint_after_secs(0.5);
            }
        }
        // egui handles Ctrl +, - and 0; remember the result.
        let zoom = ctx.zoom_factor();
        match self.seen_zoom {
            None => ctx.set_zoom_factor(self.settings.zoom), // takes effect in the next frame
            Some(before) if before != zoom && zoom != self.settings.zoom => {
                self.settings.zoom = zoom;
                self.save_settings();
            }
            Some(_) => {}
        }
        self.seen_zoom = Some(zoom);
    }
    /// Recomputes the derived numbers and keeps marks inside the available slots.
    pub fn refresh(&mut self) {
        self.stats = derive(self.rules, &self.ch);
        let (c, d) = (&mut self.ch, &self.stats);
        c.hp_marked = c.hp_marked.clamp(0, d.hp.value);
        c.stress_marked = c.stress_marked.clamp(0, d.stress.value);
        c.armor_marked = c.armor_marked.clamp(0, d.armor.value);
        c.hope = c.hope.clamp(0, d.hope.value);
        c.companion.stress_marked = c.companion.stress_marked.clamp(0, c.companion.stress_max());
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toasts.push((s.into(), self.now + 4.0));
        if self.toasts.len() > 3 { self.toasts.remove(0); }
    }
    fn view_toasts(&mut self, ctx: &Context) {
        self.toasts.retain(|(_, until)| *until > self.now);
        if self.toasts.is_empty() { return; }
        ctx.request_repaint_after_secs(0.3);
        let t = theme::theme();
        egui::Area::new(egui::Id::unique("toasts")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -22.0]).interactable(false).show(ctx, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                for (s, _) in &self.toasts {
                    egui::Frame::new().fill(t.ink).corner_radius(4).inner_margin(egui::Margin::symmetric(16, 9)).show(ui, |ui| ui.colored_label(t.bg, s));
                }
            });
        });
    }

    // ---- dice ----
    pub fn log(&mut self, title: impl Into<String>, result: impl Into<String>, detail: impl Into<String>, color: Color32) {
        self.roller.log.insert(0, LogEntry { title: title.into(), result: result.into(), detail: detail.into(), color });
        self.roller.log.truncate(40);
    }
    /// Prepares an action roll with a trait.
    pub fn load_roll(&mut self, trait_index: Option<usize>, what: &str, bonus: i32) {
        self.roller.trait_index = trait_index;
        self.roller.what = what.into();
        self.roller.bonus = bonus;
    }
    pub fn roll_dice(&mut self, title: &str, dice: &str) -> Option<i32> {
        self.roll_scaled(title, dice, 1, false)
    }
    fn roll_scaled(&mut self, title: &str, dice: &str, proficiency: i32, critical: bool) -> Option<i32> {
        let Some(d) = Dice::parse(dice) else {
            self.toast("Write dice like 2d6+3.");
            return None;
        };
        let Outcome { total, detail } = d.roll(proficiency, critical);
        self.log(title, total.to_string(), detail, theme::theme().ink);
        Some(total)
    }
    /// Damage uses Proficiency, and the critical from the last attack if there was one.
    pub fn roll_damage(&mut self, name: &str, dice: &str) {
        let critical = std::mem::take(&mut self.roller.critical);
        // Bonuses such as Frenzy's are flat, so they go behind the dice that Proficiency multiplies.
        let bonus = self.stats.damage.value;
        let dice = if bonus == 0 { dice.to_owned() } else { format!("{dice}{bonus:+}") };
        self.roll_scaled(&format!("{name} {}damage", if critical { "critical " } else { "" }), &dice, self.stats.proficiency.value, critical);
    }
    pub fn roll_modifier(&self) -> i32 {
        let r = &self.roller;
        r.trait_index.map_or(0, |t| self.stats.traits[t].value) + r.bonus + r.modifier
            + r.experiences.iter().filter_map(|i| self.ch.experiences.get(*i)).map(|e| e.bonus).sum::<i32>()
    }
    /// Rolls the Duality Dice and applies Hope, Stress and Experience costs.
    pub fn roll_duality(&mut self) {
        let cost = self.roller.experiences.len() as i32;
        if cost > self.ch.hope { return self.toast(format!("You need {cost} Hope to use those Experiences.")); }
        self.ch.hope -= cost;
        let mut modifier = self.roll_modifier();
        let mut notes = Vec::new();
        if !self.roller.reaction {
            let (bonus, extra) = trackers::roll_dice_on_cards(self.rules, &mut self.ch, self.stats.stress.value);
            modifier += bonus;
            notes = extra;
        }
        let roll = DualityRoll::new(modifier, self.roller.advantage);
        let (hope_max, t) = (self.stats.hope.value, theme::theme());
        let c = &mut self.ch;
        if !self.roller.reaction {
            notes.insert(0, if roll.critical() {
                c.hope = (c.hope + 1).min(hope_max);
                c.stress_marked = (c.stress_marked - 1).max(0);
                "Gained a Hope and cleared a Stress.".into()
            } else if !roll.with_hope() {
                "The GM gains a Fear.".into()
            } else if c.hope < hope_max {
                c.hope += 1;
                "Gained a Hope.".into()
            } else {
                "Hope is already full.".into()
            });
        }
        if c.is("Wizard") && c.pattern > 0 && (roll.hope == c.pattern || roll.fear == c.pattern) {
            notes.push("Strange Patterns: gain a Hope or clear a Stress.".into());
        }
        let r = &mut self.roller;
        let title = if !r.what.is_empty() { r.what.clone() } else { r.trait_index.map_or("Duality roll".into(), |t| format!("{} roll", TRAITS[t])) };
        let (kind, color) = if roll.critical() { ("Critical success", t.good) } else if roll.with_hope() { ("With Hope", t.hope) } else { ("With Fear", t.fear) };
        let mut detail = format!("{kind}. Hope {}, Fear {}", roll.hope, roll.fear);
        if modifier != 0 { detail += &format!(", modifier {}", crate::ui::signed(modifier)); }
        if roll.advantage != 0 { detail += &format!(", {} {}", if roll.advantage > 0 { "advantage" } else { "disadvantage" }, crate::ui::signed(roll.advantage)); }
        let used: Vec<_> = r.experiences.iter().filter_map(|i| self.ch.experiences.get(*i)).map(|e| e.name.as_str()).collect();
        if !used.is_empty() { detail += &format!(", used {}", used.join(", ")); }
        r.critical = roll.critical();
        r.last = Some(roll);
        r.rolled_at = self.now;
        r.note = notes.join(" ");
        r.experiences.clear();
        r.modifier = 0;
        r.advantage = 0;
        self.log(title, roll.total().to_string(), detail, color);
    }

    // ---- equipment ----
    pub fn weapon(&mut self, hand: Hand) -> &mut Weapon {
        match hand { Hand::Primary => &mut self.ch.primary, Hand::Secondary => &mut self.ch.secondary }
    }
}
