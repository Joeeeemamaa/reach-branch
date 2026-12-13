//! The rules: a branch, its cells and staff, three shifts a day for ten days.

use crate::arrivals::NEIGHBOURS;
use crate::chamber::{self, Stimulus};
use crate::data::{self, Contain, Harm, Kind, React, Special, Trait, Work, KINDS, TRAITS, WORKS};
use crate::people::{self, Strain};
use crate::rng::Rng;

pub const DAYS: u8 = 10;
pub const EXPOSURE_MAX: u8 = 10;
pub const STRIKES_MAX: u8 = 3;
pub const STAT_MAX: u8 = 5;
pub const HIRE_COST: i32 = 12;
pub const TREAT_COST: i32 = 6;
pub const REINFORCE_COST: i32 = 8;
/// Research needed to reveal a reaction, another, then all of them.
pub const RESEARCH_STEPS: [u8; 3] = [3, 6, 10];
/// Stimuli in one test session (one more for the Curious).
pub const TEST_STEPS: u8 = 6;
/// Shifts spent together before two people become friends.
pub const FRIENDSHIP: u8 = 5;
/// Containment rooms: three floors of three.
pub const ROOMS: usize = 9;
/// Files to choose from when something new arrives.
pub const OFFERS: usize = 3;
/// Findings per anomaly: two common, then two that only show while it's angry.
pub const FINDINGS: usize = 4;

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
    /// Spent this shift in the test chamber with this cell's anomaly.
    pub tested: Option<usize>,
    /// Skips the next shift (lost hours).
    pub lost_next: bool,
    /// How they're taking it, once their Mind has run out.
    pub strain: Option<Strain>,
    /// Staff index of their friend.
    pub friend: Option<usize>,
    /// Kept alive by a mender.
    pub host: bool,
    /// Anomaly ids this person has already answered (The Wrong Number).
    pub answered: Vec<&'static str>,
    pub gone: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub kind: &'static Kind,
    /// Which containment room it's in, 0 to ROOMS-1, left to right and top to bottom.
    pub room: usize,
    pub unrest: u8,
    pub research: u8,
    /// Which reactions the branch has learned, in WORKS order.
    pub known: [bool; 5],
    pub rule_known: bool,
    /// Got good work today (otherwise unrest drifts up overnight).
    pub tended: bool,
    pub breaches: u8,
    /// Which stimuli have been tried on it, in STIMULI order.
    pub stimuli: [bool; 6],
    /// Which stimuli have been tried while it was angry.
    pub angry_tried: [bool; 6],
    /// Findings: two common, two rare.
    pub found: [bool; FINDINGS],
}

/// How an anomaly is taking things, read from its cell's unrest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Calm,
    Uneasy,
    /// Two steps or less from a breach.
    Angry,
}

impl Mood {
    pub fn name(self) -> &'static str {
        match self {
            Mood::Calm => "calm",
            Mood::Uneasy => "uneasy",
            Mood::Angry => "ANGRY",
        }
    }
}

impl Cell {
    pub fn new(kind: &'static Kind, room: usize) -> Self {
        Cell { kind, room, unrest: 0, research: 0, known: [false; 5], rule_known: false, tended: false, breaches: 0, stimuli: [false; 6], angry_tried: [false; 6], found: [false; FINDINGS] }
    }
    pub fn limit(&self) -> u8 {
        self.kind.contain.limit()
    }
    pub fn mood(&self) -> Mood {
        let limit = self.limit();
        if self.unrest + 2 >= limit {
            Mood::Angry
        } else if self.unrest == 0 || (limit > 4 && self.unrest == 1) {
            Mood::Calm
        } else {
            Mood::Uneasy
        }
    }
    pub fn findings(&self) -> usize {
        self.found.iter().filter(|f| **f).count()
    }
}

/// A test session in progress: one person, one anomaly, a few stimuli.
#[derive(Clone, Debug)]
pub struct Test {
    pub staff: usize,
    pub cell: usize,
    pub left: u8,
    /// Times each stimulus was used this session: what calms it wears off when repeated.
    pub uses: [u8; 6],
    pub lines: Vec<(String, Tone)>,
    /// Mood change of the last stimulus.
    pub last: i8,
    pub findings: u8,
    /// Over: out of time, a breach, or nobody left in the room.
    pub done: bool,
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
    pub test: Option<Test>,
    /// Moments waiting to be shown.
    pub moments: Vec<Moment>,
    /// Shifts pairs of people have spent together.
    bonds: Vec<((usize, usize), u8)>,
    /// Breaches waiting to be played out, the current one first.
    pub escapes: Vec<Escape>,
    /// Sealed files waiting for a choice.
    pub offers: Vec<&'static str>,
    /// NEIGHBOURS entries the branch has seen happen.
    pub seen: Vec<bool>,
    /// The chamber has been used this shift.
    pub chamber_used: bool,
}

/// A moment worth stopping the game for: someone breaks, or doesn't.
#[derive(Clone, Debug)]
pub struct Moment {
    pub name: String,
    pub strain: Strain,
}

/// An anomaly loose in the facility. It moves one room a turn towards the way out, and the branch
/// gets one action a turn to calm it or hold it back.
#[derive(Clone, Debug)]
pub struct Escape {
    pub cell: usize,
    /// Rooms left on its way, the current one first. Floor 0 is the break room (col 1) and control (col 0).
    pub path: Vec<(usize, usize)>,
    /// How worked up it still is. At 0 it goes back.
    pub fury: u8,
    pub fury_max: u8,
    /// Who acted last turn: they need a turn to catch their breath.
    pub tired: Option<usize>,
    /// What was used last turn: the same thing doesn't work twice in a row.
    pub last: Option<Stimulus>,
    /// The door was held last turn: it won't hold again straight away.
    pub held: bool,
    pub lines: Vec<(String, Tone)>,
    /// Some(true) once it's back in its room, Some(false) if it got out.
    pub result: Option<bool>,
}

