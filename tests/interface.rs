//! Draws every screen for every subclass without a window and clicks around at random.
//! The program has to survive anything, keep its files readable, and never let two controls share an ID.
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use sheetwright::app::{App, CardTarget, Dialog, Filter, Hand, Pause, Platform, Screen, Tab};
use sheetwright::character::{Armor, Card, Character, CustomFeature, Experience, Item, Tracker, Weapon};
use sheetwright::level::{self, Advance, Pick, Plan, card_allowed};
use sheetwright::rules::{Rules, find};
use sheetwright::ui::theme;
use std::path::{Path, PathBuf};

struct Fake(PathBuf);
impl Platform for Fake {
    fn open_file(&self) -> Option<PathBuf> { None }
    fn save_file(&self, _: &str) -> Option<PathBuf> { Some(self.0.join("copy.json")) }
    fn recycle(&self, p: &Path) -> Result<(), String> { std::fs::remove_file(p).map_err(|e| e.to_string()) }
    fn show_folder(&self, _: &Path) {}
}

struct Driver { ctx: Context, app: App, time: f64, size: egui::Vec2, frames: usize }
impl Driver {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("sheetwright-{name}-{:x}", fastrand::u64(..)));
        let ctx = Context::default();
        theme::install_fonts(&ctx, None);
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        Self { ctx, app: App::new(home.clone(), Box::new(Fake(home))), time: 0.0, size: vec2(1380.0, 900.0), frames: 0 }
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        self.frames += 1;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events, ..RawInput::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear(); // there is no graphics card to send them to
        // egui draws a warning over controls that share an ID.
        for s in &out.shapes {
            if let egui::Shape::Text(t) = &s.shape { assert!(!t.galley.text().contains(" use of "), "{} on {:?} {:?}", t.galley.text(), app.screen, app.tab); }
        }
        self.ctx.tessellate(out.shapes, out.pixels_per_point);
    }
    fn click(&mut self, p: Pos2, button: PointerButton) {
        let press = |pressed| Event::PointerButton { pos: p, button, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![press(true)]);
        self.frame(vec![press(false)]);
    }
    fn wander(&mut self, clicks: usize) {
        for _ in 0..clicks {
            if self.app.screen == Screen::Library {
                let file = self.app.files.first().map(|f| f.path.clone()).or(self.app.path.clone()).unwrap();
                self.app.open(&file);
            }
            let p = pos2(fastrand::f32() * self.size.x, fastrand::f32() * self.size.y);
            self.click(p, if fastrand::u8(..8) == 0 { PointerButton::Secondary } else { PointerButton::Primary });
            if fastrand::u8(..6) == 0 { self.frame(vec![Event::Text("7é".into())]); }
        }
    }
}
fn pick<T>(list: &[T]) -> &T {
    &list[fastrand::usize(..list.len())]
}

/// A random legal plan for the next level.
fn random_plan(c: &Character) -> Plan {
    let r = Rules::embedded();
    let next = c.level + 1;
    for _ in 0..5000 {
        let mut p = Plan { new_experience: "New".into(), ..Plan::default() };
        for _ in 0..60 {
            let mut k = Pick::new(fastrand::i32(2..=4), *pick(&Advance::ALL));
            if level::check(c, next, k.tier, k.kind, &p.picks).is_err() { continue; }
            let n = if k.kind == Advance::Experience { c.experiences.len() } else { 6 };
            k.pair = [Some(fastrand::usize(..n)), Some(fastrand::usize(..n))];
            let sub = pick(&r.subclasses);
            k.sub.clone_from(&sub.name);
            k.class.clone_from(&sub.class);
            k.domain.clone_from(pick(&r.class(&sub.class).unwrap().domains));
            p.picks.push(k);
        }
        let open: Vec<_> = r.cards.iter().filter(|k| card_allowed(r, c, k, next, 10, Some(&p))).collect();
        p.card.clone_from(&pick(&open).name);
        for k in &mut p.picks { if k.kind == Advance::Card { k.card.clone_from(&pick(&open).name); } }
        if level::validate(r, c, &p).is_ok() { return p; }
    }
    panic!("no legal level-up for {} {} at level {}", c.class, c.subclass, c.level);
}

