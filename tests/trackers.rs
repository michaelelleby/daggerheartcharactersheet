//! Card trackers: every card that needs one has it, and they end, refresh and count correctly.
use sheetwright::character::{Card, Character};
use sheetwright::rules::Rules;
use sheetwright::stats::derive;
use sheetwright::trackers::{Moment, Period, TrackerDef, capacity, pass, roll_dice_on_cards};

fn rules() -> &'static Rules {
    Rules::embedded()
}
fn wizard(cards: &[&str]) -> Character {
    Character {
        class: "Wizard".into(), subclass: "School of Knowledge".into(), level: 5, traits: [1, 0, 0, 2, 1, 3],
        cards: cards.iter().map(|n| Card::new(n)).collect(), ..Character::default()
    }
}
fn go(c: &mut Character, m: Moment) -> Vec<String> {
    let d = derive(rules(), c);
    pass(rules(), c, &d, m)
}

/// Reads the rules text itself, so a card can't be forgotten.
#[test]
fn every_card_with_a_limit_or_tokens_has_a_tracker() {
    for card in &rules().cards {
        let text = card.text.replace(['\x02', '\x03'], "").to_lowercase();
        // Invigoration only mentions other features' limits.
        if card.name != "Invigoration" {
            for (phrase, period) in [("once per long rest", Period::Long), ("once per rest", Period::Rest), ("once per scene", Period::Scene)] {
                let uses = card.trackers.iter().filter(|t| matches!(t, TrackerDef::Use { per, .. } if *per == period)).count();
                let extra = usize::from(card.name == "Rune Ward" && period == Period::Rest); // recharges on a rest without saying "once per"
                assert_eq!(text.matches(phrase).count() + extra, uses, "{}: {phrase}", card.name);
            }
        }
        if text.contains("token") {
            assert!(card.trackers.iter().any(|t| matches!(t, TrackerDef::Tokens { .. })), "{} has no token tracker", card.name);
        }
        if text.contains("place a d") { assert!(!card.trackers.is_empty(), "{}", card.name); }
        // Values are stored by name, so names can't repeat on one card.
        let mut names: Vec<_> = card.trackers.iter().filter_map(|t| match t {
            TrackerDef::Use { name, .. } | TrackerDef::Active { name, .. } | TrackerDef::Die { name, .. } | TrackerDef::Count { name, .. } | TrackerDef::Countdown { name, .. } => Some(name),
            _ => None,
        }).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(n, names.len(), "{}", card.name);
    }
}

#[test]
fn uses_come_back_with_the_right_rest() {
    let mut c = wizard(&["Manifest Wall", "Teleport", "Darkfire"]);
    let spend = |c: &mut Character| for k in &mut c.cards { k.set_mark("Uses", 1); };
    let used = |c: &Character| c.cards.iter().map(|k| k.mark("Uses")).collect::<Vec<_>>();
    spend(&mut c);
    assert_eq!(go(&mut c, Moment::SceneEnd), ["Darkfire"]);
    assert_eq!(used(&c), [1, 1, 0]);
    spend(&mut c);
    go(&mut c, Moment::ShortRest);
    assert_eq!(used(&c), [0, 1, 0]);
    spend(&mut c);
    go(&mut c, Moment::SessionStart);
    assert_eq!(used(&c), [1, 1, 0], "a new session is not a rest");
    go(&mut c, Moment::LongRest);
    assert_eq!(used(&c), [0, 0, 0]);
    // Cards in the vault refresh too.
    c.cards[1].loadout = false;
    c.cards[1].set_mark("Uses", 1);
    go(&mut c, Moment::LongRest);
    assert_eq!(used(&c), [0, 0, 0]);
}

#[test]
fn tokens_fill_and_clear() {
    let mut c = wizard(&["Unleash Chaos", "Strategic Approach", "Restoration", "Thorn Skin", "Spellcharge"]);
    let tokens = |c: &Character| c.cards.iter().map(|k| k.tokens).collect::<Vec<_>>();
    go(&mut c, Moment::SessionStart);
    assert_eq!(tokens(&c), [3, 0, 0, 0, 0], "Unleash Chaos fills with the Spellcast trait");
    c.cards[3].tokens = 2;
    c.cards[4].tokens = 1;
    go(&mut c, Moment::ShortRest);
    assert_eq!(tokens(&c), [3, 0, 0, 0, 1], "Thorn Skin clears on a rest, Spellcharge keeps its tokens");
    go(&mut c, Moment::LongRest);
    assert_eq!(tokens(&c), [3, 3, 3, 0, 1]);
    c.cards[2].loadout = false;
    c.cards[2].tokens = 0;
    go(&mut c, Moment::LongRest);
    assert_eq!(c.cards[2].tokens, 0, "cards in the vault aren't filled");
    // "Minimum 1" and negative traits.
    c.traits[0] = -1;
    let d = derive(rules(), &c);
    let TrackerDef::Tokens { from, min, .. } = &rules().card("Flight").unwrap().trackers[0] else { panic!() };
    assert_eq!(capacity(rules(), &c, &d, *from, *min), Some(1));
}