/// What someone can do about a loose anomaly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    Use(Stimulus),
    /// Hold the door: it doesn't move this turn, and whoever holds it gets hurt.
    Hold,
}

/// The way out from a containment room: along the floor to the shaft, up, through the break room
/// and out past control.
pub fn way_out(room: usize) -> Vec<(usize, usize)> {
    let (mut floor, mut col) = (room / 3 + 1, room % 3);
    let mut path = vec![(floor, col)];
    while col < 2 {
        col += 1;
        path.push((floor, col));
    }
    while floor > 1 {
        floor -= 1;
        path.push((floor, 2));
    }
    path.push((0, 1));
    path.push((0, 0));
    path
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
        let cells = start.iter().enumerate().map(|(i, id)| Cell::new(data::kind(id), i)).collect();
        let mut g = Game {
            seed, side, day: 1, shift: Shift::Morning, cells, staff: Vec::new(), output: 0, total_output: 0,
            funds: 20, exposure: 0, strikes: 0, log: Vec::new(), pool, over: None, rng, events: Vec::new(), test: None, chamber_used: false, moments: Vec::new(), bonds: Vec::new(), escapes: Vec::new(), offers: Vec::new(), seen: vec![false; NEIGHBOURS.len()],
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
            Side::Bureau => 6 + d * 5,
            Side::Collector => 4 + d,
        }
    }

    pub fn say(&mut self, text: impl Into<String>, tone: Tone) {
        let text = text.into();
        if let Some(t) = &mut self.test {
            t.lines.push((text.clone(), tone));
        }
        self.log.push((text, tone));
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
            name, trait_, body, body_max: body, mind, mind_max: mind, assign: None, tested: None, lost_next: false, strain: None, friend: None, host: false,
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
        self.end_test();
        if self.over.is_some() {
            return;
        }
        while !self.escapes.is_empty() {
            self.got_out(); // nobody dealt with it
            self.close_escape();
        }
        if self.over.is_some() {
            return;
        }
        if !self.offers.is_empty() {
            // Nobody chose: the first file goes in the first free room.
            let room = self.free_rooms()[0];
            let _ = self.accept(0, room);
        }
        self.events.clear();
        self.say(format!("── Day {} · {} shift ──", self.day, self.shift.name()), Tone::Info);
        self.spend_time_together();
        for si in 0..self.staff.len() {
            if self.staff[si].gone.is_some() {
                continue;
            }
            if self.staff[si].tested.is_some() {
                continue; // they spent the shift in the chamber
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
                    let better = s.mind == s.mind_max && s.strain.is_some_and(|x| x != Strain::Resolute);
                    if better {
                        s.strain = None;
                        let n = s.name.clone();
                        self.say(format!("{n} slept, and is more like themselves again."), Tone::Good);
                    }
                }
                Some((ci, w)) => {
                    let mut w = w;
                    let strain = self.staff[si].strain;
                    let n = self.staff[si].name.clone();
                    if strain == Some(Strain::Paranoid) && self.rng.chance(30) {
                        self.say(format!("{n} won't go in. They spend the shift counting doors."), Tone::Bad);
                        continue;
                    }
                    if strain == Some(Strain::Reckless) && self.rng.chance(30) {
                        let last = if self.side == Side::Collector { 5 } else { 4 };
                        w = WORKS[self.rng.below(last) as usize];
                        self.say(format!("{n} has their own idea of what this room needs."), Tone::Event);
                    }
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
                if self.cells[ci].kind.special == Special::Fever && self.cells[ci].mood() == Mood::Angry {
                    let slept: Vec<usize> = self.active_staff().filter(|(_, s)| s.assign.is_none() && s.tested.is_none()).map(|(i, _)| i).collect();
                    if !slept.is_empty() {
                        let si = *self.rng.pick(&slept);
                        let n = self.staff[si].name.split(' ').next().unwrap_or("").to_string();
                        self.say(format!("Wet prints lead to {n}'s bunk. {n} wakes with a fever."), Tone::Bad);
                        self.hurt(si, ci, 2, Harm::Body);
                    }
                }
            }
        }
        for ci in 0..self.cells.len() {
            if self.cells[ci].unrest >= self.cells[ci].limit() {
                self.breach(ci);
            }
        }
        for s in &mut self.staff {
            s.tested = None;
        }
        self.chamber_used = false;
        self.chatter();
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
            r = match self.refuse(si, ci) {
                Some(true) => React::Good,
                Some(false) => React::Bad,
                None => return,
            };
        }

        // Research: everyone learns something, observers most (the withdrawn don't write it down).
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
            let energy = 2 + kind.threat as u32 + if r == React::Good { 2 } else { 0 } + self.cells[ci].rule_known as u32;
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
                        self.output += 1 + kind.threat as u32 + self.cells[ci].rule_known as u32;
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
        if self.staff[si].strain != Some(Strain::Withdrawn) {
            self.research(ci, gain);
        }
    }

    /// The offer has to be refused out loud. Some(true) if they do, None if it takes them.
    fn refuse(&mut self, si: usize, ci: usize) -> Option<bool> {
        let kind = self.cells[ci].kind;
        let s = &self.staff[si];
        let name = s.name.clone();
        let nerve = s.mind as i32 + if s.trait_ == Trait::Steady { 1 } else { 0 } - if self.shift == Shift::Night { 1 } else { 0 }
            + match s.strain {
                Some(Strain::Resolute) => 1,
                Some(Strain::Withdrawn) => -1,
                _ => 0,
            };
        if nerve >= 4 {
            self.say(format!("{name} refuses {} clearly, out loud. It withdraws.", kind.name), Tone::Good);
            Some(true)
        } else if kind.id == "2301" {
            self.say(format!("{name} hesitates. Silence counts as yes. Two cups on the table, one empty."), Tone::Bad);
            self.cells[ci].unrest += 1;
            self.lose(si, "accepted the drink");
            None
        } else {
            let s = &mut self.staff[si];
            s.mind_max = s.mind_max.saturating_sub(2).max(1);
            s.mind = s.mind.min(s.mind_max);
            self.say(format!("{name} doesn't refuse. Their reflection looks better now. They don't look quite like themselves."), Tone::Bad);
            Some(false)
        }
    }

    // ── The test chamber ──

    /// Sends someone into the chamber with an anomaly. One session a shift, and it takes their shift.
    pub fn begin_test(&mut self, si: usize, ci: usize) -> Result<(), &'static str> {
        if self.over.is_some() || self.test.is_some() {
            return Err("Not now.");
        }
        if self.chamber_used {
            return Err("One test a shift. Run the shift first (Space).");
        }
        if ci >= self.cells.len() {
            return Err("No such cell.");
        }
        let s = self.staff.get(si).ok_or("No such staff member.")?;
        if s.gone.is_some() {
            return Err("They're gone.");
        }
        if s.lost_next {
            return Err("They can't account for the last few hours. Let them rest.");
        }
        let left = TEST_STEPS + (s.trait_ == Trait::Curious) as u8;
        self.test = Some(Test { staff: si, cell: ci, left, uses: [0; 6], lines: Vec::new(), last: 0, findings: 0, done: false });
        Ok(())
    }

    /// Tries one stimulus and applies how the anomaly takes it.
    pub fn stimulate(&mut self, st: Stimulus) {
        let Some(t) = &self.test else { return };
        if t.done {
            return;
        }
        let (si, ci, i) = (t.staff, t.cell, st.index());
        let kind = self.cells[ci].kind;
        let profile = chamber::profile(kind.id);
        let first = self.staff[si].name.split(' ').next().unwrap_or("").to_string();
        let was_angry = self.cells[ci].mood() == Mood::Angry;
        let (mut delta, text) = profile.effects[i];
        if delta < 0 {
            delta = (delta + t.uses[i] as i8).min(0);
        } else if delta == 0 && kind.nocturnal && self.shift == Shift::Night {
            delta = 1;
        }
        let worn = profile.effects[i].0 < 0 && delta == 0;
        self.staff[si].tested = Some(ci);
        self.chamber_used = true;
        let t = self.test.as_mut().unwrap();
        t.uses[i] += 1;
        t.left -= 1;

        let mut gone = false;
        // Answering the Wrong Number: the second time takes you, here or on an ordinary shift.
        if kind.special == Special::NoSecondCall && st == Stimulus::Sound && self.staff[si].answered.contains(&kind.id) {
            self.say(format!("{first} answers a second time. The line goes quiet, and so does {first}."), Tone::Bad);
            self.lose(si, "answered twice");
            gone = true;
        } else {
            let tone = match delta {
                d if d < 0 => Tone::Good,
                0 => Tone::Info,
                _ => Tone::Bad,
            };
            let text = text.replace("{w}", &first);
            self.test.as_mut().unwrap().lines.push((text, tone));
            if kind.special == Special::NoSecondCall && st == Stimulus::Sound {
                self.staff[si].answered.push(kind.id);
            }
        }
        // The Mirror Nurse and the Drink make their offer to whoever comes close.
        if st == Stimulus::Approach && kind.react[Work::Talk.index()] == React::Refuse {
            delta = match self.refuse(si, ci) {
                Some(true) => -2,
                Some(false) => 2,
                None => {
                    gone = true;
                    0
                }
            };
        }
        if kind.special == Special::Aging && st == Stimulus::Object {
            let s = &mut self.staff[si];
            s.body_max = s.body_max.saturating_sub(1).max(1);
            s.body = s.body.min(s.body_max);
            self.say(format!("{first} has more grey hair than this morning."), Tone::Bad);
        }
        if worn && !gone {
            self.chamber_line("It's used to that now. It has stopped helping.", Tone::Info);
        }

        let c = &mut self.cells[ci];
        c.unrest = c.unrest.saturating_add_signed(delta);
        let new = !c.stimuli[i];
        c.stimuli[i] = true;
        self.test.as_mut().unwrap().last = delta;

        if c.unrest >= c.limit() {
            self.breach(ci);
            let t = self.test.as_mut().unwrap();
            t.done = true;
            t.last = 2;
            self.check_over();
            return;
        }

        // Provoking something that is already angry is how people get hurt.
        if was_angry && !gone && (delta > 0 || (delta == 0 && self.rng.chance(50))) {
            let what = match kind.harm {
                Harm::Body => "It lashes out.",
                Harm::Mind => "It gets into their head.",
            };
            self.chamber_line(&format!("{what} {first} is hurt."), Tone::Bad);
            if kind.special == Special::LostHours {
                self.staff[si].lost_next = true;
            }
            self.hurt(si, ci, 1, kind.harm);
            gone = self.staff[si].gone.is_some();
        }

        if new {
            if self.side == Side::Bureau {
                self.output += 1;
            }
            let tried = self.cells[ci].stimuli.iter().filter(|s| **s).count();
            if tried == 2 || tried == 4 {
                self.find(ci, tried / 2 - 1, &first);
            }
            self.research(ci, 1);
        }
        if was_angry && !self.cells[ci].angry_tried[i] {
            self.cells[ci].angry_tried[i] = true;
            if let Some(n) = (2..FINDINGS).find(|n| !self.cells[ci].found[*n]) {
                self.find(ci, n, &first);
            }
        }
        let t = self.test.as_mut().unwrap();
        if gone || t.left == 0 {
            t.done = true;
        }
        self.check_over();
    }

    /// A line for the chamber only, not the branch log.
    fn chamber_line(&mut self, text: &str, tone: Tone) {
        if let Some(t) = &mut self.test {
            t.lines.push((text.to_string(), tone));
        }
    }

    /// Records a finding. All four together give the containment rule.
    fn find(&mut self, ci: usize, n: usize, first: &str) {
        if self.cells[ci].found[n] {
            return;
        }
        self.cells[ci].found[n] = true;
        let kind = self.cells[ci].kind;
        self.say(format!("{}: {}", if n < 2 { "Finding" } else { "Rare finding" }, finding_text(kind.id, n).replace("{w}", first)), Tone::Event);
        if let Some(t) = &mut self.test {
            t.findings += 1;
        }
        match self.side {
            Side::Bureau => self.output += 2,
            Side::Collector => self.funds += 2,
        }
        if self.cells[ci].findings() == FINDINGS {
            self.cells[ci].rule_known = true;
            self.say(format!("Containment rule, {}: \"{}\"", kind.name, kind.rule), Tone::Event);
        }
    }

    /// Closes the session. Leaving before trying anything costs nothing.
    pub fn end_test(&mut self) {
        let Some(t) = self.test.take() else { return };
        let tries: u8 = t.uses.iter().sum();
        if tries == 0 {
            return;
        }
        let c = &mut self.cells[t.cell];
        let mood = c.mood();
        if mood == Mood::Calm {
            c.tended = true;
        }
        let msg = format!("Test on {}: {} new finding{}. It is {}.", c.kind.name, t.findings, if t.findings == 1 { "" } else { "s" }, mood.name().to_lowercase());
        self.say(msg, if mood == Mood::Angry { Tone::Bad } else { Tone::Info });
    }

    fn research(&mut self, ci: usize, gain: u8) {
        let before = self.cells[ci].research;
        let after = before.saturating_add(gain);
        self.cells[ci].research = after;
        for (n, step) in RESEARCH_STEPS.iter().enumerate() {
            if before < *step && after >= *step {
                let cell = &mut self.cells[ci];
                if n == RESEARCH_STEPS.len() - 1 {
                    cell.known = [true; 5];
                    let msg = format!("Every kind of work on {} is now understood.", cell.kind.name);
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
        let spared = (s.trait_ == Trait::Tough) as u8 + (s.strain == Some(Strain::Resolute)) as u8;
        let amount = amount.saturating_sub(spared);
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
        } else if s.mind == 0 && s.strain.is_none_or(|x| x == Strain::Resolute) {
            self.strain(si);
        } else if s.mind == 0 {
            self.say(format!("{name} breaks down and leaves the branch."), Tone::Bad);
            self.lose(si, "broke down");
        }
    }

    /// Their Mind ran out for the first time: most people break. Some find something left.
    fn strain(&mut self, si: usize) {
        let s = &self.staff[si];
        let odds = match (s.strain, s.trait_) {
            (Some(_), _) => 0, // not twice
            (None, Trait::Steady) => 45,
            _ => 25,
        };
        let strain = if self.rng.chance(odds) { Strain::Resolute } else { *self.rng.pick(&people::BREAKS) };
        let s = &mut self.staff[si];
        s.strain = Some(strain);
        s.mind = if strain == Strain::Resolute { 3 } else { 2 }.min(s.mind_max);
        let name = s.name.clone();
        self.say(format!("{name} is at the end of their rope: {}.", strain.name().to_lowercase()), if strain == Strain::Resolute { Tone::Good } else { Tone::Bad });
        self.moments.push(Moment { name, strain });
    }

    /// People who work the same room, or rest at the same time, get to know each other.
    fn spend_time_together(&mut self) {
        let here: Vec<(usize, Option<usize>)> =
            self.active_staff().filter(|(_, s)| !s.lost_next && s.tested.is_none()).map(|(i, s)| (i, s.assign.map(|a| a.0))).collect();
        for (n, &(a, at)) in here.iter().enumerate() {
            for &(b, bt) in &here[n + 1..] {
                if at != bt {
                    continue;
                }
                if at.is_none() && self.staff[a].friend == Some(b) {
                    for i in [a, b] {
                        let s = &mut self.staff[i];
                        s.mind = (s.mind + 1).min(s.mind_max);
                    }
                }
                let i = self.bonds.iter().position(|x| x.0 == (a, b)).unwrap_or_else(|| {
                    self.bonds.push(((a, b), 0));
                    self.bonds.len() - 1
                });
                self.bonds[i].1 = self.bonds[i].1.saturating_add(1);
                if self.bonds[i].1 >= FRIENDSHIP && self.staff[a].friend.is_none() && self.staff[b].friend.is_none() {
                    self.staff[a].friend = Some(b);
                    self.staff[b].friend = Some(a);
                    let msg = format!("{} and {} have become friends. They rest better together.", self.staff[a].name, self.staff[b].name);
                    self.say(msg, Tone::Good);
                }
            }
        }
    }

    /// Now and then, somebody says something.
    fn chatter(&mut self) {
        if !self.rng.chance(45) {
            return;
        }
        let here: Vec<usize> = self.active_staff().map(|(i, _)| i).collect();
        if here.is_empty() {
            return;
        }
        let si = *self.rng.pick(&here);
        let s = &self.staff[si];
        let (trait_, strain, friend) = (s.trait_, s.strain, s.friend);
        let first = s.name.split(' ').next().unwrap_or("").to_string();
        let line = match friend {
            Some(f) if strain.is_none() && self.rng.chance(50) => {
                let f = self.staff[f].name.split(' ').next().unwrap_or("").to_string();
                self.rng.pick(&people::FRIEND_BARKS).replace("{f}", &f)
            }
            _ => self.rng.pick(people::barks(trait_, strain)).to_string(),
        };
        self.say(format!("{first}: \"{line}\""), Tone::Info);
    }

    fn lose(&mut self, si: usize, why: &str) {
        if self.staff[si].gone.is_some() {
            return;
        }
        self.staff[si].gone = Some(why.to_string());
        self.staff[si].assign = None;
        if let Some(f) = self.staff[si].friend.take() {
            self.staff[f].friend = None;
            if self.staff[f].gone.is_none() {
                let msg = format!("{} and {} were friends. {0} takes it hard.", self.staff[f].name, self.staff[si].name);
                self.say(msg, Tone::Bad);
                self.hurt(f, usize::MAX, 2, Harm::Mind);
            }
        }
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
        let on_site: Vec<usize> = self.active_staff().filter(|(_, s)| s.tested.or(s.assign.map(|a| a.0)) == Some(ci)).map(|(i, _)| i).collect();
        for si in on_site {
            self.hurt(si, ci, 2, kind.harm);
        }
        let others: Vec<usize> = self.active_staff().map(|(i, _)| i).collect();
        if !others.is_empty() {
            let si = *self.rng.pick(&others);
            self.hurt(si, ci, 1, Harm::Mind);
        }
        if !self.escapes.iter().any(|e| e.cell == ci) {
            let fury = match kind.threat {
                0..=2 => 4,
                3 => 5,
                _ => 6,
            };
            // Somebody always hears something, even if it's stopped at the first door.
            self.exposure = (self.exposure + 1).min(EXPOSURE_MAX);
            self.escapes.push(Escape {
                cell: ci, path: way_out(self.cells[ci].room), fury, fury_max: fury, tired: None, last: None, held: false,
                lines: vec![(format!("{} is loose. {}", kind.name, kind.breach), Tone::Bad)], result: None,
            });
        }
    }

    // ── Breaches ──

    /// Whether someone can act on the current breach this turn.
    pub fn can_respond(&self, si: usize) -> Result<(), &'static str> {
        let e = self.escapes.first().ok_or("Nothing is loose.")?;
        if self.staff[si].gone.is_some() || self.staff[si].lost_next {
            return Err("They can't help right now.");
        }
        let others = self.active_staff().filter(|(i, s)| *i != si && !s.lost_next).count();
        if e.tired == Some(si) && others > 0 {
            return Err("They need a turn to catch their breath. Send someone else.");
        }
        Ok(())
    }

    fn escape_line(&mut self, text: String, tone: Tone) {
        if let Some(e) = self.escapes.first_mut() {
            e.lines.push((text, tone));
        }
    }

    /// One turn of a breach: someone acts, then it moves.
    pub fn respond(&mut self, si: usize, what: Response) -> Result<(), &'static str> {
        self.can_respond(si)?;
        let e = &self.escapes[0];
        if e.result.is_some() {
            return Err("It's over.");
        }
        let ci = e.cell;
        let kind = self.cells[ci].kind;
        let first = self.staff[si].name.split(' ').next().unwrap_or("").to_string();
        let mut held = false;
        match what {
            Response::Hold => {
                if e.held {
                    return Err("The door won't hold twice in a row.");
                }
                held = true;
                self.escape_line(format!("{first} holds the door. It doesn't get through, this time."), Tone::Info);
                self.hurt(si, ci, 1, kind.harm);
            }
            Response::Use(st) => {
                let i = st.index();
                if e.last == Some(st) {
                    return Err("That won't work twice in a row.");
                }
                let mut delta = chamber::profile(kind.id).effects[i].0;
                let nerve = st == Stimulus::Approach && kind.react[Work::Talk.index()] == React::Refuse;
                let again = kind.special == Special::NoSecondCall && st == Stimulus::Sound;
                if again && self.staff[si].answered.contains(&kind.id) {
                    self.escape_line(format!("{first} answers a second time. Then there's only a phone on the floor."), Tone::Bad);
                    self.lose(si, "answered twice");
                } else {
                    if again {
                        self.staff[si].answered.push(kind.id);
                    }
                    if nerve {
                        delta = match self.refuse(si, ci) {
                            Some(true) => -2,
                            Some(false) => 2,
                            None => 1,
                        };
                    }
                    let (text, tone) = match delta {
                        d if d <= -2 => (format!("{first} tries {}. It slows down, almost calm.", st.name().to_lowercase()), Tone::Good),
                        -1 => (format!("{first} tries {}. It hesitates.", st.name().to_lowercase()), Tone::Good),
                        0 => (format!("{first} tries {}. It doesn't even notice.", st.name().to_lowercase()), Tone::Info),
                        _ => (format!("{first} tries {}. That was the wrong idea.", st.name().to_lowercase()), Tone::Bad),
                    };
                    self.escape_line(text, tone);
                    if delta > 0 && self.staff[si].gone.is_none() {
                        self.hurt(si, ci, 1, kind.harm);
                    }
                }
                self.cells[ci].stimuli[i] = true;
                let e = &mut self.escapes[0];
                e.last = Some(st);
                e.fury = e.fury.saturating_add_signed(delta).min(e.fury_max);
            }
        }
        let e = &mut self.escapes[0];
        e.tired = Some(si);
        e.held = held;
        if e.fury == 0 {
            e.result = Some(true);
            self.cells[ci].unrest = 1;
            self.escape_line(format!("{} goes back to its room, and the door is shut.", kind.name), Tone::Good);
            self.say(format!("{} is contained again.", kind.name), Tone::Good);
        } else if !held {
            e.path.remove(0);
            match e.path.first() {
                None => self.got_out(),
                Some((0, 1)) => {
                    self.escape_line("It's in the break room.".to_string(), Tone::Bad);
                    let resting: Vec<usize> = self.active_staff().filter(|(_, s)| s.assign.is_none()).map(|(i, _)| i).collect();
                    if !resting.is_empty() {
                        let v = *self.rng.pick(&resting);
                        let n = self.staff[v].name.split(' ').next().unwrap_or("").to_string();
                        self.escape_line(format!("{n} was resting there."), Tone::Bad);
                        self.hurt(v, ci, 1, Harm::Mind);
                    }
                }
                Some((0, _)) => self.escape_line("It's in control. One more room and it's outside.".to_string(), Tone::Bad),
                Some(_) => {}
            }
        }
        if self.active_staff().next().is_none() && self.escapes[0].result.is_none() {
            self.got_out();
        }
        Ok(())
    }

    /// The current breach reaches the outside.
    fn got_out(&mut self) {
        let Some(e) = self.escapes.first_mut() else { return };
        if e.result.is_some() {
            return;
        }
        e.result = Some(false);
        let ci = e.cell;
        let kind = self.cells[ci].kind;
        let cost = kind.threat.max(1);
        self.exposure = (self.exposure + cost).min(EXPOSURE_MAX);
        self.escape_line(format!("It's outside. People see it before it's brought back. Exposure +{cost}."), Tone::Bad);
        self.say(format!("{} got out. It took all night to bring it back. Exposure +{cost}.", kind.name), Tone::Bad);
        for c in 0..self.cells.len() {
            if c != ci && adjacent(self.cells[c].room, self.cells[ci].room) {
                self.cells[c].unrest += 1;
            }
        }
    }

    /// Puts a finished breach away. Another may be waiting.
    pub fn close_escape(&mut self) {
        if self.escapes.first().is_some_and(|e| e.result.is_some()) {
            self.escapes.remove(0);
        }
        self.check_over();
    }

    fn end_day(&mut self) {
        self.neighbours();
        for ci in 0..self.cells.len() {
            let c = &mut self.cells[ci];
            if !c.tended && !c.rule_known && c.kind.special != Special::Gentle {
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
            shuffle(&mut self.pool, &mut self.rng);
            let from = self.pool.len().saturating_sub(OFFERS);
            self.offers = self.pool.split_off(from);
            if !self.offers.is_empty() {
                self.say("Three sealed files at the gate. The branch has to take one.", Tone::Event);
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

    // ── Arrivals and neighbours ──

    pub fn cell_in(&self, room: usize) -> Option<usize> {
        self.cells.iter().position(|c| c.room == room)
    }

    pub fn free_rooms(&self) -> Vec<usize> {
        (0..ROOMS).filter(|r| self.cell_in(*r).is_none()).collect()
    }

    /// Paid on arrival: the worse it is, the more it's worth to whoever sent it.
    pub fn bounty(k: &Kind) -> i32 {
        k.threat as i32 * 4
    }

    /// Takes in one of the offered files and puts it in a free room. The others go elsewhere for now.
    pub fn accept(&mut self, offer: usize, room: usize) -> Result<(), &'static str> {
        if offer >= self.offers.len() {
            return Err("No such file.");
        }
        if room >= ROOMS || self.cell_in(room).is_some() {
            return Err("That room is taken.");
        }
        let mut offers = std::mem::take(&mut self.offers);
        let k = data::kind(offers.remove(offer));
        self.pool.extend(offers);
        self.cells.push(Cell::new(k, room));
        let pay = Self::bounty(k);
        self.funds += pay;
        self.say(format!("{} (#{}) is brought in under escort. {pay} funds for taking it.", k.name, k.id), Tone::Event);
        Ok(())
    }

    /// What `from` would do to `to` next door: an index in NEIGHBOURS.
    pub fn effect_between(from: &Kind, to: &Kind) -> Option<usize> {
        NEIGHBOURS.iter().position(|n| n.from == from.id && n.to == to.id)
    }

    /// Overnight, rooms side by side (or one above the other) affect each other.
    fn neighbours(&mut self) {
        for a in 0..self.cells.len() {
            for b in 0..self.cells.len() {
                if a == b || !adjacent(self.cells[a].room, self.cells[b].room) {
                    continue;
                }
                let Some(i) = Self::effect_between(self.cells[a].kind, self.cells[b].kind) else { continue };
                let effect = NEIGHBOURS[i].effect;
                if effect < 0 && self.cells[b].unrest == 0 && self.seen[i] {
                    continue; // nothing to calm, nothing new to see
                }
                self.cells[b].unrest = self.cells[b].unrest.saturating_add_signed(effect);
                self.seen[i] = true;
                self.say(NEIGHBOURS[i].text, if effect > 0 { Tone::Bad } else { Tone::Good });
            }
        }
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
        let known: u32 = self.cells.iter().map(|c| c.known.iter().filter(|k| **k).count() as u32 + c.findings() as u32).sum();
        self.total_output + survivors * 10 + known * 2 + (EXPOSURE_MAX - self.exposure) as u32 * 3
    }
}

/// Rooms that share a wall or a floor.
pub fn adjacent(a: usize, b: usize) -> bool {
    let (fa, ca, fb, cb) = (a / 3, a % 3, b / 3, b % 3);
    (fa == fb && ca.abs_diff(cb) == 1) || (ca == cb && fa.abs_diff(fb) == 1)
}

fn patron(side: Side) -> &'static str {
    match side {
        Side::Bureau => "Patrons' office",
        Side::Collector => "board",
    }
}

/// Finding n of an anomaly: 0-1 common, 2-3 rare. `{w}` stands for whoever was in the room.
pub fn finding_text(id: &str, n: usize) -> &'static str {
    let p = chamber::profile(id);
    if n < 2 { p.common[n] } else { p.rare[n - 2] }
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
        g.cells = ids.iter().enumerate().map(|(i, id)| Cell::new(data::kind(id), i)).collect();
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
        assert_eq!(g.exposure, 1); // the rest only if it gets out
        assert_eq!(g.escapes.len(), 1);
        g.assign(0, None).unwrap();
        g.run_shift(); // nobody deals with it
        assert_eq!(g.exposure, 2);
        assert!(g.escapes.is_empty());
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
    fn the_footprints_reach_a_sleeper_on_an_angry_night() {
        let mut g = game_with(&["1120"], Side::Bureau);
        g.cells[0].unrest = 4; // angry, two short of a breach
        g.run_shift(); // morning: nothing happens while it's day
        assert!(!g.log.iter().any(|(t, _)| t.contains("fever")));
        g.shift = Shift::Night;
        g.cells[0].unrest = 4;
        let before: u8 = g.staff.iter().map(|s| s.body).sum();
        g.run_shift();
        assert!(g.log.iter().any(|(t, _)| t.contains("wakes with a fever")));
        // everyone rested (+1 each, up to their max), and one of them lost 2
        assert!(g.staff.iter().map(|s| s.body).sum::<u8>() < before + g.staff.len() as u8);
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
    fn research_reveals_every_reaction_but_not_the_rule() {
        let mut g = game_with(&["5167"], Side::Bureau);
        g.staff[0].trait_ = Trait::Curious; // observing: 1 + 1 + 2 = 4 a shift
        g.assign(0, Some((0, Work::Observe))).unwrap();
        g.run_shift();
        g.run_shift();
        g.run_shift();
        assert!(g.cells[0].known.iter().all(|k| *k));
        assert!(!g.cells[0].rule_known); // that takes tests
    }

    /// A chamber with one anomaly and a sturdy tester.
    fn chamber_with(id: &'static str) -> Game {
        let mut g = game_with(&[id], Side::Bureau);
        g.staff[0].trait_ = Trait::Steady;
        g.staff[0].mind = 5;
        g.staff[0].mind_max = 5;
        g.staff[0].body = 5;
        g.staff[0].body_max = 5;
        g.begin_test(0, 0).unwrap();
        g
    }

    #[test]
    fn stimuli_move_the_mood_and_calming_wears_off() {
        let mut g = chamber_with("3947");
        g.cells[0].unrest = 3;
        assert_eq!(g.cells[0].mood(), Mood::Angry);
        g.stimulate(Stimulus::Object); // the cloth: -2
        assert_eq!(g.cells[0].unrest, 1);
        g.stimulate(Stimulus::Sound); // 103.4: +1
        assert_eq!(g.cells[0].unrest, 2);
        g.stimulate(Stimulus::Object); // again: only -1
        assert_eq!(g.cells[0].unrest, 1);
        g.stimulate(Stimulus::Object); // used to it
        assert_eq!(g.cells[0].unrest, 1);
    }

    #[test]
    fn rare_findings_need_an_angry_anomaly() {
        let mut g = chamber_with("8840"); // limit 6, angry from 4
        g.stimulate(Stimulus::Silence);
        g.stimulate(Stimulus::Food);
        assert_eq!(g.cells[0].found, [true, false, false, false]);
        g.stimulate(Stimulus::Object);
        g.stimulate(Stimulus::Object);
        assert_eq!(g.cells[0].mood(), Mood::Angry);
        assert!(!g.cells[0].found[2]); // it wasn't angry yet when the test began
        g.stimulate(Stimulus::Light); // calming it while angry teaches something
        assert_eq!(g.cells[0].found, [true, true, true, false]);
        assert!(!g.cells[0].rule_known);
        g.cells[0].unrest = 4;
        g.stimulate(Stimulus::Silence);
        assert!(g.cells[0].rule_known);
        assert!(g.test.as_ref().unwrap().done); // six stimuli
    }

    #[test]
    fn pushing_too_far_breaches() {
        let mut g = chamber_with("3947"); // limit 4
        g.stimulate(Stimulus::Light);
        let mind = g.staff[0].mind;
        g.stimulate(Stimulus::Light);
        assert_eq!(g.cells[0].breaches, 1);
        assert!(g.test.as_ref().unwrap().done);
        assert!(g.staff[0].mind < mind);
        assert_eq!(g.escapes.len(), 1);
    }

    /// A breach of one anomaly, with two sturdy people to deal with it.
    fn loose(id: &'static str) -> Game {
        let mut g = game_with(&[id], Side::Bureau);
        for s in &mut g.staff {
            s.trait_ = Trait::Steady;
            s.mind = 5;
            s.mind_max = 5;
            s.body = 5;
            s.body_max = 5;
        }
        g.breach(0);
        g
    }

    #[test]
    fn a_breach_can_be_calmed_with_what_tests_taught() {
        let mut g = loose("3947"); // fury 5
        assert_eq!(g.escapes[0].path, vec![(1, 0), (1, 1), (1, 2), (0, 1), (0, 0)]);
        g.respond(0, Response::Use(Stimulus::Object)).unwrap(); // -2
        assert!(g.respond(0, Response::Use(Stimulus::Silence)).is_err()); // out of breath
        assert!(g.respond(1, Response::Use(Stimulus::Object)).is_err()); // not twice in a row
        g.respond(1, Response::Use(Stimulus::Silence)).unwrap(); // -1
        g.respond(0, Response::Use(Stimulus::Object)).unwrap();
        assert_eq!(g.escapes[0].result, Some(true));
        g.close_escape();
        assert!(g.escapes.is_empty());
        assert_eq!((g.exposure, g.cells[0].unrest), (1, 1));
    }

    #[test]
    fn holding_the_door_buys_a_turn_and_the_exit_costs_exposure() {
        let mut g = loose("3947");
        let (at, mind) = (g.escapes[0].path.clone(), g.staff[0].mind);
        g.respond(0, Response::Hold).unwrap();
        assert_eq!(g.escapes[0].path, at);
        assert_eq!(g.staff[0].mind, mind - 1);
        assert!(g.respond(1, Response::Hold).is_err()); // or it could be held forever
        for t in 0..5 {
            // food and coming close do nothing to him
            let st = if t % 2 == 0 { Stimulus::Food } else { Stimulus::Approach };
            g.respond(1 - t % 2, Response::Use(st)).unwrap();
        }
        assert_eq!(g.escapes[0].result, Some(false));
        assert_eq!(g.exposure, 4); // 1 for the breach, 3 for his threat
    }

    #[test]
    fn a_test_costs_the_shift_and_there_is_one_a_shift() {
        let mut g = chamber_with("8840");
        g.end_test(); // nothing tried: free
        assert!(!g.chamber_used && g.staff[0].tested.is_none());
        g.assign(0, Some((0, Work::Tend))).unwrap();
        g.begin_test(0, 0).unwrap();
        g.stimulate(Stimulus::Food);
        g.end_test();
        assert!(g.begin_test(1, 0).is_err());
        let out = g.output;
        g.run_shift();
        assert_eq!(g.output, out); // no Tend this shift
        assert!(g.begin_test(1, 0).is_ok());
    }

    #[test]
    fn answering_twice_counts_across_tests_and_work() {
        let mut g = chamber_with("0731");
        g.stimulate(Stimulus::Sound);
        assert!(g.staff[0].gone.is_none());
        g.stimulate(Stimulus::Food);
        g.stimulate(Stimulus::Sound);
        assert_eq!(g.staff[0].gone.as_deref(), Some("answered twice"));
        assert!(g.test.as_ref().unwrap().done);
    }

    #[test]
    fn approaching_the_drink_takes_nerve() {
        let mut g = chamber_with("2301");
        g.cells[0].unrest = 2;
        g.stimulate(Stimulus::Approach);
        assert_eq!(g.cells[0].unrest, 0);
        g.staff[0].mind = 1;
        g.stimulate(Stimulus::Approach);
        assert_eq!(g.staff[0].gone.as_deref(), Some("accepted the drink"));
    }

    #[test]
    fn neighbours_stir_or_calm_each_other_overnight() {
        let mut g = game_with(&["8840", "3947"], Side::Bureau);
        g.cells[1].tended = true; // no ordinary drift
        g.end_day();
        assert_eq!(g.cells[1].unrest, 1);
        g.cells[1].room = 8; // out of reach
        g.cells[1].tended = true;
        g.end_day();
        assert_eq!(g.cells[1].unrest, 1);
        assert!(adjacent(0, 3) && adjacent(4, 5) && !adjacent(2, 3) && !adjacent(0, 4));
    }

    #[test]
    fn arrivals_are_a_choice() {
        let mut g = Game::new(5, Side::Bureau);
        g.end_day();
        g.end_day(); // day 3
        assert_eq!(g.offers.len(), 3);
        let (pick, pool) = (g.offers[1], g.pool.len());
        assert!(g.accept(1, 0).is_err()); // occupied
        g.accept(1, 7).unwrap();
        assert_eq!(g.cells[3].kind.id, pick);
        assert_eq!(g.cell_in(7), Some(3));
        assert_eq!(g.pool.len(), pool + 2); // the other two may come back
        assert!(g.offers.is_empty());
    }

    #[test]
    fn people_break_once_before_they_leave() {
        let mut resolute = 0;
        for seed in 0..200 {
            let mut g = Game::new(seed, Side::Bureau);
            g.staff[0].trait_ = Trait::Careful;
            g.hurt(0, 0, 9, Harm::Mind);
            assert!(g.staff[0].gone.is_none() && g.staff[0].mind > 0);
            assert_eq!(g.moments.len(), 1);
            let was = g.staff[0].strain.unwrap();
            resolute += (was == Strain::Resolute) as u32;
            g.hurt(0, 0, 9, Harm::Mind);
            if was == Strain::Resolute {
                assert!(g.staff[0].strain.is_some_and(|s| s != Strain::Resolute)); // not twice
                g.hurt(0, 0, 9, Harm::Mind);
            }
            assert_eq!(g.staff[0].gone.as_deref(), Some("broke down"));
        }
        assert!((25..80).contains(&resolute), "{resolute}");
    }

    #[test]
    fn rest_brings_people_back() {
        let mut g = Game::new(1, Side::Bureau);
        g.staff[0].strain = Some(Strain::Paranoid);
        g.staff[0].mind = g.staff[0].mind_max - 1;
        g.run_shift();
        assert_eq!(g.staff[0].strain, None);
    }

    #[test]
    fn friends_form_and_grieve() {
        let mut g = game_with(&["8840", "4418"], Side::Bureau);
        for si in 0..2 {
            g.assign(si, Some((0, Work::Tend))).unwrap();
        }
        for _ in 0..FRIENDSHIP {
            g.run_shift();
        }
        assert_eq!((g.staff[0].friend, g.staff[1].friend), (Some(1), Some(0)));
        g.staff[0].mind = 4;
        g.staff[0].trait_ = Trait::Careful;
        g.lose(1, "test");
        assert_eq!((g.staff[0].friend, g.staff[0].mind), (None, 2));
    }

    #[test]
    fn a_known_rule_stops_the_overnight_drift() {
        let mut g = game_with(&["3947", "5167"], Side::Bureau);
        g.cells[1].rule_known = true;
        g.end_day();
        assert_eq!(g.cells[0].unrest, 1);
        assert_eq!(g.cells[1].unrest, 0);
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
