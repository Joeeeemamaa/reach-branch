//! The rules: a branch, its cells and staff, three shifts a day for ten days.

use crate::data::{self, Contain, Harm, Kind, React, Special, Trait, Work, KINDS, TRAITS, WORKS};
use crate::rng::Rng;

pub const DAYS: u8 = 10;
pub const EXPOSURE_MAX: u8 = 10;
pub const STRIKES_MAX: u8 = 3;
pub const STAT_MAX: u8 = 5;
pub const HIRE_COST: i32 = 12;
pub const TREAT_COST: i32 = 6;
pub const REINFORCE_COST: i32 = 8;
/// Research needed to reveal a reaction, another, then the containment rule.
pub const RESEARCH_STEPS: [u8; 3] = [3, 6, 10];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// B.A.C. branch director: contain, research, keep it quiet. Paid in Data.
    Bureau,
    /// A collector company's site lead: harvest anomalies for "energy".
    Collector,
}

impl Side {
    pub fn branch(self) -> &'static str {
        match self {
            Side::Bureau => "B.A.C. Sable Annex",
            Side::Collector => "Skarn Works Site 9",
        }
    }
    pub fn output(self) -> &'static str {
        match self {
            Side::Bureau => "Data",
            Side::Collector => "Energy",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Morning,
    Afternoon,
    Night,
}

impl Shift {
    pub fn name(self) -> &'static str {
        match self {
            Shift::Morning => "MORNING",
            Shift::Afternoon => "AFTERNOON",
            Shift::Night => "NIGHT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Info,
    Good,
    Bad,
    Event,
}

#[derive(Clone, Debug)]
pub struct Staff {
    pub name: String,
    pub trait_: Trait,
    pub body: u8,
    pub body_max: u8,
    pub mind: u8,
    pub mind_max: u8,
    /// Cell index and work for the coming shift; None = rest.
    pub assign: Option<(usize, Work)>,
    /// Skips the next shift (lost hours).
    pub lost_next: bool,
    /// Kept alive by a mender.
    pub host: bool,
    /// Anomaly ids this person has already answered (The Wrong Number).
    pub answered: Vec<&'static str>,
    pub gone: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub kind: &'static Kind,
    pub unrest: u8,
    pub research: u8,
    /// Which reactions the branch has learned, in WORKS order.
    pub known: [bool; 5],
    pub rule_known: bool,
    /// Got good work today (otherwise unrest drifts up overnight).
    pub tended: bool,
    pub breaches: u8,
}

impl Cell {
    pub fn new(kind: &'static Kind) -> Self {
        Cell { kind, unrest: 0, research: 0, known: [false; 5], rule_known: false, tended: false, breaches: 0 }
    }
    pub fn limit(&self) -> u8 {
        self.kind.contain.limit()
    }
}

/// What happened in a room during the last shift (for the animation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Good,
    Neutral,
    Bad,
    Breach,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    Won,
    Exposed,
    Defunded,
    Empty,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub seed: u64,
    pub side: Side,
    pub day: u8,
    pub shift: Shift,
    pub cells: Vec<Cell>,
    pub staff: Vec<Staff>,
    /// Data (Bureau) or Energy (Collector) produced today.
    pub output: u32,
    pub total_output: u32,
    pub funds: i32,
    pub exposure: u8,
    pub strikes: u8,
    pub log: Vec<(String, Tone)>,
    pub pool: Vec<&'static str>,
    pub over: Option<Ending>,
    pub rng: Rng,
    /// Room outcomes from the last shift, in order.
    pub events: Vec<(usize, Outcome)>,
}

