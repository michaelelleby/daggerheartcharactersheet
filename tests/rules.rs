//! Rules maths, levelling, dice and save files.
use sheetwright::character::{Armor, Card, Character, Experience, Weapon};
use sheetwright::dice::{Dice, DualityRoll};
use sheetwright::level::{Advance, Pick, Plan, apply, card_allowed, check, undo, validate};
use sheetwright::rules::{INSTINCT, Rules, find};
use sheetwright::stats::{active_features, derive};
use sheetwright::storage;

fn rules() -> &'static Rules {
    Rules::embedded()
}
fn weapon(name: &str) -> Weapon {
    find(&rules().weapons, name).unwrap().into()
}
fn armor(name: &str) -> Armor {
    find(&rules().armors, name).unwrap().into()
}
fn build(class: &str, subclass: &str) -> Character {
    Character { class: class.into(), subclass: subclass.into(), experiences: vec![Experience::new("A"), Experience::new("B")], ..Character::default() }
}

#[test]
fn content_is_complete() {
    let r = rules();
    assert_eq!((r.classes.len(), r.subclasses.len(), r.cards.len()), (13, 26, 210));
    assert_eq!(r.classes.iter().filter(|c| c.source == "hf").count(), 4);
    for c in &r.classes {
        assert_eq!(r.subclasses.iter().filter(|s| s.class == c.name).count(), 2, "{}", c.name);
        for d in &c.domains {
            assert_eq!(r.cards.iter().filter(|k| k.domain == *d).count(), 21);
        }
        assert!(!c.features.is_empty() && c.questions.len() == 3 && c.connections.len() == 3);
        assert!(c.name == "Brawler" || find(&r.weapons, &c.suggested.primary).is_some());
        assert!(c.suggested.secondary.is_empty() || find(&r.weapons, &c.suggested.secondary).is_some());
        assert!(find(&r.armors, &c.suggested.armor).is_some());
        let mut t = c.suggested.trait_values();
        t.sort();
        assert_eq!(t, [-1, 0, 0, 1, 1, 2]);
    }
    for s in &r.subclasses {
        assert!(s.stages().iter().all(|(_, f)| !f.is_empty()), "{}", s.name);
    }
    assert!(r.weapons.iter().all(|w| Dice::parse(&w.damage).is_some()));
    assert!(r.beasts.iter().filter(|b| !b.attack.is_empty()).all(|b| Dice::parse(b.damage().unwrap()).is_some()));
}

#[test]
fn numbers_follow_equipment_and_heritage() {
    let r = rules();
    let mut g = Character { traits: [1, 2, -1, 0, 1, 0], armor: armor("Full Plate Armor"), secondary: weapon("Round Shield"), ..build("Guardian", "Stalwart") };
    let d = derive(r, &g);
    assert_eq!((d.evasion.value, d.traits[0].value, d.armor.value, d.hp.value), (7, 0, 5, 7));
    assert_eq!((d.major.value, d.severe.value, d.spellcast), (10, 19, None));
    assert_eq!([0, 9, 10, 19].map(|n| d.severity(n)), [0, 1, 2, 3]);
    g.ancestry = "Giant".into();
    assert_eq!(derive(r, &g).hp.value, 8);
    g.ancestry = "Galapa".into();
    assert_eq!(derive(r, &g).major.value, 11);
    g.armor = Armor::default();
    let d = derive(r, &g);
    assert_eq!((d.major.value, d.severe.value, d.armor.value), (3, 4, 1));
    g.cards = vec![Card::new("Bare Bones")];
    let d = derive(r, &g);
    assert_eq!((d.armor.value, d.major.value), (6, 12));
    g.cards[0].loadout = false;
    assert_eq!(derive(r, &g).armor.value, 1);

    let mut w = Character { subclass_stage: 2, hope: 2, ..build("Wizard", "School of War") };
    assert_eq!(derive(r, &w).evasion.value, 12);
    w.hope = 1;
    assert_eq!(derive(r, &w).evasion.value, 11);

    let mut b = build("Brawler", "Juggernaut");
    assert_eq!(derive(r, &b).evasion.value, 11);
    b.primary = weapon("Broadsword");
    assert_eq!((derive(r, &b).evasion.value, b.primary.attack), (10, 1));

    let mut t = Character { level: 7, cards: ["Splendor-Touched", "Bolt Beacon", "Mending Touch"].map(Card::new).to_vec(), ..build("Seraph", "Winged Sentinel") };
    let severe = derive(r, &t).severe.value;
    t.cards.push(Card::new("Reassurance"));
    assert_eq!(derive(r, &t).severe.value, severe + 3);

    let m = Character { ancestry: "Simiah".into(), ancestry2: "Human".into(), ..Character::default() };
    let from: Vec<_> = active_features(r, &m).into_iter().map(|(_, o)| o).collect();
    assert_eq!(from, ["Simiah", "Human"]);
}

