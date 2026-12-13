//! What the branch keeps between runs: findings, neighbour effects and records.
//!
//! One finding is enough to recognise an anomaly on a sealed file. All four close its file, and
//! later runs start out knowing how it takes every kind of work.

use crate::arrivals::NEIGHBOURS;
use crate::data::KINDS;
use crate::game::{Ending, Game, Side, DAYS, FINDINGS};

const VERSION: &str = "reach-branch 1";
/// Goes up when the rules change: a run saved under other rules can't be played back.
const RULES: &str = "1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub animations: bool,
    /// The briefing and the morning memos.
    pub story: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { animations: true, story: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    /// In KINDS order.
    pub found: Vec<[bool; FINDINGS]>,
    pub seen: Vec<bool>,
    pub runs: u32,
    pub wins: u32,
    pub best: u32,
    pub settings: Settings,
}

impl Default for Archive {
    fn default() -> Self {
        Archive { found: vec![[false; FINDINGS]; KINDS.len()], seen: vec![false; NEIGHBOURS.len()], runs: 0, wins: 0, best: 0, settings: Settings::default() }
    }
}

impl Archive {
    pub fn total() -> usize {
        KINDS.len() * FINDINGS
    }

    pub fn count(&self) -> usize {
        self.found.iter().flatten().filter(|f| **f).count()
    }

    fn of(&self, id: &str) -> [bool; FINDINGS] {
        KINDS.iter().position(|k| k.id == id).map(|i| self.found[i]).unwrap_or_default()
    }

    /// Enough to recognise it.
    pub fn met(&self, id: &str) -> bool {
        self.of(id).contains(&true)
    }

    /// Every finding is filed.
    pub fn closed(&self, id: &str) -> bool {
        !self.of(id).contains(&false)
    }

    /// Files whatever a run has learned so far. Returns whether anything was new.
    pub fn file(&mut self, g: &Game) -> bool {
        let before = self.clone();
        for c in &g.cells {
            if let Some(i) = KINDS.iter().position(|k| k.id == c.kind.id) {
                for n in 0..FINDINGS {
                    self.found[i][n] |= c.found[n];
                }
            }
        }
        for (a, b) in self.seen.iter_mut().zip(&g.seen) {
            *a |= *b;
        }
        *self != before
    }

    /// Records a finished run.
    pub fn finish(&mut self, g: &Game) {
        self.runs += 1;
        self.wins += (g.over == Some(Ending::Won)) as u32;
        self.best = self.best.max(g.score());
    }

    /// Gives a run what the archive already knows.
    pub fn brief(&self, g: &mut Game) {
        for (a, b) in g.seen.iter_mut().zip(&self.seen) {
            *a |= *b;
        }
        for c in &mut g.cells {
            if self.closed(c.kind.id) {
                c.known = [true; 5];
            }
        }
    }

    /// Plain text: a version line, the records, the neighbour effects, then one line per anomaly.
    pub fn save(&self) -> String {
        let pairs: Vec<String> = NEIGHBOURS.iter().zip(&self.seen).filter(|(_, s)| **s).map(|(n, _)| format!("{}>{}", n.from, n.to)).collect();
        let mut out = format!("{VERSION}\nruns {} {} {}\nnext {}\n", self.runs, self.wins, self.best, pairs.join(" "));
        out.push_str(&format!("options {}\n", bits(&[self.settings.animations, self.settings.story])));
        for (k, f) in KINDS.iter().zip(&self.found) {
            if f.contains(&true) {
                out.push_str(&format!("file {} {}\n", k.id, bits(f)));
            }
        }
        out
    }

    /// Reads a saved archive, skipping anything it doesn't understand.
    pub fn load(text: &str) -> Archive {
        let mut a = Archive::default();
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some(VERSION) {
            return a;
        }
        for line in lines {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["runs", r, w, b] => {
                    a.runs = r.parse().unwrap_or(0);
                    a.wins = w.parse().unwrap_or(0);
                    a.best = b.parse().unwrap_or(0);
                }
                ["options", o] => {
                    let mut on = o.chars().map(|c| c == '1');
                    a.settings = Settings { animations: on.next().unwrap_or(true), story: on.next().unwrap_or(true) };
                }
                ["next", pairs @ ..] => {
                    for p in pairs {
                        if let Some(i) = NEIGHBOURS.iter().position(|n| p.split_once('>') == Some((n.from, n.to))) {
                            a.seen[i] = true;
                        }
                    }
                }
                ["file", id, bits] => {
                    if let Some(i) = KINDS.iter().position(|k| k.id == *id) {
                        for (n, b) in bits.chars().take(FINDINGS).enumerate() {
                            a.found[i][n] = b == '1';
                        }
                    }
                }
                _ => {}
            }
        }
        a
    }
}