impl Game {
    pub fn new(seed: u64, side: Side) -> Self {
        let mut rng = Rng::new(seed);
        // Start with two calm anomalies and one serious one; the rest arrive over the run.
        let mut low: Vec<&'static str> = KINDS.iter().filter(|k| k.threat <= 2).map(|k| k.id).collect();
        let mut mid: Vec<&'static str> = KINDS.iter().filter(|k| k.threat == 3).map(|k| k.id).collect();
        let high: Vec<&'static str> = KINDS.iter().filter(|k| k.threat >= 4).map(|k| k.id).collect();
        shuffle(&mut low, &mut rng);
        shuffle(&mut mid, &mut rng);
        let start = vec![low.pop().unwrap(), low.pop().unwrap(), mid.pop().unwrap()];
        let mut pool: Vec<&'static str> = Vec::new();
        pool.extend(high);
        pool.extend(mid);
        pool.extend(low); // popped from the end: low first, then mid, then high
        let cells = start.iter().map(|id| Cell::new(data::kind(id))).collect();
        let mut g = Game {
            seed, side, day: 1, shift: Shift::Morning, cells, staff: Vec::new(), output: 0, total_output: 0,
            funds: 20, exposure: 0, strikes: 0, log: Vec::new(), pool, over: None, rng, events: Vec::new(),
        };
        for _ in 0..4 {
            g.add_staff();
        }
        g.say(format!("Day 1. You take over {}. Three cells are occupied.", side.branch()), Tone::Event);
        g.say(format!("Meet {} {} by the end of each day. Learn each anomaly before it learns you.", g.quota(), side.output()), Tone::Info);
        g
    }

    pub fn quota(&self) -> u32 {
        let d = self.day as u32;
        match self.side {
            Side::Bureau => 4 + d * 2,
            Side::Collector => 5 + d * 3,
        }
    }

    pub fn say(&mut self, text: impl Into<String>, tone: Tone) {
        self.log.push((text.into(), tone));
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    pub fn active_staff(&self) -> impl Iterator<Item = (usize, &Staff)> {
        self.staff.iter().enumerate().filter(|(_, s)| s.gone.is_none())
    }

    fn add_staff(&mut self) {
        // First names stay unique among living staff, so the map's short labels are unambiguous.
        let taken: Vec<&str> = self.active_staff().map(|(_, s)| s.name.split(' ').next().unwrap_or("")).collect();
        let free: Vec<&str> = data::FIRST_NAMES.iter().copied().filter(|n| !taken.contains(n)).collect();
        let first = if free.is_empty() { *self.rng.pick(data::FIRST_NAMES) } else { *self.rng.pick(&free) };
        let name = format!("{} {}", first, self.rng.pick(data::LAST_NAMES));
        let trait_ = *self.rng.pick(&TRAITS);
        let body = 3 + self.rng.below(3) as u8;
        let mind = 3 + self.rng.below(3) as u8;
        self.staff.push(Staff {
            name, trait_, body, body_max: body, mind, mind_max: mind, assign: None, lost_next: false, host: false,
            answered: Vec::new(), gone: None,
        });
    }

    /// Set what a staff member does next shift. Returns an error message when it isn't allowed.
    pub fn assign(&mut self, staff: usize, job: Option<(usize, Work)>) -> Result<(), &'static str> {
        if let Some((c, w)) = job {
            if c >= self.cells.len() {
                return Err("No such cell.");
            }
            if w == Work::Extract && self.side == Side::Bureau {
                return Err("The Bureau doesn't harvest anomalies.");
            }
        }
        let s = self.staff.get_mut(staff).ok_or("No such staff member.")?;
        if s.gone.is_some() {
            return Err("They're gone.");
        }
        s.assign = job;
        Ok(())
    }

    fn reaction(&self, cell: &Cell, w: Work) -> React {
        let r = cell.kind.react[w.index()];
        if r == React::Neutral && cell.kind.nocturnal && self.shift == Shift::Night { React::Bad } else { r }
    }