const TABS: [Tab; 7] = [Tab::Sheet, Tab::Cards, Tab::Features, Tab::Beastform, Tab::Companion, Tab::Story, Tab::Advancement];

#[test]
fn every_screen_for_every_subclass() {
    fastrand::seed(7);
    let r = Rules::embedded();
    let mut d = Driver::new("all");
    d.frame(vec![]);
    for (pass, goal) in [1, 5, 10].into_iter().enumerate() {
        for s in &r.subclasses {
            let class = r.class(&s.class).unwrap();
            d.app.screen = Screen::Create;
            d.app.path = None;
            let experiences = ["One", "Two"].map(Experience::new).to_vec();
            d.app.ch = Character { class: class.name.clone(), subclass: s.name.clone(), name: "Tésta Ærø".into(), experiences, ..Character::default() };
            for step in 0..8 {
                d.app.step = step;
                d.frame(vec![]);
            }
            let weapon = |n: &str| find(&r.weapons, n).map(Weapon::from).unwrap_or_default();
            let c = &mut d.app.ch;
            c.traits = class.suggested.trait_values();
            c.ancestry.clone_from(&pick(&r.ancestries).name);
            if pass > 0 { c.ancestry2.clone_from(&pick(&r.ancestries).name); }
            c.community.clone_from(&pick(&r.communities).name);
            if pass == 2 { c.transformation.clone_from(&pick(&r.transformations).name); }
            (c.primary, c.secondary) = (weapon(&class.suggested.primary), weapon(&class.suggested.secondary));
            c.armor = find(&r.armors, &class.suggested.armor).map(Armor::from).unwrap();
            c.items = vec![Item { name: "Rope".into(), ..Item::default() }, Item { name: "Torch".into(), text: "Light".into(), qty: 2 }];
            c.spare[0] = pick(&r.weapons).into();
            c.custom = vec![CustomFeature { name: "Feature".into(), text: "Text".into() }];
            c.trackers = vec![Tracker { name: "Tokens".into(), value: 3, max: 9 }];
            let path = d.app.save_new();
            d.app.open(&path);
            assert_eq!(d.app.screen, Screen::Sheet);
            loop {
                for tab in TABS {
                    d.app.tab = tab;
                    d.frame(vec![]);
                    d.frame(vec![]);
                }
                if d.app.ch.level == goal { break; }
                d.app.plan = Plan::default();
                d.app.screen = Screen::LevelUp;
                d.frame(vec![]);
                d.app.plan = random_plan(&d.app.ch);
                d.frame(vec![]);
                let plan = std::mem::take(&mut d.app.plan);
                level::apply(r, &mut d.app.ch, &plan);
                d.app.screen = Screen::Sheet;
            }
            d.wander(60);
            d.app.dialog = None;
            d.app.checkpoint();
            let saved = d.app.path.clone().unwrap();
            if saved.exists() { sheetwright::storage::read(&saved).unwrap(); }
        }
    }
    d.app.screen = Screen::Library;
    d.app.rescan();
    assert!(d.app.unreadable.is_empty() && d.app.files.len() > 40, "{:?}", d.app.unreadable);
    d.app.settings.dark ^= true;
    d.size = vec2(1080.0, 640.0);
    for _ in 0..3 { d.frame(vec![]); }
    println!("{} frames, {} files", d.frames, d.app.files.len());
    std::fs::remove_dir_all(&d.app.folder).unwrap();
}

