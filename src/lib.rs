//! Sheetwright: an offline Daggerheart character sheet.
//!
//! `rules`, `character`, `stats`, `level`, `trackers` and `dice` know nothing about the screen.
//! `app` holds the running program and `ui` draws it.
pub mod app;
pub mod character;
pub mod dice;
pub mod level;
pub mod rules;
pub mod stats;
pub mod storage;
pub mod trackers;
pub mod ui;