    /// Plays the current shift with everyone's assignments.
    pub fn run_shift(&mut self) {
        if self.over.is_some() {
            return;
        }
        self.events.clear();
        self.say(format!("── Day {} · {} shift ──", self.day, self.shift.name()), Tone::Info);
        let mut worked: Vec<usize> = Vec::new();
        for si in 0..self.staff.len() {
            if self.staff[si].gone.is_some() {
                continue;
            }
            if self.staff[si].lost_next {
                self.staff[si].lost_next = false;
                let n = self.staff[si].name.clone();
                self.say(format!("{n} can't account for these hours."), Tone::Bad);
                continue;
            }
            match self.staff[si].assign {
                None => {
                    let s = &mut self.staff[si];
                    s.body = (s.body + 1).min(s.body_max);
                    s.mind = (s.mind + 1).min(s.mind_max);
                }
                Some((ci, w)) => {
                    worked.push(ci);
                    self.work(si, ci, w);
                }
            }
        }
        if self.shift == Shift::Night {
            for ci in 0..self.cells.len() {
                if self.cells[ci].kind.special == Special::Flicker && self.rng.chance(40) {
                    self.cells[ci].unrest += 1;
                    self.say(format!("The power flickers. {} is one step closer.", self.cells[ci].kind.name), Tone::Bad);
                }
            }
        }
        for ci in 0..self.cells.len() {
            if self.cells[ci].unrest >= self.cells[ci].limit() {
                self.breach(ci);
            }
        }
        self.check_over();
        if self.over.is_some() {
            return;
        }
        self.shift = match self.shift {
            Shift::Morning => Shift::Afternoon,
            Shift::Afternoon => Shift::Night,
            Shift::Night => {
                self.end_day();
                Shift::Morning
            }
        };
    }

    fn work(&mut self, si: usize, ci: usize, w: Work) {
        let kind = self.cells[ci].kind;
        let name = self.staff[si].name.clone();
        let mut r = self.reaction(&self.cells[ci], w);
        self.cells[ci].known[w.index()] = true;

        if w == Work::Talk && kind.special == Special::NoSecondCall {
            if self.staff[si].answered.contains(&kind.id) {
                self.say(format!("{name} answers {} a second time. The line goes quiet, and so does {name}.", kind.name), Tone::Bad);
                self.lose(si, "answered twice");
                return;
            }
            self.staff[si].answered.push(kind.id);
        }

        if r == React::Refuse {
            let s = &self.staff[si];
            let nerve = s.mind as i32 + if s.trait_ == Trait::Steady { 1 } else { 0 } - if self.shift == Shift::Night { 1 } else { 0 };
            if nerve >= 4 {
                self.say(format!("{name} refuses {} clearly, out loud. It withdraws.", kind.name), Tone::Good);
                r = React::Good;
            } else if kind.id == "2301" {
                self.say(format!("{name} hesitates. Silence counts as yes. Two cups on the table, one empty."), Tone::Bad);
                self.cells[ci].unrest += 1;
                self.lose(si, "accepted the drink");
                return;
            } else {
                let s = &mut self.staff[si];
                s.mind_max = s.mind_max.saturating_sub(2).max(1);
                s.mind = s.mind.min(s.mind_max);
                self.say(format!("{name} doesn't refuse. Their reflection looks better now. They don't look quite like themselves."), Tone::Bad);
                r = React::Bad;
            }
        }

        // Research: everyone learns something, observers most.
        let t = self.staff[si].trait_;
        let mut gain = 1;
        if w == Work::Observe {
            gain += 1;
            if t == Trait::Curious {
                gain += 2;
            }
        }
        if t == Trait::Careful {
            gain += 1;
        }

        if w == Work::Extract {
            let energy = 2 + kind.threat as u32 + if r == React::Good { 2 } else { 0 };
            self.output += energy;
            self.cells[ci].unrest += if r == React::Good { 1 } else { 2 };
            self.say(format!("{name} extracts {energy} energy from {}.", kind.name), Tone::Info);
            if kind.special == Special::Aging {
                let s = &mut self.staff[si];
                s.body_max = s.body_max.saturating_sub(1).max(1);
                s.body = s.body.min(s.body_max);
                self.say(format!("{name} has more grey hair than this morning."), Tone::Bad);
            }
            if r == React::Bad {
                let amount = 1 + kind.threat / 2;
                self.hurt(si, ci, amount, kind.harm);
            }
        } else {
            match r {
                React::Good => {
                    self.cells[ci].unrest = self.cells[ci].unrest.saturating_sub(1);
                    self.cells[ci].tended = true;
                    if self.side == Side::Bureau {
                        self.output += 1 + kind.threat as u32;
                    }
                    self.say(format!("{name}: {} on {} went well.", w.name(), kind.name), Tone::Good);
                }
                React::Neutral => {
                    if self.side == Side::Bureau {
                        self.output += 1;
                    }
                    self.say(format!("{name}: {} on {}. Nothing happens.", w.name(), kind.name), Tone::Info);
                }
                React::Bad | React::Refuse => {
                    self.cells[ci].unrest += 2;
                    let mut amount = 1 + kind.threat / 2;
                    if w == Work::Talk && t == Trait::Curious {
                        amount += 1;
                    }
                    self.say(format!("{name}: {} on {} went wrong.", w.name(), kind.name), Tone::Bad);
                    if kind.special == Special::LostHours {
                        self.staff[si].lost_next = true;
                    }
                    self.hurt(si, ci, amount, kind.harm);
                }
            }
        }
        self.events.push((ci, match r {
            React::Good => Outcome::Good,
            React::Neutral => Outcome::Neutral,
            _ => Outcome::Bad,
        }));
        self.research(ci, gain);
    }