/// The C++ version exported 520 random characters with every number it derived. This version must agree.
#[test]
fn agrees_with_the_cpp_version() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!("fixtures/cpp_parity.json")).unwrap();
    assert_eq!(cases.len(), 520);
    for case in cases {
        let c = Character::from_value(case["character"].clone()).unwrap();
        let d = derive(rules(), &c);
        let ours = serde_json::json!({
            "traits": d.traits.iter().map(|t| t.value).collect::<Vec<_>>(), "evasion": d.evasion.value, "armor": d.armor.value,
            "major": d.major.value, "severe": d.severe.value, "hp": d.hp.value, "stress": d.stress.value, "hope": d.hope.value,
            "proficiency": d.proficiency.value, "loadout": d.loadout.value, "spellcast": d.spellcast.map_or(-1, |t| t as i32), "combo": d.combo,
        });
        assert_eq!(ours, case["derived"], "{} {} level {}", c.name, c.subclass, c.level);
        // Nothing saved by the C++ version is lost.
        assert_eq!(serde_json::to_value(&c).unwrap(), case["character"]);
    }
}

#[test]
fn opens_a_character_saved_by_the_cpp_version() {
    let c = Character::from_json(include_str!("fixtures/cpp_maren_holt.json")).unwrap();
    assert_eq!((c.name.as_str(), c.class.as_str(), c.cards.len()), ("Maren Holt", "Warlock", 2));
    let d = derive(rules(), &c);
    assert_eq!((d.major.value, d.severe.value), (9, 15));
}

fn first_card(c: &Character, plan: &Plan, skip: usize) -> String {
    let r = rules();
    r.cards.iter().filter(|k| card_allowed(r, c, k, c.level + 1, 4, Some(plan))).nth(skip).unwrap().name.clone()
}
fn pick(tier: i32, kind: Advance, a: usize, b: usize) -> Pick {
    Pick { pair: [Some(a), Some(b)], ..Pick::new(tier, kind) }
}
fn plan(c: &Character, picks: Vec<Pick>, experience: &str) -> Plan {
    let mut p = Plan { picks, new_experience: experience.into(), ..Plan::default() };
    p.card = first_card(c, &p, 0);
    p
}