fn bits(b: &[bool]) -> String {
    b.iter().map(|x| if *x { '1' } else { '0' }).collect()
}

/// A run in progress, kept as its seed and the keys played so far. The game is deterministic, so
/// pressing them again leads back to the same place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedRun {
    pub seed: u64,
    pub side: Side,
    /// What the archive knew when the run started: it changes what the run starts with.
    found: String,
    seen: String,
    /// Where the run stands, to notice a replay that went somewhere else.
    pub check: String,
    pub keys: String,
}

impl SavedRun {
    pub fn new(seed: u64, side: Side, archive: &Archive) -> Self {
        let found: Vec<bool> = archive.found.iter().flatten().copied().collect();
        let check = Self::check(&Game::new(seed, side));
        SavedRun { seed, side, found: bits(&found), seen: bits(&archive.seen), check, keys: String::new() }
    }

    pub fn check(g: &Game) -> String {
        format!("{}.{}.{}.{}.{}.{}", g.day, g.shift as u8, g.funds, g.exposure, g.strikes, g.total_output + g.output)
    }

    /// The archive as it was when the run started.
    pub fn start_archive(&self) -> Archive {
        let mut a = Archive::default();
        for (i, b) in self.found.chars().take(Archive::total()).enumerate() {
            a.found[i / FINDINGS][i % FINDINGS] = b == '1';
        }
        for (s, b) in a.seen.iter_mut().zip(self.seen.chars()) {
            *s = b == '1';
        }
        a
    }

    pub fn describe(&self) -> String {
        let day = self.check.split('.').next().unwrap_or("1");
        format!("{}, day {day} of {DAYS}.", self.side.branch())
    }

    pub fn save(&self) -> String {
        let side = if self.side == Side::Bureau { "bureau" } else { "collector" };
        format!("run {RULES} {} {side} {} {} {} .{}\n", self.seed, self.found, self.seen, self.check, self.keys)
    }

    /// Finds the run in a save file, if there is one this version can play back.
    pub fn load(text: &str) -> Option<SavedRun> {
        let line = text.lines().find(|l| l.starts_with("run "))?;
        let words: Vec<&str> = line.split_whitespace().collect();
        let [_, RULES, seed, side, found, seen, check, keys] = words[..] else { return None };
        if found.len() != Archive::total() || seen.len() != NEIGHBOURS.len() {
            return None;
        }
        let side = match side {
            "bureau" => Side::Bureau,
            "collector" => Side::Collector,
            _ => return None,
        };
        Some(SavedRun { seed: seed.parse().ok()?, side, found: found.into(), seen: seen.into(), check: check.into(), keys: keys.strip_prefix('.')?.into() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Side;

    #[test]
    fn saves_and_loads() {
        let mut a = Archive { runs: 7, wins: 2, best: 640, ..Default::default() };
        a.found[3] = [true, false, true, false];
        a.found[5] = [true; FINDINGS];
        a.seen[4] = true;
        a.settings.story = false;
        assert_eq!(Archive::load(&a.save()), a);
        assert_eq!(a.count(), 6);
    }

    #[test]
    fn survives_a_damaged_file() {
        assert_eq!(Archive::load(""), Archive::default());
        assert_eq!(Archive::load("something else\nruns 1 1 1"), Archive::default());
        let a = Archive::load("reach-branch 1\nruns x 1\nfile 9999 1111\nfile 3947\nnext 1>2 ???\nfile 3947 1x1\nruns 3 1 90\r\n");
        assert_eq!((a.runs, a.wins, a.best, a.count()), (3, 1, 90, 2));
    }

    #[test]
    fn a_closed_file_helps_the_next_run() {
        let mut g = Game::new(9, Side::Bureau);
        g.cells[0].found = [true; FINDINGS];
        g.cells[1].found[0] = true;
        let mut a = Archive::default();
        assert!(a.file(&g));
        assert!(!a.file(&g)); // nothing new the second time
        let (x, y, z) = (g.cells[0].kind.id, g.cells[1].kind.id, g.cells[2].kind.id);
        assert!(a.closed(x) && a.met(y) && !a.closed(y) && !a.met(z));
        let mut again = Game::new(9, Side::Bureau);
        a.brief(&mut again);
        assert_eq!(again.cells[0].known, [true; 5]);
        assert_eq!(again.cells[1].known, [false; 5]);
    }
}