    fn research(&mut self, ci: usize, gain: u8) {
        let before = self.cells[ci].research;
        let after = before.saturating_add(gain);
        self.cells[ci].research = after;
        for (n, step) in RESEARCH_STEPS.iter().enumerate() {
            if before < *step && after >= *step {
                let cell = &mut self.cells[ci];
                if n == RESEARCH_STEPS.len() - 1 {
                    cell.rule_known = true;
                    cell.known = [true; 5];
                    let msg = format!("Research complete on {}: \"{}\"", cell.kind.name, cell.kind.rule);
                    self.say(msg, Tone::Event);
                } else if let Some(i) = cell.known.iter().position(|k| !k) {
                    cell.known[i] = true;
                    let msg = format!("Notes on {}: {} would be {}.", cell.kind.name, WORKS[i].name(), react_word(cell.kind.react[i]));
                    self.say(msg, Tone::Event);
                }
            }
        }
    }

    fn hurt(&mut self, si: usize, ci: usize, amount: u8, harm: Harm) {
        let s = &mut self.staff[si];
        let amount = if s.trait_ == Trait::Tough { amount.saturating_sub(1) } else { amount };
        if amount == 0 {
            return;
        }
        match harm {
            Harm::Body => s.body = s.body.saturating_sub(amount),
            Harm::Mind => s.mind = s.mind.saturating_sub(amount),
        }
        let name = s.name.clone();
        if s.body == 0 {
            if self.cells.get(ci).map(|c| c.kind.special) == Some(Special::Host) && !s.host {
                s.host = true;
                s.body = 1;
                self.say(format!("{name} should be dead. Something in the wound keeps them going."), Tone::Bad);
            } else {
                self.say(format!("{name} is dead."), Tone::Bad);
                self.lose(si, "died on shift");
            }
        } else if s.mind == 0 {
            self.say(format!("{name} breaks down and leaves the branch."), Tone::Bad);
            self.lose(si, "broke down");
        }
    }

    fn lose(&mut self, si: usize, why: &str) {
        if self.staff[si].gone.is_some() {
            return;
        }
        self.staff[si].gone = Some(why.to_string());
        self.staff[si].assign = None;
        self.exposure = (self.exposure + 1).min(EXPOSURE_MAX);
        for ci in 0..self.cells.len() {
            if self.cells[ci].kind.special == Special::Roster {
                self.cells[ci].unrest += 2;
                let msg = format!("There's a gap in the roster. {} stirs.", self.cells[ci].kind.name);
                self.say(msg, Tone::Bad);
            }
        }
    }

