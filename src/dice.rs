//! Duality rolls and damage expressions such as "d8+3" or "2d6 + d4 + 1".

#[derive(Clone, Copy, Debug, Default)]
pub struct DualityRoll {
    pub hope: i32,
    pub fear: i32,
    /// The advantage d6, negative for disadvantage, 0 for neither.
    pub advantage: i32,
    pub modifier: i32,
}
impl DualityRoll {
    /// `advantage` is 1, 0 or -1.
    pub fn new(modifier: i32, advantage: i32) -> Self {
        Self { hope: die(12), fear: die(12), advantage: if advantage == 0 { 0 } else { advantage.signum() * die(6) }, modifier }
    }
    pub fn critical(&self) -> bool {
        self.hope == self.fear
    }
    pub fn with_hope(&self) -> bool {
        self.hope > self.fear
    }
    pub fn total(&self) -> i32 {
        self.hope + self.fear + self.advantage + self.modifier
    }
}

pub fn die(sides: i32) -> i32 {
    fastrand::i32(1..=sides.max(1))
}

/// `count` dice with `sides` sides, or the flat number `count` when `sides` is 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Term {
    pub count: i32,
    pub sides: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dice(pub Vec<Term>);

pub struct Outcome {
    pub total: i32,
    pub detail: String,
}

impl Dice {
    pub fn parse(text: &str) -> Option<Self> {
        let compact: String = text.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
        // Spaces are only allowed around signs, so "d6 d6" is refused.
        let compact = compact.replace(" + ", "+").replace(" - ", "-").replace("+ ", "+").replace("- ", "-").replace(" +", "+").replace(" -", "-");
        let mut terms = Vec::new();
        let mut rest = compact.as_str();
        let mut sign = 1;
        loop {
            let end = rest.find(['+', '-']).unwrap_or(rest.len());
            let part = &rest[..end];
            let number = |s: &str| (s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i32>().ok()).flatten();
            terms.push(match part.split_once('d') {
                Some((count, sides)) => {
                    let count = if count.is_empty() { 1 } else { number(count)? };
                    let sides = number(sides)?;
                    if !(1..=100).contains(&count) || !(1..=1000).contains(&sides) { return None; }
                    Term { count: sign * count, sides }
                }
                None => Term { count: sign * number(part)?, sides: 0 },
            });
            if end == rest.len() { return Some(Self(terms)); }
            sign = if rest.as_bytes()[end] == b'-' { -1 } else { 1 };
            rest = &rest[end + 1..];
        }
    }

    /// Weapon damage rolls each die once per Proficiency. A critical adds the highest possible dice result.
    pub fn roll(&self, proficiency: i32, critical: bool) -> Outcome {
        let (mut total, mut detail) = (0, String::new());
        for t in &self.0 {
            if !detail.is_empty() { detail += if t.count < 0 { " - " } else { " + " }; } else if t.count < 0 { detail += "-"; }
            if t.sides == 0 {
                total += t.count;
                detail += &t.count.abs().to_string();
                continue;
            }
            let (n, sign) = (t.count.abs() * proficiency, t.count.signum());
            let rolls: Vec<i32> = (0..n).map(|_| die(t.sides)).collect();
            total += sign * rolls.iter().sum::<i32>();
            detail += &format!("{n}d{} ({})", t.sides, join(&rolls));
            if critical {
                total += sign * n * t.sides;
                detail += &format!(" + {} critical", n * t.sides);
            }
        }
        Outcome { total: total.max(0), detail }
    }

    /// The expression with its dice multiplied by Proficiency, e.g. "2d8+3".
    pub fn scaled(&self, proficiency: i32) -> String {
        let mut s = String::new();
        for t in &self.0 {
            if t.count < 0 { s += "-"; } else if !s.is_empty() { s += "+"; }
            if t.sides == 0 { s += &t.count.abs().to_string(); } else { s += &format!("{}d{}", t.count.abs() * proficiency, t.sides); }
        }
        s
    }
}

pub fn join(rolls: &[i32]) -> String {
    rolls.iter().map(i32::to_string).collect::<Vec<_>>().join(", ")
}