#[test]
fn active_effects_change_the_sheet() {
    let r = rules();
    let mut c = wizard(&["Frenzy", "Full Surge", "Deadly Focus", "Overwhelming Aura", "Vitality", "Ferocity"]);
    let base = derive(r, &c);
    let set = |c: &mut Character, i: usize, name: &str, v: i32| c.cards[i].set_mark(name, v);
    set(&mut c, 0, "Frenzied", 1);
    let d = derive(r, &c);
    assert_eq!((d.severe.value, d.damage.value, d.armor_blocked), (base.severe.value + 8, 10, true));
    set(&mut c, 2, "Focused", 1);
    assert_eq!(derive(r, &c).proficiency.value, base.proficiency.value + 1);
    set(&mut c, 5, "Evasion bonus", 2);
    assert_eq!(derive(r, &c).evasion.value, base.evasion.value + 2);
    set(&mut c, 3, "Aura", 1);
    assert_eq!(derive(r, &c).traits[4].value, 3, "Presence equals the Spellcast trait");
    set(&mut c, 1, "Surging", 1);
    let d = derive(r, &c);
    assert_eq!(d.traits.each_ref().map(|t| t.value), [3, 2, 2, 4, 5, 5]);
    go(&mut c, Moment::SceneEnd);
    let d = derive(r, &c);
    assert_eq!((d.severe.value, d.evasion.value, d.traits[0].value), (base.severe.value, base.evasion.value, 3));
    go(&mut c, Moment::ShortRest);
    assert_eq!(derive(r, &c).traits[0].value, 1);
    assert_eq!(derive(r, &c).traits[4].value, 3, "the aura lasts until a long rest");
    go(&mut c, Moment::LongRest);
    assert_eq!(derive(r, &c).traits[4].value, 1);
    // Effects need the card in the loadout, but Vitality works from the vault for good.
    set(&mut c, 0, "Frenzied", 1);
    set(&mut c, 4, "Stress slot", 1);
    set(&mut c, 4, "+2 thresholds", 1);
    c.cards[0].loadout = false;
    c.cards[4].loadout = false;
    go(&mut c, Moment::LongRest);
    let d = derive(r, &c);
    assert_eq!((d.stress.value, d.severe.value, d.hp.value), (base.stress.value + 1, base.severe.value + 2, base.hp.value));
}

#[test]
fn wild_surge_grows_and_drops() {
    let mut c = wizard(&["Wild Surge"]);
    assert_eq!(roll_dice_on_cards(rules(), &mut c, 6).0, 0);
    c.cards[0].set_mark("Wild Surge Die", 1);
    let added: Vec<i32> = (0..7).map(|_| roll_dice_on_cards(rules(), &mut c, 6).0).collect();
    assert_eq!(added, [1, 2, 3, 4, 5, 6, 0]);
    assert_eq!((c.cards[0].mark("Wild Surge Die"), c.stress_marked), (0, 1));
}

#[test]
fn homebrew_cards_can_be_limited_and_marks_are_saved() {
    let mut c = wizard(&[]);
    c.cards.push(Card { text: "Mine".into(), limit: "long".into(), tokens: 4, ..Card::new("Homebrew Thing") });
    c.cards[0].set_mark("Uses", 1);
    c.cards[0].notes.insert("Target".into(), "Ogre".into());
    let mut c = Character::from_json(&c.to_json()).unwrap();
    assert_eq!(c.cards[0].notes["Target"], "Ogre");
    go(&mut c, Moment::ShortRest);
    assert_eq!((c.cards[0].mark("Uses"), c.cards[0].tokens), (1, 4));
    go(&mut c, Moment::LongRest);
    assert_eq!((c.cards[0].mark("Uses"), c.cards[0].tokens), (0, 4));
}