    fn breach(&mut self, ci: usize) {
        let kind = self.cells[ci].kind;
        self.say(format!("BREACH · {}: {}", kind.name, kind.breach), Tone::Bad);
        self.cells[ci].breaches += 1;
        self.events.push((ci, Outcome::Breach));
        self.cells[ci].unrest = self.cells[ci].limit() / 2;
        self.exposure = (self.exposure + kind.threat.max(1)).min(EXPOSURE_MAX);
        let on_site: Vec<usize> = self.active_staff().filter(|(_, s)| s.assign.map(|a| a.0) == Some(ci)).map(|(i, _)| i).collect();
        for si in on_site {
            self.hurt(si, ci, 2, kind.harm);
        }
        let others: Vec<usize> = self.active_staff().map(|(i, _)| i).collect();
        if !others.is_empty() {
            let si = *self.rng.pick(&others);
            self.hurt(si, ci, 1, Harm::Mind);
        }
        if self.cells.len() > 1 {
            let mut other = self.rng.below(self.cells.len() as u32) as usize;
            if other == ci {
                other = (other + 1) % self.cells.len();
            }
            self.cells[other].unrest += 1;
        }
    }

    fn end_day(&mut self) {
        for ci in 0..self.cells.len() {
            let c = &mut self.cells[ci];
            if !c.tended && c.kind.special != Special::Gentle {
                c.unrest += 1;
            }
            c.tended = false;
            if c.unrest >= c.limit() {
                self.say(format!("Overnight, nobody was watching {}.", self.cells[ci].kind.name), Tone::Bad);
                self.breach(ci);
            }
        }
        let quota = self.quota();
        let out = self.output;
        self.total_output += out;
        if out >= quota {
            let pay = 10 + (out - quota) as i32;
            self.funds += pay;
            self.say(format!("End of day {}: {out}/{quota} {}. The {} sends {pay} funds.", self.day, self.side.output(), patron(self.side)), Tone::Good);
        } else {
            self.strikes += 1;
            self.funds += 4;
            self.say(format!("End of day {}: {out}/{quota} {}. Strike {} of {}.", self.day, self.side.output(), self.strikes, STRIKES_MAX), Tone::Bad);
        }
        self.output = 0;
        self.day += 1;
        self.check_over();
        if self.over.is_some() {
            return;
        }
        if [3, 5, 7, 9].contains(&self.day) {
            if let Some(id) = self.pool.pop() {
                let k = data::kind(id);
                self.cells.push(Cell::new(k));
                self.say(format!("A new arrival is brought in under escort: {} (#{}).", k.name, k.id), Tone::Event);
            }
        }
        if self.day >= 3 && self.rng.chance(30) {
            match self.side {
                Side::Bureau => {
                    if self.funds >= 10 {
                        self.funds -= 10;
                        self.say("Reach mercenaries probe the perimeter for a collector. Security costs 10 funds.", Tone::Event);
                    } else {
                        self.exposure = (self.exposure + 2).min(EXPOSURE_MAX);
                        self.say("Reach mercenaries get into the yard before they're driven off. People talk.", Tone::Bad);
                    }
                }
                Side::Collector => {
                    if self.funds >= 12 {
                        self.funds -= 12;
                        self.say("A B.A.C. inspector asks questions in town. Smoothing it over costs 12 funds.", Tone::Event);
                    } else {
                        self.exposure = (self.exposure + 2).min(EXPOSURE_MAX);
                        self.say("A B.A.C. inspector photographs the loading dock. Exposure rises.", Tone::Bad);
                    }
                }
            }
        }
        self.say(format!("Day {}. Quota: {} {}.", self.day, self.quota(), self.side.output()), Tone::Event);
    }

    fn check_over(&mut self) {
        if self.over.is_some() {
            return;
        }
        if self.exposure >= EXPOSURE_MAX {
            self.over = Some(Ending::Exposed);
        } else if self.strikes >= STRIKES_MAX {
            self.over = Some(Ending::Defunded);
        } else if self.active_staff().next().is_none() {
            self.over = Some(Ending::Empty);
        } else if self.day > DAYS {
            self.over = Some(Ending::Won);
        }
    }

    // ── Between shifts: spending funds ──

