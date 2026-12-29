# Sheetwright

An offline character sheet for Daggerheart on Windows 10 and 11, written in Rust. It covers all 13 classes from the Core Set
and the Hope & Fear expansion, their 26 subclasses, all 210 domain cards, ancestries, communities, transformations,
equipment, Beastforms and martial stances.

`sheetwright.exe` is one self-contained file. It needs no installer and no internet connection. It draws with OpenGL, which
every normal Windows graphics driver provides.

## Where characters are kept

One JSON file per character in `Documents\Sheetwright`, saved automatically. Copy that folder to back up or move them.
Characters made with version 1 (the C++ version) open unchanged. Deleted characters go to the Recycle Bin.

## Handy to know

- Click a trait or a weapon's Attack button to load the dice, then Roll. Hope, Stress and criticals are applied for you.
- Hover any number to see where it comes from. Right-click it to correct it for homebrew or unusual items.
- Ctrl+Z undoes changes. Ctrl with + or - zooms, Ctrl+0 resets it.
- "Undo level" on the Advancement tab reverses a whole level-up.

## Card trackers

104 domain cards have trackers. They show on the card and, for your loadout, under "Card trackers" on the main sheet.

- **Limited uses** show as ready or used, and come back with the right rest or scene.
- **Tokens** fill to the right number, and roll the card's dice when you spend them.
- **Active effects** such as Frenzy, Full Surge and Tava's Armor change your numbers while they are on.
- **Growing dice** (Wild Surge, Zone of Protection), **countdowns** (Mass Disguise) and **notes** for who a spell is on.

The Rest button ends a scene, takes a rest or starts a session, and resets whatever that should reset.

Trackers are data in `data/card_trackers.json`. A test compares them with the rules text, so a card can't be forgotten.

## Building

Install Rust from https://rustup.rs (with the Visual Studio C++ build tools it asks for), then:

    cargo build --release
    cargo test

The program ends up in `target\release\sheetwright.exe`. The first build downloads the libraries listed in `Cargo.lock`;
run `cargo vendor` once if you want to build without a connection afterwards.

## Source layout

| Path | What it does |
| --- | --- |
| `src/rules.rs` | Loads the embedded game content |
| `src/character.rs` | The saved character |
| `src/stats.rs` | Every derived number and where it comes from |
| `src/level.rs` | Level-up rules, applying and undoing |
| `src/trackers.rs` | Card trackers: uses, tokens, effects, dice |
| `src/dice.rs`, `src/storage.rs` | Dice, and character files |
| `src/app.rs` | The running program: saving, undo, rolls |
| `src/ui/` | Theme, widgets and one file per screen |
| `src/main.rs` | The Windows window, file dialogs and Recycle Bin |
| `tests/` | Rules, trackers, interface, and a comparison with version 1 |

## Licences and sharing

This product includes materials from the Daggerheart System Reference Document 2.0, © Critical Role, LLC, under the terms
of the Darrington Press Community Gaming (DPCGL) License. More information: https://darringtonpress.com/license.
The text was reformatted and stat bonuses were encoded as data; the source is https://github.com/Foundryborne/daggerheart.

This is an unofficial tool. The DPCGL lists the formats in which SRD content may be shared publicly, and software other
than approved virtual tabletops is not among them. Playing privately with friends is not "sharing" under the licence, but
get written permission from Darrington Press before publishing this program with its rules content.

egui and the other Rust libraries: MIT or Apache-2.0. Grenze and Source Sans 3: SIL Open Font License 1.1, in `assets/fonts`.