#[test]
fn levels_one_to_ten_and_back() {
    let r = rules();
    let mut g = Character { traits: [1, 2, -1, 0, 1, 0], cards: ["Bare Bones", "Get Back Up"].map(Card::new).to_vec(), ..build("Guardian", "Stalwart") };
    let before = g.clone();
    let level = |g: &mut Character, picks, exp: &str| {
        let p = plan(g, picks, exp);
        assert_eq!(validate(r, g, &p), Ok(()), "level {}", g.level + 1);
        apply(r, g, &p);
    };
    assert_eq!(validate(r, &g, &Plan::default()), Err("Choose two advancements."));
    assert!(check(&g, 2, 3, Advance::Subclass, &[]).is_err());
    level(&mut g, vec![pick(2, Advance::Traits, 0, 1), Pick::new(2, Advance::Hp)], "C");
    assert_eq!((g.level, g.traits[0], g.trait_marked[1], g.experiences.len()), (2, 2, true, 3));
    let d = derive(r, &g);
    assert_eq!((d.hp.value, d.proficiency.value), (8, 2));

    let bad = plan(&g, vec![pick(2, Advance::Traits, 0, 2), Pick::new(2, Advance::Evasion)], "");
    assert_eq!(validate(r, &g, &bad), Err("One of the chosen traits is already marked."));
    level(&mut g, vec![pick(2, Advance::Traits, 2, 3), Pick::new(2, Advance::Evasion)], "");
    assert!(check(&g, 4, 2, Advance::Evasion, &[]).is_err());
    level(&mut g, vec![pick(2, Advance::Experience, 0, 1), Pick::new(2, Advance::Stress)], "");
    assert_eq!(g.experiences[0].bonus, 3);

    let multi = Pick { class: "Witch".into(), domain: "dread".into(), sub: "Moon".into(), ..Pick::new(3, Advance::Multiclass) };
    let p = plan(&g, vec![multi.clone()], "D");
    let highest = r.cards.iter().filter(|k| k.domain == "dread" && card_allowed(r, &g, k, 5, 10, Some(&p))).map(|k| k.level).max();
    assert_eq!(highest, Some(3), "multiclass cards are limited to half your level");
    level(&mut g, vec![multi], "D");
    assert!(g.is("Witch") && !g.trait_marked[0]);
    let d = derive(r, &g);
    assert_eq!((d.proficiency.value, d.spellcast), (3, Some(INSTINCT)));
    assert!(check(&g, 6, 3, Advance::Subclass, &[]).is_err());
    assert!(check(&g, 8, 4, Advance::Multiclass, &[]).is_err());
    assert!(check(&g, 8, 4, Advance::Subclass, &[]).is_ok());

    level(&mut g, vec![Pick::new(3, Advance::Proficiency)], "");
    assert_eq!(derive(r, &g).proficiency.value, 4);
    level(&mut g, vec![Pick::new(3, Advance::Stress), Pick::new(2, Advance::Hp)], "");
    let mut p = plan(&g, vec![Pick::new(4, Advance::Subclass), Pick::new(4, Advance::Card)], "E");
    p.picks[1].card = p.card.clone();
    assert_eq!(validate(r, &g, &p), Err("The same card is chosen twice."));
    p.picks[1].card = first_card(&g, &p, 1);
    assert_eq!(validate(r, &g, &p), Ok(()));
    apply(r, &mut g, &p);
    assert_eq!(g.subclass_stage, 2);
    level(&mut g, vec![Pick::new(4, Advance::Hp), Pick::new(4, Advance::Hp)], "");
    level(&mut g, vec![Pick::new(4, Advance::Evasion), Pick::new(4, Advance::Stress)], "");
    assert_eq!((g.level, g.cards.len(), g.loadout_used()), (10, 12, 5));
    assert!(validate(r, &g, &Plan::default()).is_err());

    assert_eq!(Character::from_json(&g.to_json()).unwrap(), g);
    while !g.history.is_empty() { undo(&mut g); }
    assert_eq!(g, before);
}

#[test]
fn damaged_and_foreign_files_are_refused() {
    assert!(Character::from_json("{\"a\":1}").is_err());
    assert!(Character::from_json("{\"format\":\"sheetwright-char").is_err());
    assert!(Character::from_json("[]").is_err());
    assert_eq!(Character::from_json(r#"{"format":"sheetwright-character","level":99}"#).unwrap().level, 10);
}

#[test]
fn files_survive_a_round_trip_and_bad_ones_are_listed() {
    let dir = std::env::temp_dir().join(format!("sheetwright-{:x}", fastrand::u64(..)));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Character { name: "Æsa / Ørn: \"the Third\"".into(), ..build("Bard", "Wordsmith") };
    let path = storage::new_path(&dir, &mut c);
    storage::write(&path, &c.to_json()).unwrap();
    storage::write(&path, &c.to_json()).unwrap(); // replaces the existing file
    std::fs::write(dir.join("broken.json"), "{").unwrap();
    let (entries, unreadable) = storage::scan(&dir);
    assert_eq!((entries.len(), unreadable), (1, vec!["broken.json".to_owned()]));
    assert_eq!(storage::read(&entries[0].path).unwrap(), c);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no temporary files left");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dice() {
    for ok in ["d8+3", " 2d6 + d4 - 1", "D20", "5"] { assert!(Dice::parse(ok).is_some(), "{ok}"); }
    for bad in ["", "d", "d6 d6", "banana", "d0", "101d6", "d8+", "99999", "2d6é"] { assert!(Dice::parse(bad).is_none(), "{bad}"); }
    let d = Dice::parse("d8+3").unwrap();
    assert_eq!(d.scaled(2), "2d8+3");
    for _ in 0..5000 {
        assert!((5..=19).contains(&d.roll(2, false).total));
        assert!((21..=35).contains(&d.roll(2, true).total));
        let q = DualityRoll::new(1, -1);
        assert!((1..=12).contains(&q.hope) && (1..=12).contains(&q.fear) && (-6..=-1).contains(&q.advantage));
    }
}
