//! Screens and keys. The same App runs in the terminal and in the browser.
//!
//! The main screen is a side view of the facility: a control room and a break room on top, three
//! containment floors below, and an elevator shaft on the right. Shifts are animated: staff walk
//! from the break room down the shaft to their rooms, then each room flashes with what happened.

mod menu;

use crate::archive::{Archive, SavedRun};
use crate::arrivals::{self, NEIGHBOURS};
use crate::chamber::{self, STIMULI};
use crate::data::{self, React, Work, WORKS};
use crate::frame::{meter, wrap, Color, Frame, H, W};
use crate::people::Strain;
use crate::game::{self, Game, Mood, Outcome, Response, Shift, Side, Tone, DAYS, EXPOSURE_MAX, STAT_MAX, STRIKES_MAX};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Tab,
    /// Leave the game from anywhere (Ctrl+C).
    Quit,
    Char(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Screen {
    Title { sel: usize },
    /// Who to work for (JOBS), before a new run.
    Side { sel: usize },
    Briefing { page: usize },
    /// The morning report and the note on the desk.
    Memo,
    Pause { sel: usize },
    Guide { page: usize },
    Options { sel: usize },
    Confirm { ask: menu::Ask, yes: bool },
    Credits,
    /// Everything filed over all runs.
    Archive { sel: usize },
    Main,
    /// Choose a staff member: for a room (cell) or from the roster (None).
    PickStaff { cell: Option<usize>, sel: usize },
    PickCell { staff: usize, sel: usize },
    PickWork { staff: usize, cell: usize, sel: usize },
    /// Choose who goes into the test chamber with a room's anomaly.
    PickTester { cell: usize, sel: usize },
    /// The test chamber (the session itself is in game.test).
    Test { sel: usize },
    Dossier { cell: usize },
    /// Someone breaks, or doesn't (game.moments, first one).
    Moment,
    /// Something is loose: who acts (roster position) and what they do (STIMULI, then Hold).
    Breach { who: usize, act: usize },
    /// Choose one of the sealed files, then a room for it (with the map cursor).
    Offers { sel: usize },
    Place { offer: usize },
    Shop { sel: usize },
    Reinforce { sel: usize },
    Log { scroll: usize },
    Over,
}

// ── Facility geometry ──
const TOP: usize = 2; // first row of the facility
const FLOOR_H: usize = 4; // border + 3 interior rows
const FLOORS: usize = 4; // control floor + 3 containment floors
const ROOM_W: usize = 25; // distance between room walls
const COLS: usize = 3;
const SHAFT_X: usize = 77; // where the elevator car runs
const BOTTOM: usize = TOP + FLOORS * FLOOR_H; // last border row (18)
const SLOTS: usize = (FLOORS - 1) * COLS; // containment rooms
const WALK_TICKS: u32 = 16;
const EFFECT_TICKS: u32 = 12;

fn floor_y(floor: usize) -> usize {
    TOP + floor * FLOOR_H
}

/// The containment room (cell slot) at a floor/column, if that position is one.
fn slot_at(floor: usize, col: usize) -> Option<usize> {
    if floor == 0 { None } else { Some((floor - 1) * COLS + col) }
}

fn slot_pos(slot: usize) -> (usize, usize) {
    (slot / COLS + 1, slot % COLS)
}

/// Where the k-th worker stands inside a room.
fn worker_spot(slot: usize, k: usize) -> (usize, usize) {
    let (floor, col) = slot_pos(slot);
    (col * ROOM_W + 1 + k * 12, floor_y(floor) + 2)
}

/// Where the k-th person waits in the break room.
fn break_spot(k: usize) -> (usize, usize) {
    (ROOM_W + 2 + (k % 6) * 8, TOP + 2 + k / 6)
}

struct Walker {
    path: Vec<(usize, usize)>,
}

struct Anim {
    before: Game,
    walkers: Vec<Walker>,
    tick: u32,
    after: Screen,
}

pub struct App {
    pub game: Option<Game>,
    screen: Screen,
    /// Room cursor: floor 0 = control (col 0) and break room (col 1); floors 1-3 = containment.
    cur: (usize, usize),
    seed: u64,
    note: Option<(String, Tone)>,
    anim: Option<Anim>,
    pub archive: Archive,
    /// The archive changed since it was last saved.
    dirty: bool,
    /// The run in progress, as it's saved.
    run: Option<SavedRun>,
    /// Where the guide, options and other side screens go back to.
    back: Screen,
    /// Frames of the main menu's background.
    clock: u32,
    /// This run is already in the records.
    recorded: bool,
    /// Where to go once the current breaches are dealt with.
    next: Screen,
    /// Frames left of the anomaly reacting in the chamber.
    pulse: u32,
    pub quit: bool,
}

impl App {
    pub fn new(seed: u64) -> Self {
        App { game: None, screen: Screen::Title { sel: 0 }, cur: (1, 0), seed, note: None, anim: None, archive: Archive::default(), dirty: false, run: None, back: Screen::Title { sel: 0 }, clock: 1, recorded: false, next: Screen::Main, pulse: 0, quit: false }
    }

    /// Reads what `unsaved` wrote: the archive, the options and any run in progress.
    pub fn load(&mut self, text: &str) {
        self.archive = Archive::load(text);
        self.run = SavedRun::load(text);
    }

    /// The save file's text, if it changed since the last call.
    pub fn unsaved(&mut self) -> Option<String> {
        std::mem::take(&mut self.dirty).then(|| self.archive.save() + &self.run.as_ref().map(|r| r.save()).unwrap_or_default())
    }

    /// Files what the run has learned; records it once it's over.
    fn update_archive(&mut self) {
        let Some(g) = &self.game else { return };
        self.dirty |= self.archive.file(g);
        if g.over.is_some() && !self.recorded {
            self.archive.finish(g);
            self.recorded = true;
            self.run = None;
            self.dirty = true;
        }
    }

    fn g(&mut self) -> &mut Game {
        self.game.as_mut().expect("no game")
    }

    fn roster(&self) -> Vec<usize> {
        self.game.as_ref().map(|g| g.active_staff().map(|(i, _)| i).collect()).unwrap_or_default()
    }

    fn works(&self) -> Vec<Work> {
        let side = self.game.as_ref().map(|g| g.side).unwrap_or(Side::Bureau);
        WORKS.iter().copied().filter(|w| *w != Work::Extract || side == Side::Collector).collect()
    }

    /// The cell under the cursor, if it's an occupied containment room.
    fn cursor_cell(&self) -> Option<usize> {
        self.game.as_ref()?.cell_in(slot_at(self.cur.0, self.cur.1)?)
    }

    pub fn animating(&self) -> bool {
        self.anim.is_some() || self.pulse > 0
    }

    /// Advances the shift animation one frame (about 70 ms). Returns whether it's still running.
    pub fn tick(&mut self) -> bool {
        self.pulse = self.pulse.saturating_sub(1);
        if let Some(a) = &mut self.anim {
            a.tick += 1;
            if a.tick >= WALK_TICKS + EFFECT_TICKS {
                self.finish_anim();
            }
        }
        self.animating()
    }

    fn finish_anim(&mut self) {
        if let Some(a) = self.anim.take() {
            self.go(a.after);
        }
    }

    /// Goes to a screen, unless a breach has to be dealt with first.
    fn go(&mut self, next: Screen) {
        let g = self.game.as_ref();
        if g.is_some_and(|g| !g.moments.is_empty()) {
            self.next = next;
            self.pulse = 14;
            self.screen = Screen::Moment;
        } else if g.is_some_and(|g| g.over.is_some()) {
            self.screen = Screen::Over;
        } else if g.is_some_and(|g| !g.escapes.is_empty()) {
            self.next = next;
            let who = self.first_ready();
            self.screen = Screen::Breach { who, act: 0 };
        } else {
            self.screen = next;
        }
    }

    /// The first person on the roster who can act on the breach.
    fn first_ready(&self) -> usize {
        let g = self.game.as_ref().unwrap();
        self.roster().iter().position(|si| g.can_respond(*si).is_ok()).unwrap_or(0)
    }

    fn key_breach(&mut self, k: Key, who: usize, act: usize) {
        let done = self.g().escapes.first().is_none_or(|e| e.result.is_some());
        if done {
            if matches!(k, Key::Enter | Key::Char(' ') | Key::Esc) {
                self.pulse = 0;
                self.g().close_escape();
                let next = std::mem::replace(&mut self.next, Screen::Main);
                self.go(next);
            }
            return;
        }
        let people = self.roster().len().max(1);
        let acts = STIMULI.len() + 1;
        let chosen = match k {
            Key::Left => {
                self.screen = Screen::Breach { who: (who + people - 1) % people, act };
                None
            }
            Key::Right | Key::Tab => {
                self.screen = Screen::Breach { who: (who + 1) % people, act };
                None
            }
            Key::Up => {
                self.screen = Screen::Breach { who, act: (act + acts - 1) % acts };
                None
            }
            Key::Down => {
                self.screen = Screen::Breach { who, act: (act + 1) % acts };
                None
            }
            Key::Enter | Key::Char(' ') => Some(act),
            Key::Char('h') => Some(STIMULI.len()),
            Key::Char(c) => STIMULI.iter().position(|s| s.key() == c),
            _ => None,
        };
        let Some(a) = chosen else { return };
        let Some(&si) = self.roster().get(who) else { return };
        let what = if a < STIMULI.len() { Response::Use(STIMULI[a]) } else { Response::Hold };
        match self.g().respond(si, what) {
            Ok(()) => {
                self.pulse = 6;
                let who = if self.g().escapes[0].result.is_some() { 0 } else { self.first_ready() };
                self.screen = Screen::Breach { who, act: a };
            }
            Err(e) => {
                self.screen = Screen::Breach { who, act: a };
                self.note = Some((e.to_string(), Tone::Bad));
            }
        }
    }

    /// The main menu has something moving in the background.
    pub fn idling(&self) -> bool {
        matches!(self.screen, Screen::Title { .. }) && self.archive.settings.animations
    }

    /// Moves that background one frame (about 400 ms). Returns whether to redraw.
    pub fn idle(&mut self) -> bool {
        self.clock += self.idling() as u32;
        self.idling()
    }

    /// Ends any animation at once.
    fn skip(&mut self) {
        self.finish_anim();
        self.pulse = 0;
    }

    pub fn key(&mut self, k: Key) {
        let k = match k {
            Key::Quit => {
                self.quit = true;
                return;
            }
            Key::Char(c) if c == ' ' || c.is_ascii_graphic() => Key::Char(c.to_ascii_lowercase()),
            Key::Char(_) => Key::Char('0'), // no key of ours, but it still counts as "any key"
            k => k,
        };
        // Keys that only skip an animation, or that open a menu, aren't part of the run.
        let skips = self.anim.is_some() || (self.screen == Screen::Moment && self.pulse > 0);
        let in_run = self.game.is_some() && !skips && !self.outside_run();
        let from_map = self.screen == Screen::Main;
        self.press(k);
        if !self.archive.settings.animations {
            self.skip();
        }
        if in_run && !(from_map && matches!(self.screen, Screen::Pause { .. } | Screen::Guide { .. })) {
            self.record(k);
        }
        self.update_archive();
    }

    fn press(&mut self, k: Key) {
        if self.anim.is_some() {
            self.finish_anim(); // any key skips the animation
            return;
        }
        self.note = None;
        match self.screen.clone() {
            Screen::Main => self.key_main(k),
            Screen::PickStaff { cell, sel } => {
                let roster = self.roster();
                let n = roster.len().max(1);
                match k {
                    Key::Up => self.screen = Screen::PickStaff { cell, sel: (sel + n - 1) % n },
                    Key::Down => self.screen = Screen::PickStaff { cell, sel: (sel + 1) % n },
                    Key::Enter | Key::Right => {
                        if let Some(&si) = roster.get(sel) {
                            self.screen = match cell {
                                Some(c) => Screen::PickWork { staff: si, cell: c, sel: 0 },
                                None => {
                                    let cur = self.g().staff[si].assign.map(|a| a.0).unwrap_or(0);
                                    Screen::PickCell { staff: si, sel: cur }
                                }
                            };
                        }
                    }
                    Key::Char('r') => {
                        if let Some(&si) = roster.get(sel) {
                            let _ = self.g().assign(si, None);
                            let name = self.g().staff[si].name.clone();
                            self.note = Some((format!("{name} will rest this shift."), Tone::Info));
                        }
                    }
                    Key::Esc | Key::Left | Key::Tab => self.screen = Screen::Main,
                    _ => {}
                }
            }
            Screen::PickTester { cell, sel } => {
                let roster = self.roster();
                let n = roster.len().max(1);
                match k {
                    Key::Up => self.screen = Screen::PickTester { cell, sel: (sel + n - 1) % n },
                    Key::Down => self.screen = Screen::PickTester { cell, sel: (sel + 1) % n },
                    Key::Enter | Key::Right | Key::Char(' ') => {
                        if let Some(&si) = roster.get(sel) {
                            match self.g().begin_test(si, cell) {
                                Ok(()) => self.screen = Screen::Test { sel: 0 },
                                Err(e) => self.note = Some((e.to_string(), Tone::Bad)),
                            }
                        }
                    }
                    Key::Esc | Key::Left | Key::Tab => self.screen = Screen::Main,
                    _ => {}
                }
            }
            Screen::Moment => {
                if self.pulse > 0 {
                    self.pulse = 0; // skips the wait
                } else if matches!(k, Key::Enter | Key::Char(' ') | Key::Esc) {
                    self.g().moments.remove(0);
                    let next = std::mem::replace(&mut self.next, Screen::Main);
                    self.go(next);
                }
            }
            Screen::Test { sel } => self.key_test(k, sel),
            Screen::Breach { who, act } => self.key_breach(k, who, act),
            Screen::PickCell { staff, sel } => {
                let n = self.g().cells.len() + 1; // last entry = rest
                match k {
                    Key::Up => self.screen = Screen::PickCell { staff, sel: (sel + n - 1) % n },
                    Key::Down => self.screen = Screen::PickCell { staff, sel: (sel + 1) % n },
                    Key::Enter | Key::Right => {
                        if sel == n - 1 {
                            let _ = self.g().assign(staff, None);
                            self.screen = Screen::Main;
                        } else {
                            self.screen = Screen::PickWork { staff, cell: sel, sel: 0 };
                        }
                    }
                    Key::Char('r') => {
                        let _ = self.g().assign(staff, None);
                        self.screen = Screen::Main;
                    }
                    Key::Esc | Key::Left => self.screen = Screen::Main,
                    _ => {}
                }
            }
            Screen::PickWork { staff, cell, sel } => {
                let works = self.works();
                let n = works.len();
                let mut chosen = None;
                match k {
                    Key::Up => self.screen = Screen::PickWork { staff, cell, sel: (sel + n - 1) % n },
                    Key::Down => self.screen = Screen::PickWork { staff, cell, sel: (sel + 1) % n },
                    Key::Enter | Key::Right => chosen = Some(works[sel]),
                    Key::Char(c) => chosen = works.iter().copied().find(|w| w.key() == c),
                    Key::Esc | Key::Left => self.screen = Screen::Main,
                    _ => {}
                }
                if let Some(w) = chosen {
                    match self.g().assign(staff, Some((cell, w))) {
                        Ok(()) => {
                            let name = self.g().staff[staff].name.clone();
                            let room = self.g().cells[cell].kind.name;
                            self.note = Some((format!("{name} → {} in {room}.", w.name()), Tone::Info));
                            self.screen = Screen::Main;
                        }
                        Err(e) => self.note = Some((e.to_string(), Tone::Bad)),
                    }
                }
            }
            Screen::Dossier { cell } => {
                let n = self.g().cells.len();
                match k {
                    Key::Left | Key::Up => self.screen = Screen::Dossier { cell: (cell + n - 1) % n },
                    Key::Right | Key::Down | Key::Tab => self.screen = Screen::Dossier { cell: (cell + 1) % n },
                    _ => self.screen = Screen::Main,
                }
            }
            Screen::Offers { sel } => {
                let n = self.g().offers.len().max(1);
                match k {
                    Key::Up | Key::Left => self.screen = Screen::Offers { sel: (sel + n - 1) % n },
                    Key::Down | Key::Right => self.screen = Screen::Offers { sel: (sel + 1) % n },
                    Key::Enter | Key::Char(' ') => {
                        let room = self.g().free_rooms()[0];
                        self.cur = slot_pos(room);
                        self.screen = Screen::Place { offer: sel };
                    }
                    _ => {}
                }
            }
            Screen::Place { offer } => match k {
                Key::Up | Key::Down | Key::Left | Key::Right => self.move_cursor(k),
                Key::Enter | Key::Char(' ') => match slot_at(self.cur.0, self.cur.1) {
                    Some(room) => match self.g().accept(offer, room) {
                        Ok(()) => {
                            let archive = self.archive.clone();
                            archive.brief(self.g());
                            self.screen = Screen::Shop { sel: 0 };
                        }
                        Err(e) => self.note = Some((e.to_string(), Tone::Bad)),
                    },
                    None => self.note = Some(("It needs a containment room, not this floor.".to_string(), Tone::Info)),
                },
                Key::Esc => self.screen = Screen::Offers { sel: offer },
                _ => {}
            },
            Screen::Shop { sel } => match k {
                Key::Up => self.screen = Screen::Shop { sel: (sel + 3) % 4 },
                Key::Down => self.screen = Screen::Shop { sel: (sel + 1) % 4 },
                Key::Enter | Key::Char(' ') => match sel {
                    0 => self.try_do(|g| g.hire()),
                    1 => self.try_do(|g| g.treat()),
                    2 => self.screen = Screen::Reinforce { sel: 0 },
                    _ => self.screen = Screen::Main,
                },
                Key::Char('h') => self.try_do(|g| g.hire()),
                Key::Char('t') => self.try_do(|g| g.treat()),
                Key::Esc | Key::Char('c') => self.screen = Screen::Main,
                _ => {}
            },
            Screen::Reinforce { sel } => {
                let n = self.g().cells.len();
                match k {
                    Key::Up => self.screen = Screen::Reinforce { sel: (sel + n - 1) % n },
                    Key::Down => self.screen = Screen::Reinforce { sel: (sel + 1) % n },
                    Key::Enter => {
                        self.try_do(|g| g.reinforce(sel));
                        self.screen = Screen::Shop { sel: 2 };
                    }
                    Key::Esc => self.screen = Screen::Shop { sel: 2 },
                    _ => {}
                }
            }
            Screen::Log { scroll } => match k {
                Key::Up => self.screen = Screen::Log { scroll: scroll + 1 },
                Key::Down => self.screen = Screen::Log { scroll: scroll.saturating_sub(1) },
                _ => self.screen = Screen::Main,
            },
            _ => self.key_menu(k),
        }
    }

    fn try_do(&mut self, f: impl FnOnce(&mut Game) -> Result<(), &'static str>) {
        if let Err(e) = f(self.g()) {
            self.note = Some((e.to_string(), Tone::Bad));
        }
    }

    fn key_test(&mut self, k: Key, sel: usize) {
        let n = STIMULI.len();
        if self.g().test.as_ref().is_none_or(|t| t.done) {
            if matches!(k, Key::Enter | Key::Esc | Key::Char(' ')) {
                self.leave_test();
            }
            return;
        }
        let chosen = match k {
            Key::Up => {
                self.screen = Screen::Test { sel: (sel + n - 1) % n };
                None
            }
            Key::Down => {
                self.screen = Screen::Test { sel: (sel + 1) % n };
                None
            }
            Key::Enter | Key::Char(' ') => Some(sel),
            Key::Esc => {
                self.leave_test();
                None
            }
            Key::Char(c) => STIMULI.iter().position(|s| s.key() == c),
            _ => None,
        };
        if let Some(i) = chosen {
            self.screen = Screen::Test { sel: i };
            self.g().stimulate(STIMULI[i]);
            self.pulse = 8;
        }
    }

    fn leave_test(&mut self) {
        self.pulse = 0;
        self.g().end_test();
        self.go(Screen::Main);
    }

    fn move_cursor(&mut self, k: Key) {
        let (floor, col) = self.cur;
        match k {
            Key::Up if floor > 0 => self.cur = (floor - 1, if floor == 1 { col.min(1) } else { col }),
            Key::Down if floor + 1 < FLOORS => self.cur = (floor + 1, col),
            Key::Left if col > 0 => self.cur = (floor, col - 1),
            Key::Right if col < if floor == 0 { 1 } else { COLS - 1 } => self.cur = (floor, col + 1),
            _ => {}
        }
    }

    fn key_main(&mut self, k: Key) {
        let floor = self.cur.0;
        match k {
            Key::Up | Key::Down | Key::Left | Key::Right => self.move_cursor(k),
            Key::Enter => {
                if floor == 0 {
                    self.screen = Screen::PickStaff { cell: None, sel: 0 };
                } else if let Some(c) = self.cursor_cell() {
                    self.screen = Screen::PickStaff { cell: Some(c), sel: 0 };
                } else {
                    self.note = Some(("This room is sealed until the next arrival.".to_string(), Tone::Info));
                }
            }
            Key::Tab | Key::Char('s') => self.screen = Screen::PickStaff { cell: None, sel: 0 },
            Key::Char('d') | Key::Char('i') => {
                if let Some(c) = self.cursor_cell() {
                    self.screen = Screen::Dossier { cell: c };
                }
            }
            Key::Char('t') => match self.cursor_cell() {
                Some(_) if self.g().chamber_used => {
                    self.note = Some(("One test a shift. Run the shift first (Space).".to_string(), Tone::Info));
                }
                Some(c) => self.screen = Screen::PickTester { cell: c, sel: 0 },
                None => self.note = Some(("Pick a room with an anomaly in it to run a test.".to_string(), Tone::Info)),
            },
            Key::Char('l') => self.screen = Screen::Log { scroll: 0 },
            Key::Char('?') | Key::Char('h') => self.open(Screen::Guide { page: 0 }),
            Key::Char(' ') | Key::Char('n') => self.run_shift(),
            Key::Esc | Key::Char('q') => self.screen = Screen::Pause { sel: 0 },
            _ => {}
        }
    }

    fn run_shift(&mut self) {
        let before = self.game.clone().unwrap();
        // Who walks where: assigned staff leave the break room for their room.
        let mut walkers = Vec::new();
        let mut per_room = [0usize; SLOTS];
        for (k, (_, s)) in before.active_staff().enumerate() {
            let Some((ci, _)) = s.assign else { continue };
            if s.lost_next || s.tested.is_some() || ci >= SLOTS {
                continue;
            }
            let from = break_spot(k);
            let to = worker_spot(before.cells[ci].room, per_room[ci]);
            per_room[ci] += 1;
            walkers.push(Walker { path: walk_path(from, to) });
        }
        let day = before.day;
        self.g().run_shift();
        let g = self.game.as_ref().unwrap();
        let after = if g.day != day {
            if self.archive.settings.story { Screen::Memo } else { self.morning() }
        } else {
            Screen::Main
        };
        self.anim = Some(Anim { before, walkers, tick: 0, after });
    }

    // ───────────────────────────── drawing ─────────────────────────────

    pub fn render(&self) -> Frame {
        let mut f = Frame::new();
        if let Some(a) = &self.anim {
            self.draw_anim(&mut f, a);
            return f;
        }
        match &self.screen {
            Screen::Title { sel } => self.draw_title(&mut f, *sel),
            Screen::Archive { sel } => self.draw_archive(&mut f, *sel),
            Screen::Over => self.draw_over(&mut f),
            Screen::Side { sel } => self.draw_side(&mut f, *sel),
            Screen::Briefing { page } => self.draw_briefing(&mut f, *page),
            Screen::Memo => self.draw_memo(&mut f),
            Screen::Guide { page } => self.draw_guide(&mut f, *page),
            Screen::Options { sel } => self.draw_options(&mut f, *sel),
            Screen::Confirm { ask, yes } => self.draw_confirm(&mut f, *ask, *yes),
            Screen::Credits => self.draw_credits(&mut f),
            Screen::Log { scroll } => self.draw_log(&mut f, *scroll),
            Screen::Dossier { cell } => self.draw_dossier(&mut f, *cell),
            Screen::Test { sel } => self.draw_test(&mut f, *sel),
            Screen::Offers { sel } => self.draw_offers(&mut f, *sel),
            s => {
                let g = self.game.as_ref().unwrap();
                self.draw_header(&mut f, g);
                let cursor = if matches!(s, Screen::Breach { .. }) { None } else { Some(self.cur) };
                draw_facility(&mut f, g, self.works(), cursor, true, None, 0);
                match s {
                    Screen::Place { offer } => self.draw_place(&mut f, *offer),
                    Screen::Breach { who, act } => self.draw_breach(&mut f, *who, *act),
                    _ => self.draw_log_tail(&mut f, g),
                }
                match s {
                    Screen::Place { .. } | Screen::Breach { .. } => {}
                    Screen::Moment => self.draw_moment(&mut f),
                    Screen::Pause { sel } => self.draw_pause(&mut f, *sel),
                    Screen::PickStaff { cell, sel } => self.draw_pick_staff(&mut f, *cell, *sel),
                    Screen::PickTester { cell, sel } => self.draw_pick_tester(&mut f, *cell, *sel),
                    Screen::PickCell { staff, sel } => self.draw_pick_cell(&mut f, *staff, *sel),
                    Screen::PickWork { staff, cell, sel } => self.draw_pick_work(&mut f, *staff, *cell, *sel),
                    Screen::Shop { sel } => self.draw_shop(&mut f, *sel),
                    Screen::Reinforce { sel } => self.draw_reinforce(&mut f, *sel),
                    _ => self.draw_hint(&mut f),
                }
            }
        }
        if let Some((msg, tone)) = &self.note {
            f.put_w(0, H - 1, W, &format!(" {msg}"), tone_color(*tone));
        }
        f
    }

    fn draw_hint(&self, f: &mut Frame) {
        let room = match (self.cur.0, self.cursor_cell()) {
            (0, _) => " Enter roster",
            (_, Some(_)) => " Enter assign · t test · d file",
            _ => " sealed",
        };
        let hint = format!("{room} · Tab staff · Space shift · l log · Esc menu");
        debug_assert!(hint.chars().count() <= W, "hint too long: {hint}");
        f.put_w(0, H - 1, W, &hint, Color::Dim);
    }

    fn draw_anim(&self, f: &mut Frame, a: &Anim) {
        if a.tick < WALK_TICKS {
            // Walking: the facility before the shift, staff on their way.
            self.draw_header(f, &a.before);
            draw_facility(f, &a.before, self.works(), None, false, None, a.tick);
            let walking: Vec<(usize, usize)> = a
                .walkers
                .iter()
                .map(|w| {
                    let step = ((w.path.len() - 1) as u32 * a.tick / (WALK_TICKS - 2)).min(w.path.len() as u32 - 1);
                    w.path[step as usize]
                })
                .collect();
            for (x, y) in walking {
                f.put(x, y, "☺", Color::Gold);
            }
            f.put_w(0, H - 1, W, &format!(" {} shift · staff heading to their rooms… (any key skips)", a.before.shift.name().to_lowercase()), Color::Dim);
        } else {
            // Results: rooms flash with what happened.
            let g = self.game.as_ref().unwrap();
            self.draw_header(f, g);
            let t = a.tick - WALK_TICKS;
            draw_facility(f, g, self.works(), None, true, Some(&g.events), t);
            self.draw_log_tail(f, g);
            f.put_w(0, H - 1, W, " (any key skips)", Color::Dim);
        }
    }

    fn draw_header(&self, f: &mut Frame, g: &Game) {
        let shift_col = if g.shift == Shift::Night { Color::Violet } else { Color::Gold };
        let mut x = f.put(1, 0, "REACH BRANCH", Color::Gold);
        x = f.put(x, 0, " │ ", Color::Dim);
        x = f.put(x, 0, g.side.branch(), Color::Text);
        x = f.put(x, 0, " │ ", Color::Dim);
        x = f.put(x, 0, &format!("Day {}/{} · ", g.day.min(DAYS), DAYS), Color::Text);
        f.put(x, 0, &format!("{} shift", g.shift.name()), shift_col);

        let q = g.quota();
        let out_col = if g.output >= q { Color::Green } else { Color::Text };
        let mut x = f.put(1, 1, &format!("{} {}/{}", g.side.output(), g.output, q), out_col);
        x = f.put(x, 1, &format!("  Funds {}", g.funds), Color::Text);
        x = f.put(x, 1, "  Exposure ", Color::Text);
        let ex_col = if g.exposure >= 7 { Color::Red } else if g.exposure >= 4 { Color::Gold } else { Color::Text };
        x = f.put(x, 1, &format!("{} {}/{}", meter(g.exposure, EXPOSURE_MAX, 10), g.exposure, EXPOSURE_MAX), ex_col);
        x = f.put(x, 1, "  Strikes ", Color::Text);
        let strikes: String = (0..STRIKES_MAX).map(|i| if i < g.strikes { '✕' } else { '·' }).collect();
        f.put(x, 1, &strikes, if g.strikes > 0 { Color::Red } else { Color::Dim });
    }

    fn draw_log_tail(&self, f: &mut Frame, g: &Game) {
        let rows = H - 2 - BOTTOM; // between the facility and the hint line
        let log: Vec<&(String, Tone)> = g.log.iter().rev().take(rows).collect();
        for (i, (t, tone)) in log.iter().rev().enumerate() {
            f.put_w(1, BOTTOM + 1 + i, W - 2, t, tone_color(*tone));
        }
    }

    fn staff_row(&self, f: &mut Frame, g: &Game, si: usize, x: usize, y: usize, sel: bool) {
        let s = &g.staff[si];
        f.put(x, y, if sel { "▸" } else { " " }, Color::Gold);
        f.put_w(x + 1, y, 17, &s.name, if sel { Color::Bright } else { Color::Text });
        match s.strain {
            Some(st) => f.put_w(x + 17, y, 9, st.name(), strain_color(st)),
            None => f.put_w(x + 18, y, 8, s.trait_.name(), Color::Dim),
        }
        let bc = if s.body <= 1 { Color::Red } else { Color::Text };
        let mc = if s.mind <= 1 { Color::Red } else { Color::Text };
        let mut cx = f.put(x + 26, y, "B", Color::Dim);
        cx = f.put(cx, y, &meter(s.body, STAT_MAX, STAT_MAX), bc);
        cx = f.put(cx, y, " M", Color::Dim);
        cx = f.put(cx, y, &meter(s.mind, STAT_MAX, STAT_MAX), mc);
        let (job, col) = if s.tested.is_some() {
            ("tested".to_string(), Color::Violet)
        } else if s.lost_next {
            ("lost hours".to_string(), Color::Red)
        } else {
            match s.assign {
                Some((ci, w)) => (format!("{} #{}", w.short(), g.cells[ci].kind.id), Color::Blue),
                None => ("rest".to_string(), Color::Dim),
            }
        };
        f.put(cx + 1, y, &job, col);
        if s.host {
            f.put(cx + 12, y, "host", Color::Red);
        } else if let Some(fr) = s.friend {
            f.put(cx + 12, y, &format!("♥{}", g.staff[fr].name.split(' ').next().unwrap_or("")), Color::Violet);
        }
        if sel {
            f.highlight(x, y, 66);
        }
    }

    fn draw_pick_staff(&self, f: &mut Frame, cell: Option<usize>, sel: usize) {
        let g = self.game.as_ref().unwrap();
        let roster = self.roster();
        let title = match cell {
            Some(c) => format!("Who works in {}?", g.cells[c].kind.name),
            None => "Staff roster".to_string(),
        };
        f.panel(5, 4, 70, roster.len() + 4, &title, Color::Gold);
        for (pos, &si) in roster.iter().enumerate() {
            self.staff_row(f, g, si, 7, 6 + pos, pos == sel);
        }
        let hint = if cell.is_some() { " ↑↓ choose · Enter pick work · r rest · Esc back" } else { " ↑↓ choose · Enter assign · r rest · Esc back" };
        f.put_w(0, H - 1, W, hint, Color::Dim);
    }

    fn draw_pick_tester(&self, f: &mut Frame, cell: usize, sel: usize) {
        let g = self.game.as_ref().unwrap();
        let roster = self.roster();
        let c = &g.cells[cell];
        f.panel(5, 4, 70, roster.len() + 7, &format!("Test {}: who goes in?", c.kind.name), Color::Violet);
        for (pos, &si) in roster.iter().enumerate() {
            self.staff_row(f, g, si, 7, 6 + pos, pos == sel);
        }
        let y = 7 + roster.len();
        f.put(8, y, "It takes their whole shift. Right now it is ", Color::Dim);
        f.put(52, y, c.mood().name(), mood_color(c.mood()));
        f.put(8, y + 1, "Some findings only show when it's angry. A full bar is a breach.", Color::Dim);
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter start the test · Esc back", Color::Dim);
    }

    /// The chamber: the anomaly behind glass on the left, what to try on the right, the notes below.
    fn draw_test(&self, f: &mut Frame, sel: usize) {
        let Some(g) = &self.game else { return };
        let Some(t) = &g.test else { return };
        let c = &g.cells[t.cell];
        let k = c.kind;
        let p = chamber::profile(k.id);
        let mood = c.mood();
        let mcol = mood_color(mood);
        self.draw_header(f, g);

        // The glass box
        let rose = self.pulse > 0 && t.last > 0;
        let fell = self.pulse > 0 && t.last < 0;
        let glass = if rose && self.pulse % 2 == 0 { Color::Red } else if fell { Color::Green } else { Color::Dim };
        f.panel(1, 2, 40, 12, &format!("#{} {}", k.id, k.name), glass);
        let shake = if rose { [0, 1, 2, 1][(self.pulse % 4) as usize] } else { 1 };
        let top = 4 + (6 - p.art.len()) / 2;
        for (i, l) in p.art.iter().enumerate() {
            f.put(4 + shake, top + i, l, if rose { Color::Red } else if fell { Color::Green } else { mcol });
        }
        for y in 4..10 {
            f.put(25, y, "┊", Color::Dim);
        }
        let s = &g.staff[t.staff];
        let first = s.name.split(' ').next().unwrap_or("");
        if s.gone.is_none() {
            f.put(28, 6, &format!("☺ {first}"), if s.body <= 1 || s.mind <= 1 { Color::Red } else { Color::Bright });
            let x = f.put(28, 7, "B", Color::Dim);
            f.put(x, 7, &meter(s.body, STAT_MAX, STAT_MAX), if s.body <= 1 { Color::Red } else { Color::Text });
            let x = f.put(28, 8, "M", Color::Dim);
            f.put(x, 8, &meter(s.mind, STAT_MAX, STAT_MAX), if s.mind <= 1 { Color::Red } else { Color::Text });
        } else {
            f.put(28, 6, "(empty)", Color::Dim);
        }
        // Mood: each step of unrest in the color of the mood it stands for
        let mut x = f.put(4, 11, "Mood ", Color::Dim);
        for step in 1..=c.limit() {
            let col = if step + 2 >= c.limit() { Color::Red } else if step == 1 && c.limit() > 4 { Color::Green } else { Color::Gold };
            x = f.put(x, 11, if step <= c.unrest { "▰" } else { "▱" }, if step <= c.unrest { col } else { Color::Dim });
        }
        x = f.put(x + 1, 11, mood.name(), mcol);
        f.put(x + 1, 11, "▰ full = breach", Color::Dim);
        f.put(4, 12, &format!("{} left to try", t.left), if t.left <= 2 { Color::Gold } else { Color::Dim });

        // Stimuli
        f.put(44, 2, "TRY", Color::Gold);
        for (i, st) in STIMULI.iter().enumerate() {
            let y = 3 + i;
            let on = i == sel && !t.done;
            f.put(44, y, if on { "▸" } else { " " }, Color::Gold);
            f.put(46, y, &format!("[{}] {:<9}", st.key(), st.name()), if on { Color::Bright } else { Color::Text });
            let (word, col) = stimulus_word(c, i);
            let worn = p.effects[i].0 < 0 && t.uses[i] as i8 >= -p.effects[i].0;
            if worn {
                f.put(60, y, "used to it now", Color::Dim);
            } else {
                f.put(60, y, word, col);
            }
            if on {
                f.highlight(44, y, 35);
            }
        }
        // Findings
        let mut x = f.put(44, 10, "FINDINGS ", Color::Gold);
        for (n, found) in c.found.iter().enumerate() {
            let col = if *found { if n < 2 { Color::Green } else { Color::Violet } } else { Color::Dim };
            x = f.put(x, 10, if *found { "◆ " } else { "◇ " }, col);
        }
        let tip = if c.rule_known {
            ("Its rule is known. Nothing left to prove.", Color::Green)
        } else if !c.found[2] || !c.found[3] {
            if mood == Mood::Angry {
                ("Angry: try something new on it now.", Color::Violet)
            } else {
                ("The last two need it angry.", Color::Dim)
            }
        } else {
            ("Try more kinds of stimulus.", Color::Dim)
        };
        f.put_w(44, 11, 36, tip.0, tip.1);
        if k.nocturnal && g.shift == Shift::Night {
            f.put(44, 12, "☾ Night: what did nothing now angers.", Color::Violet);
        }

        // Notes
        f.hline(14, Color::Dim);
        let mut lines: Vec<(String, Tone)> = Vec::new();
        for (text, tone) in &t.lines {
            for l in wrap(text, W - 4) {
                lines.push((l, *tone));
            }
        }
        if lines.is_empty() {
            lines.push((format!("{first} closes the door. {}", k.blurb.split(". ").next().unwrap_or("").trim_end_matches('.')) + ".", Tone::Info));
        }
        let rows = H - 1 - 15;
        let start = lines.len().saturating_sub(rows);
        for (i, (l, tone)) in lines[start..].iter().enumerate() {
            f.put(2, 15 + i, l, tone_color(*tone));
        }
        let hint = if t.done { " The test is over. Enter: back to the branch" } else { " ↑↓ or letter to choose · Enter try it · Esc stop here" };
        f.put_w(0, H - 1, W, hint, if t.done { Color::Gold } else { Color::Dim });
    }

    fn draw_pick_cell(&self, f: &mut Frame, staff: usize, sel: usize) {
        let g = self.game.as_ref().unwrap();
        let n = g.cells.len() + 1;
        f.panel(10, 4, 60, n + 4, &format!("Send {} to…", g.staff[staff].name), Color::Gold);
        for (i, c) in g.cells.iter().enumerate() {
            let y = 6 + i;
            f.put_w(13, y, 54, &format!("{} #{} {}   unrest {}/{}", data::icon(c.kind.id), c.kind.id, c.kind.name, c.unrest, c.limit()), if i == sel { Color::Bright } else { Color::Text });
            if i == sel {
                f.put(12, y, "▸", Color::Gold);
                f.highlight(12, y, 56);
            }
        }
        let y = 6 + g.cells.len();
        f.put(13, y, "The break room (rest: recover Body and Mind)", if sel == n - 1 { Color::Bright } else { Color::Dim });
        if sel == n - 1 {
            f.put(12, y, "▸", Color::Gold);
            f.highlight(12, y, 56);
        }
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter next · r rest · Esc back", Color::Dim);
    }

    fn draw_pick_work(&self, f: &mut Frame, staff: usize, cell: usize, sel: usize) {
        let g = self.game.as_ref().unwrap();
        let c = &g.cells[cell];
        let works = self.works();
        f.panel(8, 4, 64, works.len() + 7, &format!("{} → {}", g.staff[staff].name, c.kind.name), Color::Gold);
        for (i, w) in works.iter().enumerate() {
            let y = 6 + i;
            let known = if c.known[w.index()] { game::react_word(c.kind.react[w.index()]) } else { "unknown" };
            let col = if c.known[w.index()] { react_color(c.kind.react[w.index()]) } else { Color::Dim };
            f.put(11, y, &format!("[{}] {:<8}", w.key(), w.name()), if i == sel { Color::Bright } else { Color::Text });
            f.put(26, y, w.help(), Color::Dim);
            f.put(61, y, known, col);
            if i == sel {
                f.put(10, y, "▸", Color::Gold);
                f.highlight(10, y, 61);
            }
        }
        if c.kind.nocturnal {
            f.put(11, 7 + works.len(), "☾ Worse at night: harmless work turns dangerous on the night shift.", Color::Violet);
        }
        f.put_w(0, H - 1, W, " ↑↓ or letter to choose · Enter confirm · Esc back", Color::Dim);
    }

    /// Someone's Mind has run out. A pause, then how they take it.
    fn draw_moment(&self, f: &mut Frame) {
        let Some(m) = self.game.as_ref().and_then(|g| g.moments.first()) else { return };
        let first = m.name.split(' ').next().unwrap_or("");
        let waiting = self.pulse > 0;
        let col = if waiting { Color::Text } else { strain_color(m.strain) };
        f.panel(10, 7, 60, 9, &m.name, col);
        f.put(13, 9, &format!("{first} has reached the end of their rope{}", ".".repeat(((14 - self.pulse.min(14)) / 4 + 1) as usize)), Color::Text);
        if !waiting {
            f.put(13, 11, &m.strain.name().to_uppercase(), col);
            for (i, l) in wrap(&m.strain.moment().replace("{w}", first), 54).iter().take(2).enumerate() {
                f.put(13, 12 + i, l, Color::Bright);
            }
            f.put_w(0, H - 1, W, &format!(" {}", m.strain.effect()), Color::Dim);
            f.put(66, H - 1, "Enter: go on", Color::Gold);
        } else {
            f.put_w(0, H - 1, W, "", Color::Dim);
        }
    }

    /// The loose anomaly on the map, and what to do about it underneath.
    fn draw_breach(&self, f: &mut Frame, who: usize, act: usize) {
        let g = self.game.as_ref().unwrap();
        let Some(e) = g.escapes.first() else { return };
        let c = &g.cells[e.cell];
        let k = c.kind;
        if let Some(&(floor, col)) = e.path.first() {
            // the rest of its way out, then the room it's in
            for &(fl, co) in e.path.iter().skip(1) {
                let x = if fl == 0 && co == 1 { COLS * ROOM_W - 3 } else { co * ROOM_W + ROOM_W - 3 };
                f.put(x, floor_y(fl) + 2, if fl == 0 { "«" } else if co < COLS - 1 { "»" } else { "↑" }, Color::Red);
            }
            room_border(f, col, floor, if self.pulse % 2 == 0 { Color::Red } else { Color::Bright });
            let (x, dy) = if floor == 0 && col == 1 { (COLS * ROOM_W - 16, 1) } else { (col * ROOM_W + 13, 2) };
            f.put_w(x, floor_y(floor) + dy, 12, &format!(" {0} LOOSE {0} ", data::icon(k.id)), Color::Red);
        }
        let y = BOTTOM + 1;
        let x = f.put(1, y, &format!("BREACH · {}  ", k.name), Color::Red);
        let x = f.put(x, y, "fury ", Color::Dim);
        let x = f.put(x, y, &meter(e.fury, e.fury_max, e.fury_max), Color::Red);
        if e.result.is_none() {
            let left = e.path.len();
            f.put(x + 2, y, &format!("{left} room{} from outside", if left == 1 { "" } else { "s" }), if left <= 2 { Color::Red } else { Color::Gold });
            let roster = self.roster();
            if let Some(&si) = roster.get(who.min(roster.len().saturating_sub(1))) {
                let s = &g.staff[si];
                let ready = g.can_respond(si).is_ok();
                let x = f.put(1, y + 1, "◂ ", Color::Gold);
                let x = f.put(x, y + 1, &s.name, if ready { Color::Bright } else { Color::Dim });
                let x = f.put(x, y + 1, " ▸ ", Color::Gold);
                let x = match s.strain {
                    Some(st) => f.put(x, y + 1, st.name(), strain_color(st)),
                    None => f.put(x, y + 1, s.trait_.name(), Color::Dim),
                };
                let x = f.put(x + 1, y + 1, "B", Color::Dim);
                let x = f.put(x, y + 1, &meter(s.body, STAT_MAX, STAT_MAX), if s.body <= 1 { Color::Red } else { Color::Text });
                let x = f.put(x + 1, y + 1, "M", Color::Dim);
                let x = f.put(x, y + 1, &meter(s.mind, STAT_MAX, STAT_MAX), if s.mind <= 1 { Color::Red } else { Color::Text });
                if !ready {
                    f.put(x + 2, y + 1, "out of breath this turn", Color::Dim);
                }
            }
            let mut x = 1;
            for (i, st) in STIMULI.iter().enumerate() {
                let (word, col) = stimulus_word(c, i);
                let mark = match word {
                    "?" => "?",
                    "calms it a lot" => "▼▼",
                    "calms it" => "▼",
                    "nothing" => "·",
                    "a test of nerve" => "!",
                    "angers it" => "▲",
                    _ => "▲▲",
                };
                let label = format!("[{}]{}", st.key(), st.name());
                let start = x;
                x = f.put(x, y + 2, &label, if e.last == Some(*st) { Color::Dim } else if act == i { Color::Bright } else { Color::Text });
                x = f.put(x, y + 2, mark, col);
                if act == i {
                    f.highlight(start, y + 2, x - start);
                }
                x += 1;
            }
            let start = x;
            x = f.put(x, y + 2, "[h]Hold", if e.held { Color::Dim } else if act == STIMULI.len() { Color::Bright } else { Color::Text });
            if act == STIMULI.len() {
                f.highlight(start, y + 2, x - start);
            }
        }
        let mut lines: Vec<(String, Tone)> = Vec::new();
        for (t, tone) in &e.lines {
            lines.extend(wrap(t, W - 3).into_iter().map(|l| (l, *tone)));
        }
        let rows = if e.result.is_some() { 4 } else { 2 };
        let start = lines.len().saturating_sub(rows);
        for (i, (l, tone)) in lines[start..].iter().enumerate() {
            f.put(1, H - 1 - rows + i, l, tone_color(*tone));
        }
        let hint = match e.result {
            Some(true) => " Contained. Enter: carry on",
            Some(false) => " It got out. Enter: carry on",
            None => " ←→ who · ↑↓ what · Enter do it · ▼ calms ▲ angers · Hold stops it but hurts",
        };
        f.put_w(0, H - 1, W, hint, if e.result.is_some() { Color::Gold } else { Color::Dim });
    }

    /// The archive: every anomaly on the left, the chosen file on the right.
    fn draw_archive(&self, f: &mut Frame, sel: usize) {
        let a = &self.archive;
        let x = f.put(2, 0, "THE ARCHIVE", Color::Gold);
        f.put(x + 2, 0, &format!("{}/{} findings filed · {} runs, {} won · best score {}", a.count(), Archive::total(), a.runs, a.wins, a.best), Color::Dim);
        f.hline(1, Color::Dim);
        for (i, k) in data::KINDS.iter().enumerate() {
            let y = 3 + i;
            let on = i == sel;
            f.put(1, y, if on { "▸" } else { " " }, Color::Gold);
            for (n, found) in a.found[i].iter().enumerate() {
                f.put(3 + n, y, if *found { "◆" } else { "◇" }, if !*found { Color::Dim } else if n < 2 { Color::Green } else { Color::Violet });
            }
            let name = if a.met(k.id) { format!("#{} {}", k.id, k.name.strip_prefix("The ").unwrap_or(k.name)) } else { "#???? not met yet".to_string() };
            f.put_w(9, y, 26, &name, if on { Color::Bright } else if a.met(k.id) { Color::Text } else { Color::Dim });
            if on {
                f.highlight(1, y, 34);
            }
        }
        let k = &data::KINDS[sel];
        if a.met(k.id) {
            let x = f.put(38, 3, &format!("{} ", data::icon(k.id)), threat_color(k.threat));
            f.put(x, 3, k.name, Color::Bright);
            let mut y = 4;
            for l in wrap(k.blurb, 40) {
                f.put(38, y, &l, Color::Dim);
                y += 1;
            }
            y += 1;
            for n in 0..game::FINDINGS {
                if a.found[sel][n] {
                    for (i, l) in wrap(&game::finding_text(k.id, n).replace("{w}", "the listener"), 38).iter().enumerate() {
                        f.put(38, y, if i == 0 { "◆" } else { " " }, if n < 2 { Color::Green } else { Color::Violet });
                        f.put(40, y, l, Color::Text);
                        y += 1;
                    }
                } else {
                    f.put(38, y, if n < 2 { "◇ test it further" } else { "◇ only shows when it's angry" }, Color::Dim);
                    y += 1;
                }
            }
            if a.closed(k.id) {
                y += 1;
                for l in wrap(&format!("Rule: {}", k.rule), 40) {
                    f.put(38, y, &l, Color::Bright);
                    y += 1;
                }
                f.put(38, y, "File closed: its work is known from day 1.", Color::Gold);
            }
        } else {
            f.put(38, 3, "Nothing on file.", Color::Dim);
            f.put(38, 5, "Test it in the chamber to start its file.", Color::Dim);
        }
        f.put_w(0, H - 1, W, " ↑↓ files · any other key back", Color::Dim);
    }

    fn draw_offers(&self, f: &mut Frame, sel: usize) {
        let g = self.game.as_ref().unwrap();
        self.draw_header(f, g);
        f.hline(2, Color::Dim);
        f.put(3, 3, "THREE SEALED FILES AT THE GATE", Color::Gold);
        f.put(36, 3, "You have to take one.", Color::Dim);
        for (i, id) in g.offers.iter().enumerate() {
            let k = data::kind(id);
            let y = 5 + i * 6;
            let on = i == sel;
            let letter = ['A', 'B', 'C'][i.min(2)];
            let title = if self.archive.met(id) { format!("File {letter} · the archive knows this one: {}", k.name) } else { format!("File {letter}") };
            f.panel(3, y, 74, 5, &title, if on { Color::Gold } else { Color::Dim });
            f.put(6, y + 1, &format!("Threat {}", k.threat), threat_color(k.threat));
            let mut info = format!("· containment {} {}", game::contain_name(k.contain), k.contain.symbol());
            if k.nocturnal {
                info.push_str(" · ☾ nocturnal");
            }
            let x = f.put(15, y + 1, &info, Color::Text);
            f.put(x + 1, y + 1, &format!("· pays {} funds", Game::bounty(k)), Color::Green);
            f.put(6, y + 2, "Escort's note:", Color::Dim);
            f.put(6, y + 3, arrivals::clue(id), if on { Color::Bright } else { Color::Text });
        }
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter take it, then pick its room", Color::Dim);
    }

    /// Under the map while placing an arrival: who it would live next to.
    fn draw_place(&self, f: &mut Frame, offer: usize) {
        let g = self.game.as_ref().unwrap();
        let Some(id) = g.offers.get(offer) else { return };
        let k = data::kind(id);
        let x = f.put(1, BOTTOM + 1, "Where does it go? ", Color::Gold);
        f.put(x, BOTTOM + 1, arrivals::clue(id), Color::Text);
        let room = slot_at(self.cur.0, self.cur.1);
        let mut y = BOTTOM + 2;
        match room {
            Some(r) if g.cell_in(r).is_none() => {
                let near: Vec<&game::Cell> = g.cells.iter().filter(|c| game::adjacent(c.room, r)).collect();
                if near.is_empty() {
                    f.put(1, y, "No neighbours. Quiet.", Color::Dim);
                }
                for c in near {
                    let x = f.put(1, y, &format!("Next to {} {}: ", data::icon(c.kind.id), c.kind.name), Color::Text);
                    let known: Vec<usize> = [Game::effect_between(k, c.kind), Game::effect_between(c.kind, k)].into_iter().flatten().filter(|i| g.seen[*i]).collect();
                    match known.first() {
                        Some(&i) => f.put(x, y, if NEIGHBOURS[i].effect > 0 { "they don't get along" } else { "a calming influence" }, if NEIGHBOURS[i].effect > 0 { Color::Red } else { Color::Green }),
                        None => f.put(x, y, "unknown", Color::Dim),
                    };
                    y += 1;
                }
            }
            _ => {
                f.put(1, y, "Pick an empty room.", Color::Dim);
            }
        }
        f.put_w(0, H - 1, W, " ←↑↓→ rooms · Enter put it here · Esc other files", Color::Dim);
    }

    fn draw_shop(&self, f: &mut Frame, sel: usize) {
        let g = self.game.as_ref().unwrap();
        f.panel(14, 5, 52, 11, &format!("Day {} begins · Funds {}", g.day, g.funds), Color::Gold);
        let items = [
            format!("Hire staff            {} funds", game::HIRE_COST),
            format!("Treat everyone        {} funds", game::TREAT_COST),
            format!("Reinforce a cell      {} funds", game::REINFORCE_COST),
            "Start the morning shift".to_string(),
        ];
        for (i, it) in items.iter().enumerate() {
            let y = 7 + i * 2;
            f.put(18, y, it, if i == sel { Color::Bright } else { Color::Text });
            if i == sel {
                f.put(17, y, "▸", Color::Gold);
                f.highlight(17, y, 46);
            }
        }
        f.put(18, 14, &format!("Today's quota: {} {}", g.quota(), g.side.output()), Color::Dim);
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter buy · Esc start the shift", Color::Dim);
    }

    fn draw_reinforce(&self, f: &mut Frame, sel: usize) {
        let g = self.game.as_ref().unwrap();
        f.panel(12, 4, 56, g.cells.len() + 4, "Reinforce which cell? (−2 unrest)", Color::Gold);
        for (i, c) in g.cells.iter().enumerate() {
            let y = 6 + i;
            f.put_w(15, y, 50, &format!("#{} {}   {}", c.kind.id, c.kind.name, meter(c.unrest, c.limit(), c.limit())), if i == sel { Color::Bright } else { Color::Text });
            if i == sel {
                f.put(14, y, "▸", Color::Gold);
                f.highlight(14, y, 52);
            }
        }
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter reinforce · Esc back", Color::Dim);
    }

    fn draw_dossier(&self, f: &mut Frame, cell: usize) {
        let Some(g) = &self.game else { return };
        self.draw_header(f, g);
        f.hline(2, Color::Dim);
        let c = &g.cells[cell];
        let k = c.kind;
        let x = f.put(2, 3, &format!("{} #{}  ", data::icon(k.id), k.id), Color::Dim);
        let x = f.put(x, 3, k.name, Color::Bright);
        f.put(x + 2, 3, c.mood().name(), mood_color(c.mood()));
        let src = if k.record { "B.A.C. compendium" } else { "written for this game" };
        let mut info = format!("Threat {} · containment {} {} · {src}", k.threat, game::contain_name(k.contain), k.contain.symbol());
        if k.nocturnal {
            info.push_str(" · ☾");
        }
        if c.breaches > 0 {
            info.push_str(&format!(" · breaches: {}", c.breaches));
        }
        f.put(2, 4, &info, Color::Dim);
        for (i, line) in wrap(k.blurb, 76).iter().take(2).enumerate() {
            f.put(2, 6 + i, line, Color::Text);
        }
        let seen: Vec<String> = NEIGHBOURS
            .iter()
            .enumerate()
            .filter(|(i, n)| g.seen[*i] && n.to == k.id)
            .map(|(_, n)| format!("{} {}", if n.effect > 0 { "angered by" } else { "calmed by" }, data::kind(n.from).name))
            .collect();
        if !seen.is_empty() {
            f.put_w(2, 8, 76, &format!("Next door: {}", seen.join(", ")), Color::Blue);
        }
        f.put(2, 9, &format!("WORK (research {}/{})", c.research.min(game::RESEARCH_STEPS[2]), game::RESEARCH_STEPS[2]), Color::Gold);
        for (row, w) in self.works().iter().enumerate() {
            let i = w.index();
            let (word, col) = if c.known[i] { (game::react_word(k.react[i]), react_color(k.react[i])) } else { ("unknown", Color::Dim) };
            f.put(4, 10 + row, w.name(), Color::Text);
            f.put(14, 10 + row, word, col);
        }
        f.put(42, 9, "TESTS", Color::Gold);
        for (i, st) in STIMULI.iter().enumerate() {
            let (word, col) = stimulus_word(c, i);
            f.put(44, 10 + i, st.name(), Color::Text);
            f.put(54, 10 + i, word, col);
        }
        f.put(2, 17, &format!("FINDINGS {}/{}", c.findings(), game::FINDINGS), Color::Gold);
        for n in 0..game::FINDINGS {
            let (mark, text, col) = if c.found[n] {
                ("◆", game::finding_text(k.id, n).replace("{w}", "the listener"), if n < 2 { Color::Text } else { Color::Violet })
            } else if n < 2 {
                ("◇", "Try more kinds of stimulus on it.".to_string(), Color::Dim)
            } else {
                ("◇", "Only shows when it's angry.".to_string(), Color::Dim)
            };
            f.put(4, 18 + n, &format!("{mark} {text}"), col);
        }
        if c.rule_known {
            for (i, line) in wrap(&format!("Rule: {}", k.rule), 76).iter().take(2).enumerate() {
                f.put(2, 22 + i, line, Color::Bright);
            }
        }
        f.put_w(0, H - 1, W, " ←→ other files · any other key back", Color::Dim);
    }

    fn draw_log(&self, f: &mut Frame, scroll: usize) {
        let Some(g) = &self.game else { return };
        f.put(1, 0, "SHIFT LOG", Color::Gold);
        f.hline(1, Color::Dim);
        let mut lines: Vec<(String, Tone)> = Vec::new();
        for (t, tone) in &g.log {
            for l in wrap(t, W - 3) {
                lines.push((l, *tone));
            }
        }
        let rows = H - 3;
        let end = lines.len().saturating_sub(scroll.min(lines.len().saturating_sub(rows)));
        let start = end.saturating_sub(rows);
        for (i, (t, tone)) in lines[start..end].iter().enumerate() {
            f.put(1, 2 + i, t, tone_color(*tone));
        }
        f.put_w(0, H - 1, W, " ↑↓ scroll · any other key back", Color::Dim);
    }
}

/// Draws the cutaway facility. `cursor` highlights a room; `show_staff` puts workers in their rooms;
/// `events` makes rooms flash (frame `t`).
fn draw_facility(f: &mut Frame, g: &Game, works: Vec<Work>, cursor: Option<(usize, usize)>, show_staff: bool, events: Option<&[(usize, Outcome)]>, t: u32) {
    let wall = Color::Dim;
    // Vertical walls per floor (x positions); floor 0 has one wide break room.
    let walls = |floor: usize| -> Vec<usize> { if floor == 0 { vec![0, ROOM_W, COLS * ROOM_W] } else { (0..=COLS).map(|c| c * ROOM_W).collect() } };
    let right = COLS * ROOM_W; // 75
    let shaft_r = W - 1; // 79
    for floor in 0..FLOORS {
        let y0 = floor_y(floor);
        for y in y0 + 1..y0 + FLOOR_H {
            for x in walls(floor) {
                f.put(x, y, "┃", wall);
            }
            f.put(shaft_r, y, "┃", wall);
            f.put(SHAFT_X - 1, y, "│", Color::Dim);
            f.put(SHAFT_X + 1, y, "│", Color::Dim);
        }
    }
    // Horizontal floors with proper junctions.
    for row in 0..=FLOORS {
        let y = floor_y(row);
        let full = row == 0 || row == FLOORS; // top and bottom cross the shaft
        let end = if full { shaft_r } else { right };
        for x in 0..=end {
            let up = row > 0 && (walls(row - 1).contains(&x) || (x == shaft_r));
            let down = row < FLOORS && (walls(row).contains(&x) || (x == shaft_r));
            let left = x > 0;
            let rightc = x < end;
            let ch = junction(up, down, left, rightc);
            f.put(x, y, &ch.to_string(), wall);
        }
        if !full {
            // the shaft opening on each floor
            f.put(SHAFT_X - 1, y, "│", Color::Dim);
            f.put(SHAFT_X + 1, y, "│", Color::Dim);
            f.put(shaft_r, y, "┃", wall);
        }
    }
    f.put(SHAFT_X, TOP + 1, "▲", Color::Dim);
    f.put(SHAFT_X, BOTTOM - 1, "▼", Color::Dim);

    // Control room
    let y0 = floor_y(0);
    f.put(2, y0 + 1, "CONTROL", Color::Gold);
    f.put(2, y0 + 2, &format!("{} · {}", g.side.output(), if g.shift == Shift::Night { "night" } else { "day" }), Color::Dim);
    f.put(2, y0 + 3, &format!("◉ {} staff", g.active_staff().count()), Color::Dim);
    // Break room: whoever rests (or everyone, while walking out)
    f.put(ROOM_W + 2, y0 + 1, "BREAK ROOM", Color::Gold);
    let mut k = 0;
    for (_, s) in g.active_staff() {
        let resting = s.tested.is_none() && (s.assign.is_none() || s.lost_next);
        if show_staff && !resting {
            continue;
        }
        if !show_staff && !resting {
            k += 1; // their spot is empty: they're walking
            continue;
        }
        let (x, y) = break_spot(k);
        if y < y0 + FLOOR_H {
            let first: String = s.name.split(' ').next().unwrap_or("").chars().take(6).collect();
            f.put(x, y, &format!("☺{first}"), if s.lost_next { Color::Red } else { s.strain.map_or(Color::Text, strain_color) });
        }
        k += 1;
    }

    // Containment rooms
    for slot in 0..SLOTS {
        let (floor, col) = slot_pos(slot);
        let x0 = col * ROOM_W + 1;
        let y0 = floor_y(floor);
        let cell = g.cell_in(slot);
        let Some(c) = cell.map(|ci| &g.cells[ci]) else {
            for y in y0 + 1..y0 + FLOOR_H {
                f.put(x0, y, &"░".repeat(ROOM_W - 1), Color::Dim);
            }
            f.put(x0 + 6, y0 + 2, "    sealed    ", Color::Dim);
            continue;
        };
        let k = c.kind;
        let name = k.name.strip_prefix("The ").unwrap_or(k.name);
        let tcol = threat_color(k.threat);
        let mut x = f.put(x0, y0 + 1, &format!("{} ", data::icon(k.id)), tcol);
        x = f.put(x, y0 + 1, &format!("#{} ", k.id), Color::Dim);
        let room = x0 + ROOM_W - 1;
        let name_w = room.saturating_sub(x + if k.nocturnal { 2 } else { 0 });
        f.put_w(x, y0 + 1, name_w, name, Color::Text);
        if k.nocturnal {
            f.put(room - 1, y0 + 1, "☾", Color::Violet);
        }
        // workers
        if show_staff {
            let workers: Vec<(String, &str, Color)> = g
                .active_staff()
                .filter_map(|(_, s)| {
                    let job = match (s.tested, s.assign) {
                        (Some(ci), _) => (ci, "Test"),
                        (None, Some((ci, w))) if !s.lost_next => (ci, w.short()),
                        _ => return None,
                    };
                    (Some(job.0) == cell).then(|| {
                        let weak = s.body <= 1 || s.mind <= 1;
                        (s.name.clone(), job.1, if weak { Color::Red } else { s.strain.map_or(Color::Bright, strain_color) })
                    })
                })
                .collect();
            for (i, (n, w, col)) in workers.iter().take(2).enumerate() {
                let first: String = n.split(' ').next().unwrap_or("").chars().take(6).collect();
                let (wx, wy) = worker_spot(slot, i);
                let cx = f.put(wx, wy, &format!("☺{first}"), *col);
                f.put(cx, wy, &format!("·{w}"), if *w == "Test" { Color::Violet } else { Color::Blue });
            }
            if workers.len() > 2 {
                f.put(x0 + 22, y0 + 2, &format!("+{}", workers.len() - 2), Color::Blue);
            }
        }
        // unrest and known reactions
        let mcol = if c.unrest == 0 { Color::Dim } else { mood_color(c.mood()) };
        let mut x = f.put(x0, y0 + 3, &meter(c.unrest, c.limit(), c.limit()), mcol);
        x += 1;
        for w in &works {
            let i = w.index();
            let (mark, col) = if !c.known[i] {
                ('?', Color::Dim)
            } else {
                match k.react[i] {
                    React::Good => ('✓', Color::Green),
                    React::Neutral => ('·', Color::Text),
                    React::Bad => ('✗', Color::Red),
                    React::Refuse => ('!', Color::Gold),
                }
            };
            x = f.put(x, y0 + 3, &w.key().to_ascii_uppercase().to_string(), Color::Dim);
            x = f.put(x, y0 + 3, &mark.to_string(), col);
        }
        if c.rule_known {
            f.put(room - 1, y0 + 3, "◆", Color::Gold);
        }
        // flashes after a shift
        if let Some(events) = events {
            let worst = events.iter().filter(|(ci, _)| Some(*ci) == cell).map(|(_, o)| *o).max_by_key(|o| match o {
                Outcome::Neutral => 0,
                Outcome::Good => 1,
                Outcome::Bad => 2,
                Outcome::Breach => 3,
            });
            if let Some(o) = worst {
                let on = t % 4 < 2;
                match o {
                    Outcome::Breach if on => {
                        for y in y0 + 1..y0 + FLOOR_H {
                            f.put(x0, y, &"▓".repeat(ROOM_W - 1), Color::Red);
                        }
                        f.put(x0 + 8, y0 + 2, " BREACH ", Color::Bright);
                    }
                    Outcome::Breach => room_border(f, col, floor, Color::Red),
                    Outcome::Bad => room_border(f, col, floor, if on { Color::Red } else { Color::Dim }),
                    Outcome::Good => room_border(f, col, floor, if on { Color::Green } else { Color::Dim }),
                    Outcome::Neutral => {}
                }
            }
        }
    }
    if let Some((floor, col)) = cursor {
        let col = if floor == 0 { col.min(1) } else { col };
        room_border(f, col, floor, Color::Gold);
    }
}

/// Redraws one room's walls in a color (the cursor, or a flash).
fn room_border(f: &mut Frame, col: usize, floor: usize, color: Color) {
    let (x0, x1) = if floor == 0 && col == 1 { (ROOM_W, COLS * ROOM_W) } else { (col * ROOM_W, (col + 1) * ROOM_W) };
    let y0 = floor_y(floor);
    let y1 = y0 + FLOOR_H;
    for x in x0..=x1 {
        for y in [y0, y1] {
            let ch = f.cells[y * W + x].0;
            f.put(x, y, &ch.to_string(), color);
        }
    }
    for y in y0..=y1 {
        for x in [x0, x1] {
            let ch = f.cells[y * W + x].0;
            f.put(x, y, &ch.to_string(), color);
        }
    }
}

fn junction(up: bool, down: bool, left: bool, right: bool) -> char {
    match (up, down, left, right) {
        (false, true, false, true) => '┏',
        (false, true, true, false) => '┓',
        (true, false, false, true) => '┗',
        (true, false, true, false) => '┛',
        (true, true, false, true) => '┣',
        (true, true, true, false) => '┫',
        (false, true, true, true) => '┳',
        (true, false, true, true) => '┻',
        (true, true, true, true) => '╋',
        (true, true, false, false) => '┃',
        _ => '━',
    }
}

/// A walking path: along the break room to the shaft, down the shaft, then into the room.
fn walk_path(from: (usize, usize), to: (usize, usize)) -> Vec<(usize, usize)> {
    let mut path = vec![from];
    let (mut x, mut y) = from;
    while x != SHAFT_X {
        x = if x < SHAFT_X { x + 1 } else { x - 1 };
        path.push((x, y));
    }
    while y != to.1 {
        y = if y < to.1 { y + 1 } else { y - 1 };
        path.push((x, y));
    }
    while x != to.0 {
        x = if x < to.0 { x + 1 } else { x - 1 };
        path.push((x, y));
    }
    path
}

fn strain_color(s: Strain) -> Color {
    if s == Strain::Resolute { Color::Gold } else { Color::Violet }
}

fn threat_color(threat: u8) -> Color {
    match threat {
        0..=1 => Color::Green,
        2 => Color::Blue,
        3 => Color::Gold,
        _ => Color::Red,
    }
}

fn mood_color(m: Mood) -> Color {
    match m {
        Mood::Calm => Color::Green,
        Mood::Uneasy => Color::Gold,
        Mood::Angry => Color::Red,
    }
}

/// What the branch knows about a stimulus on this anomaly.
fn stimulus_word(c: &game::Cell, i: usize) -> (&'static str, Color) {
    if !c.stimuli[i] {
        return ("?", Color::Dim);
    }
    if i == chamber::Stimulus::Approach.index() && c.kind.react[Work::Talk.index()] == React::Refuse {
        return ("a test of nerve", Color::Gold);
    }
    match chamber::profile(c.kind.id).effects[i].0 {
        d if d <= -2 => ("calms it a lot", Color::Green),
        -1 => ("calms it", Color::Green),
        0 => ("nothing", Color::Text),
        1 => ("angers it", Color::Red),
        _ => ("angers it a lot", Color::Red),
    }
}

fn react_color(r: React) -> Color {
    match r {
        React::Good => Color::Green,
        React::Neutral => Color::Text,
        React::Bad => Color::Red,
        React::Refuse => Color::Gold,
    }
}

fn tone_color(t: Tone) -> Color {
    match t {
        Tone::Info => Color::Text,
        Tone::Good => Color::Green,
        Tone::Bad => Color::Red,
        Tone::Event => Color::Gold,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Ending;
    use crate::rng::Rng;

    fn press(app: &mut App, keys: &[Key]) {
        for k in keys {
            app.key(*k);
        }
    }

    /// From the main menu into a new run, past the briefing.
    fn start(app: &mut App, side: Side) {
        press(app, &[Key::Enter]);
        if side == Side::Collector {
            press(app, &[Key::Right]);
        }
        press(app, &[Key::Enter]);
        assert!(matches!(app.screen, Screen::Briefing { .. }));
        press(app, &[Key::Esc]);
        assert_eq!(app.screen, Screen::Main);
    }

    fn settle(app: &mut App) {
        while app.tick() {}
    }

    #[test]
    fn assign_from_a_room_then_animate_a_shift() {
        let mut app = App::new(11);
        start(&mut app, Side::Bureau);
        assert_eq!(app.cur, (1, 0)); // first containment room
        press(&mut app, &[Key::Enter, Key::Enter, Key::Char('o')]); // first staff → Observe
        assert_eq!(app.game.as_ref().unwrap().staff[0].assign, Some((0, Work::Observe)));
        let text = app.render().text();
        assert!(text.contains("CONTROL") && text.contains("BREAK ROOM"));
        assert!(text.contains("·Obs"));
        press(&mut app, &[Key::Char(' ')]);
        assert!(app.animating());
        assert!(app.render().text().contains("☺"));
        settle(&mut app);
        assert!(!app.animating());
        assert_eq!(app.game.as_ref().unwrap().shift, Shift::Afternoon);
    }

    #[test]
    fn living_staff_have_distinct_first_names() {
        for seed in 0..40 {
            let mut g = Game::new(seed, Side::Bureau);
            for _ in 0..4 {
                g.funds = 99;
                let _ = g.hire();
            }
            let firsts: Vec<&str> = g.active_staff().map(|(_, s)| s.name.split(' ').next().unwrap()).collect();
            let mut d = firsts.clone();
            d.sort();
            d.dedup();
            assert_eq!(d.len(), firsts.len(), "seed {seed}: {firsts:?}");
        }
    }

    #[test]
    fn run_a_test_from_a_room() {
        let mut app = App::new(11);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Char('t')]);
        assert!(app.render().text().contains("who goes in?"));
        press(&mut app, &[Key::Enter]);
        let text = app.render().text();
        assert!(text.contains("[l] Light") && text.contains("FINDINGS") && (text.contains("6 left") || text.contains("7 left")));
        press(&mut app, &[Key::Char('f'), Key::Down, Key::Enter]); // food, then object
        assert!(app.animating());
        settle(&mut app);
        assert_eq!(app.game.as_ref().unwrap().test.as_ref().unwrap().uses, [0, 0, 1, 1, 0, 0]);
        press(&mut app, &[Key::Esc]);
        assert_eq!(app.screen, Screen::Main);
        assert!(app.render().text().contains("·Test"));
        press(&mut app, &[Key::Char('t')]);
        assert!(app.render().text().contains("One test a shift"));
        press(&mut app, &[Key::Char('d')]);
        assert!(app.render().text().contains("FINDINGS"));
    }

    #[test]
    fn every_anomaly_renders_in_the_chamber_and_its_file() {
        for k in data::KINDS {
            let mut app = App::new(1);
            start(&mut app, Side::Bureau);
            app.g().cells[0] = game::Cell::new(data::kind(k.id), 0);
            app.g().staff[0].mind = 5;
            press(&mut app, &[Key::Char('t'), Key::Enter]);
            for st in STIMULI {
                press(&mut app, &[Key::Char(st.key())]);
                while app.tick() {
                    let _ = app.render();
                }
            }
            press(&mut app, &[Key::Esc]);
            for _ in 0..40 {
                if matches!(app.screen, Screen::Breach { .. } | Screen::Moment) {
                    press(&mut app, &[Key::Enter, Key::Down]);
                    settle(&mut app);
                }
            }
            if app.screen == Screen::Main {
                app.g().cells[0].found = [true; 4];
                app.g().cells[0].rule_known = true;
                press(&mut app, &[Key::Char('d')]);
                let text = app.render().text();
                assert!(text.contains("Rule:") && !text.contains("{w}"), "{}", k.name);
            }
        }
    }

    #[test]
    fn the_archive_survives_the_run() {
        let mut app = App::new(6);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Char('t'), Key::Enter]);
        assert!(app.unsaved().is_some()); // the run itself
        assert_eq!(app.archive.count(), 0);
        press(&mut app, &[Key::Char('f'), Key::Char('l')]); // two kinds of stimulus: a first finding
        settle(&mut app);
        let saved = app.unsaved().expect("a finding was filed");
        assert!(app.unsaved().is_none());

        let mut later = App::new(6);
        later.load(&saved);
        press(&mut later, &[Key::Down, Key::Down]); // Continue, New run, The archive
        assert!(later.render().text().contains(&format!("1/{} findings", Archive::total())));
        press(&mut later, &[Key::Enter]);
        for _ in data::KINDS {
            assert!(later.render().text().contains("THE ARCHIVE"));
            press(&mut later, &[Key::Down]);
        }
        press(&mut later, &[Key::Esc]);
        assert!(matches!(later.screen, Screen::Title { .. }));
    }

    #[test]
    fn a_finished_run_is_recorded_once() {
        let mut app = App::new(3);
        start(&mut app, Side::Bureau);
        app.g().over = Some(Ending::Won);
        app.screen = Screen::Over;
        press(&mut app, &[Key::Char('x'), Key::Char('x'), Key::Enter]);
        assert_eq!((app.archive.runs, app.archive.wins), (1, 1));
        assert!(app.run.is_none());
        assert!(!app.render().text().contains("Continue"));
    }

    #[test]
    fn a_key_skips_the_animation() {
        let mut app = App::new(4);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Char(' ')]);
        assert!(app.animating());
        press(&mut app, &[Key::Char('x')]);
        assert!(!app.animating());
    }

    #[test]
    fn cursor_moves_between_rooms_and_sealed_rooms_say_so() {
        let mut app = App::new(9);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Up]);
        assert_eq!(app.cur.0, 0);
        press(&mut app, &[Key::Enter]);
        assert!(app.render().text().contains("Staff roster"));
        press(&mut app, &[Key::Esc, Key::Down, Key::Down, Key::Down, Key::Enter]); // a sealed room
        assert!(app.render().text().contains("sealed"));
    }

    #[test]
    fn walls_join_cleanly() {
        let mut app = App::new(2);
        start(&mut app, Side::Bureau);
        let f = app.render();
        assert_eq!(f.cells[TOP * W].0, '┏');
        assert_eq!(f.cells[TOP * W + W - 1].0, '┓');
        assert_eq!(f.cells[BOTTOM * W].0, '┗');
        assert_eq!(f.cells[floor_y(1) * W + ROOM_W].0, '╋');
        assert_eq!(f.cells[floor_y(1) * W + 2 * ROOM_W].0, '┳'); // the break room has no wall here
    }

    #[test]
    fn bureau_has_no_extract_option() {
        let mut app = App::new(5);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Enter, Key::Enter]);
        assert!(!app.render().text().contains("[x] Extract"));
        let mut app = App::new(5);
        start(&mut app, Side::Collector);
        press(&mut app, &[Key::Enter, Key::Enter]);
        assert!(app.render().text().contains("[x] Extract"));
    }

    #[test]
    fn every_screen_renders_through_a_whole_run() {
        let mut app = App::new(3);
        let _ = app.render();
        start(&mut app, Side::Bureau);
        for k in [Key::Char('?'), Key::Esc, Key::Char('l'), Key::Esc, Key::Tab, Key::Esc, Key::Char('d'), Key::Right, Key::Esc] {
            app.key(k);
            let _ = app.render();
        }
        let (mut breaches, mut memos) = (0, 0);
        app.g().cells[0].unrest = 9; // the first shift ends in a breach
        for _ in 0..80 {
            while matches!(app.screen, Screen::Breach { .. } | Screen::Moment) {
                if app.screen == Screen::Moment {
                    settle(&mut app);
                    assert!(app.render().text().contains("end of their rope"));
                    press(&mut app, &[Key::Enter]);
                    continue;
                }
                assert!(app.render().text().contains("BREACH"));
                press(&mut app, &[Key::Enter, Key::Down]);
                settle(&mut app);
                breaches += 1;
            }
            if app.screen == Screen::Memo {
                let text = app.render().text();
                assert!(text.contains("End of day") && text.contains("last director's notes"));
                press(&mut app, &[Key::Enter]);
                memos += 1;
            }
            if matches!(app.screen, Screen::Offers { .. }) {
                assert!(app.render().text().contains("Escort's note"));
                press(&mut app, &[Key::Down, Key::Enter]);
                assert!(app.render().text().contains("Where does it go?"));
                press(&mut app, &[Key::Enter]);
            }
            app.key(Key::Char('c')); // leave the shop if open (does nothing elsewhere)
            app.key(Key::Char(' '));
            while app.tick() {
                assert_eq!(app.render().cells.len(), W * H);
            }
            if app.game.as_ref().is_some_and(|g| g.over.is_some()) {
                break;
            }
        }
        assert!(breaches > 0 && memos > 0);
        assert!(app.render().text().contains("Score"));
    }

    #[test]
    fn a_saved_run_comes_back_exactly() {
        const KEYS: [Key; 22] = [
            Key::Up, Key::Down, Key::Left, Key::Right, Key::Enter, Key::Enter, Key::Enter, Key::Enter, Key::Esc, Key::Tab,
            Key::Char(' '), Key::Char(' '), Key::Char('t'), Key::Char('o'), Key::Char('k'), Key::Char('f'), Key::Char('l'),
            Key::Char('x'), Key::Char('h'), Key::Char('c'), Key::Char('?'), Key::Char('é'),
        ];
        let (mut resumed, mut days) = (0, 0);
        for seed in 0..120 {
            let mut rng = Rng::new(seed + 1);
            let mut app = App::new(seed);
            for f in &mut app.archive.found {
                *f = [rng.chance(50); 4]; // what's on file changes what a run starts with
            }
            app.archive.settings.animations = rng.chance(50);
            start(&mut app, if rng.chance(50) { Side::Bureau } else { Side::Collector });
            let mut save = app.unsaved().unwrap();
            for _ in 0..rng.below(900) {
                let k = *rng.pick(&KEYS);
                // stay in the run: the menus can abandon it, or start another
                if matches!(app.screen, Screen::Pause { .. } | Screen::Options { .. } | Screen::Confirm { .. }) {
                    app.key(Key::Esc);
                    continue;
                }
                app.key(k);
                if rng.chance(60) {
                    app.tick();
                }
                if let Some(s) = app.unsaved() {
                    save = s;
                }
            }
            app.skip();
            let Some(g) = app.game.as_ref().filter(|g| g.over.is_none()) else { continue };
            let mut later = App::new(999);
            later.load(&save);
            assert!(later.render().text().contains("Continue"));
            press(&mut later, &[Key::Enter]);
            let again = later.game.as_ref().unwrap_or_else(|| panic!("seed {seed}: the run was lost"));
            assert_eq!(format!("{again:?}"), format!("{g:?}"), "seed {seed}");
            assert_eq!(later.archive, app.archive);
            resumed += 1;
            days = days.max(g.day);
            // and it goes on being saved
            press(&mut later, &[Key::Down]);
            let _ = later.render();
        }
        assert!(resumed > 40 && days >= 3, "{resumed} runs, up to day {days}");
    }

    #[test]
    fn a_run_from_other_rules_is_dropped_politely() {
        let mut app = App::new(5);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Char(' '), Key::Char(' ')]);
        let save = app.unsaved().unwrap().replace(&SavedRun::check(app.game.as_ref().unwrap()), "9.9.9.9.9.9");
        let mut later = App::new(5);
        later.load(&save);
        press(&mut later, &[Key::Enter]);
        assert!(later.game.is_none() && later.run.is_none());
        assert!(later.render().text().contains("another version"));
        for broken in ["reach-branch 1\nrun", "reach-branch 1\nrun 1 x bureau 0 0 1 .", "reach-branch 1\nrun 0 1 bureau 0 0 1 ."] {
            later.load(broken);
            assert!(later.run.is_none());
        }
    }

    #[test]
    fn pause_options_and_confirmations() {
        let mut app = App::new(8);
        start(&mut app, Side::Bureau);
        press(&mut app, &[Key::Esc]);
        assert!(app.render().text().contains("PAUSED"));
        press(&mut app, &[Key::Down, Key::Down, Key::Enter]); // options
        let text = app.render().text();
        assert!(text.contains("OPTIONS") && !text.contains("Erase"));
        press(&mut app, &[Key::Enter, Key::Esc]); // no animations
        assert!(matches!(app.screen, Screen::Pause { .. }));
        press(&mut app, &[Key::Esc, Key::Char(' ')]);
        assert!(!app.animating());
        assert_eq!(app.game.as_ref().unwrap().shift, Shift::Afternoon);

        // to the main menu and back, then a new run over it
        press(&mut app, &[Key::Esc, Key::Down, Key::Down, Key::Down, Key::Enter]);
        assert!(app.render().text().contains("day 1 of 10"));
        press(&mut app, &[Key::Enter]);
        assert_eq!(app.screen, Screen::Main);
        press(&mut app, &[Key::Esc, Key::Up, Key::Up, Key::Enter, Key::Down, Key::Enter, Key::Right, Key::Enter]);
        assert!(app.render().text().contains("START A NEW RUN?"));
        press(&mut app, &[Key::Enter]); // the safe answer comes first
        assert!(app.run.as_ref().unwrap().side == Side::Bureau);
        press(&mut app, &[Key::Enter, Key::Right, Key::Enter]);
        assert!(app.run.as_ref().unwrap().side == Side::Collector);

        // abandon
        press(&mut app, &[Key::Esc, Key::Esc, Key::Up, Key::Enter, Key::Right, Key::Enter]);
        assert!(app.game.is_none() && app.run.is_none());
        assert_eq!(app.archive.runs, 0);

        // erase the archive, keeping the options
        app.archive.found[0] = [true; 4];
        press(&mut app, &[Key::Down, Key::Down, Key::Down, Key::Enter, Key::Down, Key::Down, Key::Enter, Key::Right, Key::Enter]);
        assert_eq!(app.archive.count(), 0);
        assert!(!app.archive.settings.animations);
    }

    /// Every text has to fit the place it's drawn in.
    #[test]
    fn every_text_fits_its_screen() {
        use crate::story;
        let mut app = App::new(1);
        for (page, p) in story::GUIDE.iter().enumerate() {
            app.screen = Screen::Guide { page };
            let f = app.render(); // asserts the height
            assert!(f.text().contains(p.title));
            assert_eq!(f.row_text(H - 2).trim(), "", "guide page {page}");
        }
        for side in [Side::Bureau, Side::Collector] {
            app.game = Some(Game::new(1, side));
            for page in 0..story::briefing(side).len() {
                app.screen = Screen::Briefing { page };
                let f = app.render();
                let last = story::briefing(side)[page].text.last().unwrap().split(' ').next_back().unwrap();
                assert!(f.text().contains(last) && f.row_text(19).trim_matches(['│', ' ']).is_empty(), "{side:?} briefing {page}");
            }
            for day in 2..=10 {
                assert!(wrap(story::memo(side, day), 66).len() <= 4, "{side:?} memo {day}");
            }
            for end in [Ending::Won, Ending::Exposed, Ending::Defunded, Ending::Empty] {
                assert!(wrap(story::ending(side, &end).1, 60).len() <= 4, "{side:?} {end:?}");
                app.g().over = Some(end);
                app.screen = Screen::Over;
                assert!(app.render().text().contains("Score"));
            }
        }
        for j in &story::JOBS {
            assert!(wrap(j.pitch, 31).len() <= 4);
        }
        app.game = None;
        app.screen = Screen::Credits;
        assert!(app.render().text().contains("Joeeeemamaa"));
    }

    #[test]
    fn the_cameras_show_what_is_on_file() {
        let mut app = App::new(1);
        assert!(app.render().text().contains("NO SIGNAL"));
        app.archive.found = vec![[true; 4]; data::KINDS.len()];
        for _ in 0..data::KINDS.len() * 12 {
            assert!(app.idle());
            let _ = app.render();
        }
        assert!(app.render().text().contains(&format!("#{}", data::KINDS[0].id)));
        app.archive.settings.animations = false;
        assert!(!app.idle());
    }

    #[test]
    fn html_is_escaped() {
        let mut f = Frame::new();
        f.put(0, 0, "<b>&", Color::Text);
        let html = f.to_html();
        assert!(html.contains("&lt;b&gt;&amp;"));
        assert!(!html.contains("<b>"));
    }
}