    pub fn hire(&mut self) -> Result<(), &'static str> {
        if self.funds < HIRE_COST {
            return Err("Not enough funds.");
        }
        self.funds -= HIRE_COST;
        self.add_staff();
        let n = self.staff.last().unwrap().name.clone();
        self.say(format!("{n} joins the branch."), Tone::Good);
        Ok(())
    }

    pub fn treat(&mut self) -> Result<(), &'static str> {
        if self.funds < TREAT_COST {
            return Err("Not enough funds.");
        }
        self.funds -= TREAT_COST;
        for s in self.staff.iter_mut().filter(|s| s.gone.is_none()) {
            s.body = (s.body + 2).min(s.body_max);
            s.mind = (s.mind + 2).min(s.mind_max);
        }
        self.say("Counselling and the infirmary: everyone recovers a little.", Tone::Good);
        Ok(())
    }

    pub fn reinforce(&mut self, ci: usize) -> Result<(), &'static str> {
        if self.funds < REINFORCE_COST {
            return Err("Not enough funds.");
        }
        let c = self.cells.get_mut(ci).ok_or("No such cell.")?;
        if c.unrest == 0 {
            return Err("That cell is already quiet.");
        }
        c.unrest = c.unrest.saturating_sub(2);
        self.funds -= REINFORCE_COST;
        let n = self.cells[ci].kind.name;
        self.say(format!("Extra measures around {n}."), Tone::Good);
        Ok(())
    }

    pub fn score(&self) -> u32 {
        let survivors = self.active_staff().count() as u32;
        let known: u32 = self.cells.iter().map(|c| c.known.iter().filter(|k| **k).count() as u32 + if c.rule_known { 3 } else { 0 }).sum();
        self.total_output + survivors * 10 + known * 2 + (EXPOSURE_MAX - self.exposure) as u32 * 3
    }
}

fn patron(side: Side) -> &'static str {
    match side {
        Side::Bureau => "Patrons' office",
        Side::Collector => "board",
    }
}

pub fn react_word(r: React) -> &'static str {
    match r {
        React::Good => "safe",
        React::Neutral => "harmless",
        React::Bad => "dangerous",
        React::Refuse => "a test of nerve",
    }
}

fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        let j = rng.below(i as u32 + 1) as usize;
        v.swap(i, j);
    }
}