/// Every card's trackers, on the card and on the main sheet, with every value they can take.
#[test]
fn trackers_of_every_card() {
    fastrand::seed(3);
    let r = Rules::embedded();
    let mut d = Driver::new("cards");
    d.app.ch = Character { class: "Bard".into(), subclass: "Troubadour".into(), level: 10, traits: [2; 6], ..Character::default() };
    let path = d.app.save_new();
    d.app.open(&path);
    for cards in r.cards.chunks(7) {
        d.app.ch.cards = cards.iter().map(|k| Card::new(&k.name)).collect();
        for tab in [Tab::Cards, Tab::Sheet] {
            d.app.tab = tab;
            for _ in 0..3 { d.frame(vec![]); }
            d.wander(150);
            d.app.dialog = None;
            d.app.screen = Screen::Sheet;
        }
        for p in [Pause::Scene, Pause::Short, Pause::Long, Pause::Session] { d.app.pass_time(p, &[0, 3], true, false); }
        d.frame(vec![]);
    }
    std::fs::remove_dir_all(&d.app.folder).unwrap();
}

#[test]
fn every_dialog() {
    let mut d = Driver::new("dialogs");
    d.app.ch = Character { class: "Warlock".into(), subclass: "Pact of the Endless".into(), ancestry: "Elf".into(), hp_marked: 6, ..Character::default() };
    let path = d.app.save_new();
    d.app.open(&path);
    let f = Filter::default;
    let filtered = Filter { query: "damage".into(), tier: 2, book: 2, everything: true, ..f() };
    let rest = |pause| Dialog::Rest { pause, moves: [0, 1, 3], together: true, efficient: true };
    for dialog in [
        Dialog::Damage { amount: 30, armor: true }, rest(Pause::Scene), rest(Pause::Short), rest(Pause::Long), rest(Pause::Session),
        Dialog::Death { result: "Hope 9".into(), pool: 5 }, Dialog::Weapon(Hand::Primary, f()), Dialog::Weapon(Hand::Secondary, filtered.clone()), Dialog::Armor(f()),
        Dialog::Item(f()), Dialog::Card(CardTarget::Add, f()), Dialog::Card(CardTarget::Add, filtered), Dialog::Card(CardTarget::PlanMain, f()),
        Dialog::Card(CardTarget::PlanExtra(4), f()), Dialog::Homebrew { name: "X".into(), text: "Y".into(), limit: "rest".into() }, Dialog::Delete(0), Dialog::Delete(99), Dialog::About,
    ] {
        d.app.dialog = Some(dialog.clone());
        for _ in 0..4 { d.frame(vec![]); }
        let stays = !matches!(dialog, Dialog::Delete(99));
        assert_eq!(d.app.dialog.is_some(), stays, "{dialog:?}");
        let key = |pressed| Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        // The first Escape may only leave the search field.
        for _ in 0..2 { d.frame(vec![key(true)]); d.frame(vec![key(false)]); }
        assert!(d.app.dialog.is_none(), "Escape closes {dialog:?}");
    }
    std::fs::remove_dir_all(&d.app.folder).unwrap();
}

#[test]
fn changes_are_saved_and_can_be_undone() {
    let mut d = Driver::new("undo");
    d.app.ch = Character { name: "Ida".into(), class: "Bard".into(), subclass: "Wordsmith".into(), ..Character::default() };
    let path = d.app.save_new();
    d.app.open(&path);
    let settle = |d: &mut Driver| for _ in 0..40 { d.frame(vec![]); };
    settle(&mut d);
    d.app.ch.hope = 5;
    settle(&mut d);
    assert_eq!(sheetwright::storage::read(&path).unwrap().hope, 5);
    d.app.ch.hp_marked = 3;
    settle(&mut d);
    d.app.undo();
    assert_eq!((d.app.ch.hp_marked, d.app.ch.hope), (0, 5));
    d.app.undo();
    assert_eq!(d.app.ch.hope, 2);
    assert_eq!(sheetwright::storage::read(&path).unwrap().hope, 2);
    std::fs::remove_dir_all(&d.app.folder).unwrap();
}