#[allow(dead_code)]
pub fn contain_name(c: Contain) -> &'static str {
    match c {
        Contain::Easy => "easy",
        Contain::Managed => "managed",
        Contain::Hard => "hard",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_with(ids: &[&'static str], side: Side) -> Game {
        let mut g = Game::new(7, side);
        g.cells = ids.iter().map(|id| Cell::new(data::kind(id))).collect();
        g
    }

    #[test]
    fn starts_with_three_cells_and_four_staff() {
        for seed in 0..50 {
            let g = Game::new(seed, Side::Bureau);
            assert_eq!(g.cells.len(), 3);
            assert_eq!(g.staff.len(), 4);
            assert!(g.cells.iter().filter(|c| c.kind.threat >= 3).count() == 1);
        }
    }

    #[test]
    fn good_work_calms_and_pays_bureau() {
        let mut g = game_with(&["3947"], Side::Bureau);
        g.cells[0].unrest = 2;
        g.assign(0, Some((0, Work::Tend))).unwrap();
        g.run_shift();
        assert_eq!(g.cells[0].unrest, 1);
        assert_eq!(g.output, 1 + 3);
        assert!(g.cells[0].known[Work::Tend.index()]);
    }

    #[test]
    fn bad_work_raises_unrest_and_hurts() {
        let mut g = game_with(&["3947"], Side::Bureau);
        let mind = g.staff[0].mind;
        g.staff[0].trait_ = Trait::Careful;
        g.assign(0, Some((0, Work::Talk))).unwrap();
        g.run_shift();
        assert_eq!(g.cells[0].unrest, 2);
        assert!(g.staff[0].mind < mind);
    }

    #[test]
    fn bureau_cannot_extract() {
        let mut g = game_with(&["8840"], Side::Bureau);
        assert!(g.assign(0, Some((0, Work::Extract))).is_err());
        let mut c = game_with(&["8840"], Side::Collector);
        c.assign(0, Some((0, Work::Extract))).unwrap();
        c.run_shift();
        assert_eq!(c.output, 2 + 1 + 2);
    }

    #[test]
    fn breach_at_the_limit() {
        let mut g = game_with(&["4418", "8840"], Side::Bureau);
        g.cells[0].unrest = 3; // limit 4 (hard)
        g.assign(0, Some((0, Work::Seal))).unwrap(); // cornering the cat: +2
        g.run_shift();
        assert_eq!(g.cells[0].breaches, 1);
        assert_eq!(g.cells[0].unrest, 2);
        assert!(g.exposure >= 1);
    }

    #[test]
    fn answering_twice_takes_you() {
        let mut g = game_with(&["0731"], Side::Bureau);
        g.staff[0].mind = 5;
        g.staff[0].mind_max = 5;
        g.assign(0, Some((0, Work::Talk))).unwrap();
        g.run_shift();
        assert!(g.staff[0].gone.is_none());
        g.run_shift();
        assert_eq!(g.staff[0].gone.as_deref(), Some("answered twice"));
    }

    #[test]
    fn refusing_out_loud_needs_nerve() {
        let mut g = game_with(&["2301"], Side::Bureau);
        g.staff[0].mind = 5;
        g.staff[0].trait_ = Trait::Steady;
        g.assign(0, Some((0, Work::Talk))).unwrap();
        g.run_shift();
        assert!(g.staff[0].gone.is_none());
        assert_eq!(g.cells[0].unrest, 0);
        g.staff[1].mind = 2;
        g.staff[1].trait_ = Trait::Tough;
        g.assign(0, None).unwrap();
        g.assign(1, Some((0, Work::Talk))).unwrap();
        g.run_shift();
        assert_eq!(g.staff[1].gone.as_deref(), Some("accepted the drink"));
    }

    #[test]
    fn night_makes_nocturnal_ones_worse() {
        let mut g = game_with(&["7312"], Side::Bureau);
        g.shift = Shift::Night;
        g.staff[0].trait_ = Trait::Careful;
        g.assign(0, Some((0, Work::Talk))).unwrap(); // Neutral by day
        g.run_shift();
        // +2 for bad work, +1 overnight drift (the night shift ends the day, and it wasn't tended)
        assert_eq!(g.cells[0].unrest, 3);
        assert!(g.log.iter().any(|(t, _)| t.contains("went wrong")));
    }

    #[test]
    fn menders_keep_a_host_alive_once() {
        let mut g = game_with(&["6120"], Side::Bureau);
        g.staff[0].body = 1;
        g.staff[0].trait_ = Trait::Careful;
        g.assign(0, Some((0, Work::Seal))).unwrap();
        g.run_shift();
        assert!(g.staff[0].host);
        assert!(g.staff[0].gone.is_none());
    }

    #[test]
    fn research_reveals_reactions_then_the_rule() {
        let mut g = game_with(&["5167"], Side::Bureau);
        g.staff[0].trait_ = Trait::Curious; // observing: 1 + 1 + 2 = 4 a shift
        g.assign(0, Some((0, Work::Observe))).unwrap();
        g.run_shift();
        g.run_shift();
        g.run_shift();
        assert!(g.cells[0].rule_known);
        assert!(g.cells[0].known.iter().all(|k| *k));
    }

    #[test]
    fn days_end_with_quota_and_drift() {
        let mut g = game_with(&["3947", "8840"], Side::Bureau);
        for _ in 0..3 {
            g.run_shift();
        }
        assert_eq!(g.day, 2);
        assert_eq!(g.shift, Shift::Morning);
        assert_eq!(g.strikes, 1); // nobody worked
        assert!(g.cells[0].unrest >= 1); // untended drifts
        assert_eq!(g.cells[1].unrest, 0); // the moth is gentle
    }

    #[test]
    fn a_full_idle_run_ends() {
        let mut g = Game::new(3, Side::Collector);
        for _ in 0..40 {
            g.run_shift();
        }
        assert!(g.over.is_some());
    }

    #[test]
    fn same_seed_same_run() {
        let mut a = Game::new(42, Side::Bureau);
        let mut b = Game::new(42, Side::Bureau);
        for g in [&mut a, &mut b] {
            g.assign(0, Some((0, Work::Observe))).unwrap();
            g.assign(1, Some((1, Work::Tend))).unwrap();
            for _ in 0..9 {
                g.run_shift();
            }
        }
        assert_eq!(a.log, b.log);
    }
}
