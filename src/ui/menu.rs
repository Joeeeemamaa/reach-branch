//! Everything around the run: the main menu, choosing a side, the briefing and daily memos, the
//! pause menu, the guide, options, credits and the ending.

use super::{tone_color, App, Key, Screen};
use crate::archive::{Archive, SavedRun};
use crate::chamber;
use crate::data;
use crate::frame::{wrap, Color, Frame, H, W};
use crate::game::{Ending, Game, Side, Tone, DAYS, EXPOSURE_MAX};
use crate::people::Strain;
use crate::story::{self, JOBS};

const LOGO: [&str; 5] = [
    "  ____                 _       ____                       _     ",
    " |  _ \\ ___  __ _  ___| |__   | __ ) _ __ __ _ _ __   ___| |__  ",
    " | |_) / _ \\/ _` |/ __| '_ \\  |  _ \\| '__/ _` | '_ \\ / __| '_ \\ ",
    " |  _ <  __/ (_| | (__| | | | | |_) | | | (_| | | | | (__| | | |",
    " |_| \\_\\___|\\__,_|\\___|_| |_| |____/|_|  \\__,_|_| |_|\\___|_| |_|",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Continue,
    NewRun,
    Archive,
    Guide,
    Options,
    Credits,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// Give up the run in progress.
    Abandon,
    /// Start a new run over the one in progress, for the JOBS entry.
    Replace(usize),
    /// Clear the archive.
    Erase,
}

const PAUSE: [&str; 5] = ["Resume", "How to play", "Options", "Save and go to the main menu", "Abandon this run"];

fn step(k: Key, sel: usize, n: usize) -> Option<usize> {
    match k {
        Key::Up | Key::Left => Some((sel + n - 1) % n),
        Key::Down | Key::Right | Key::Tab => Some((sel + 1) % n),
        _ => None,
    }
}

fn confirms(k: Key) -> bool {
    matches!(k, Key::Enter | Key::Char(' '))
}

fn centre(f: &mut Frame, y: usize, text: &str, col: Color) {
    f.put((W - text.chars().count().min(W)) / 2, y, text, col);
}

/// Wrapped paragraphs with a blank line after each. Returns the next free row.
fn paragraphs(f: &mut Frame, x: usize, mut y: usize, width: usize, text: &[&str], col: Color) -> usize {
    for p in text {
        for l in wrap(p, width) {
            f.put(x, y, &l, col);
            y += 1;
        }
        y += 1;
    }
    y
}

impl App {
    pub(super) fn items(&self) -> Vec<Item> {
        let mut v = Vec::new();
        if self.run.is_some() {
            v.push(Item::Continue);
        }
        v.extend([Item::NewRun, Item::Archive, Item::Guide, Item::Options, Item::Credits]);
        if cfg!(not(target_arch = "wasm32")) {
            v.push(Item::Quit); // a web page has nowhere to quit to
        }
        v
    }

    /// Opens a screen that comes back here when it's closed.
    pub(super) fn open(&mut self, s: Screen) {
        self.back = std::mem::replace(&mut self.screen, s);
    }

    fn close(&mut self) {
        self.screen = std::mem::replace(&mut self.back, Screen::Title { sel: 0 });
    }

    /// Screens that aren't part of the run: their keys aren't saved with it.
    pub(super) fn outside_run(&self) -> bool {
        matches!(
            self.screen,
            Screen::Title { .. }
                | Screen::Side { .. }
                | Screen::Briefing { .. }
                | Screen::Memo
                | Screen::Pause { .. }
                | Screen::Guide { .. }
                | Screen::Options { .. }
                | Screen::Confirm { .. }
                | Screen::Credits
                | Screen::Archive { .. }
                | Screen::Over
        )
    }

    fn start_run(&mut self, job: usize) {
        let side = JOBS[job].side;
        self.run = Some(SavedRun::new(self.seed, side, &self.archive));
        self.begin(self.seed, side);
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        self.dirty = true;
        if self.archive.settings.story {
            self.screen = Screen::Briefing { page: 0 };
        }
    }

    fn begin(&mut self, seed: u64, side: Side) {
        let mut g = Game::new(seed, side);
        self.archive.brief(&mut g);
        self.game = Some(g);
        self.recorded = false;
        self.cur = (1, 0);
        self.screen = Screen::Main;
    }

    /// Back into the run in progress. After a restart, that means playing its keys again.
    fn resume(&mut self) {
        if self.game.is_some() {
            self.screen = Screen::Main;
            return;
        }
        let Some(run) = self.run.clone() else { return };
        let archive = std::mem::replace(&mut self.archive, run.start_archive());
        self.begin(run.seed, run.side);
        for k in run.keys.chars().filter_map(decode) {
            if self.game.as_ref().is_none_or(|g| g.over.is_some()) {
                break;
            }
            if self.screen == Screen::Memo {
                self.after_memo();
            }
            self.press(k);
            self.skip();
            if let Some(g) = &self.game {
                self.archive.file(g);
            }
        }
        self.archive = archive;
        self.note = None;
        if self.screen == Screen::Memo && !self.archive.settings.story {
            self.after_memo();
        }
        if self.game.as_ref().is_none_or(|g| g.over.is_some() || run.check != SavedRun::check(g)) {
            // Saved by a version with other rules: it can't be picked up again.
            self.drop_run();
            self.screen = Screen::Title { sel: 0 };
            self.note = Some(("That run was saved by another version of the game, and can't be continued.".to_string(), Tone::Bad));
        }
    }

    /// Adds a key to the saved run.
    pub(super) fn record(&mut self, k: Key) {
        let (Some(run), Some(g)) = (&mut self.run, &self.game) else { return };
        if let Some(c) = encode(k) {
            run.keys.push(c);
            run.check = SavedRun::check(g);
            self.dirty = true;
        }
    }

    fn drop_run(&mut self) {
        self.game = None;
        self.run = None;
        self.dirty = true;
    }

    /// From the morning memo to what the day starts with.
    fn after_memo(&mut self) {
        self.screen = self.morning();
    }

    pub(super) fn morning(&self) -> Screen {
        if self.game.as_ref().is_some_and(|g| !g.offers.is_empty()) { Screen::Offers { sel: 0 } } else { Screen::Shop { sel: 0 } }
    }

    // ── Keys ──

    pub(super) fn key_menu(&mut self, k: Key) {
        match self.screen.clone() {
            Screen::Title { sel } => {
                let items = self.items();
                let sel = sel.min(items.len() - 1);
                if let Some(s) = step(k, sel, items.len()) {
                    self.screen = Screen::Title { sel: s };
                } else if confirms(k) {
                    match items[sel] {
                        Item::Continue => self.resume(),
                        Item::NewRun => self.open(Screen::Side { sel: 0 }),
                        Item::Archive => self.open(Screen::Archive { sel: 0 }),
                        Item::Guide => self.open(Screen::Guide { page: 0 }),
                        Item::Options => self.open(Screen::Options { sel: 0 }),
                        Item::Credits => self.open(Screen::Credits),
                        Item::Quit => self.quit = true,
                    }
                } else {
                    match k {
                        Key::Char('q') => self.quit = true,
                        Key::Char('a') => self.open(Screen::Archive { sel: 0 }),
                        Key::Char('?') => self.open(Screen::Guide { page: 0 }),
                        _ => {}
                    }
                }
            }
            Screen::Side { sel } => match k {
                Key::Esc => self.close(),
                Key::Char('r') => self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407),
                _ if confirms(k) && self.run.is_some() => self.screen = Screen::Confirm { ask: Ask::Replace(sel), yes: false },
                _ if confirms(k) => self.start_run(sel),
                _ => {
                    if let Some(s) = step(k, sel, JOBS.len()) {
                        self.screen = Screen::Side { sel: s };
                    }
                }
            },
            Screen::Briefing { page } => {
                let pages = self.game.as_ref().map(|g| story::briefing(g.side).len()).unwrap_or(0);
                match k {
                    Key::Esc => self.screen = Screen::Main,
                    Key::Left | Key::Up => self.screen = Screen::Briefing { page: page.saturating_sub(1) },
                    _ if page + 1 < pages => self.screen = Screen::Briefing { page: page + 1 },
                    _ if confirms(k) => self.screen = Screen::Main,
                    _ => {}
                }
            }
            Screen::Memo => {
                if confirms(k) || matches!(k, Key::Esc | Key::Char('c')) {
                    self.after_memo();
                }
            }
            Screen::Pause { sel } => {
                if let Some(s) = step(k, sel, PAUSE.len()) {
                    self.screen = Screen::Pause { sel: s };
                } else if k == Key::Esc {
                    self.screen = Screen::Main;
                } else if confirms(k) {
                    match sel {
                        0 => self.screen = Screen::Main,
                        1 => self.open(Screen::Guide { page: 0 }),
                        2 => self.open(Screen::Options { sel: 0 }),
                        3 => self.screen = Screen::Title { sel: 0 },
                        _ => self.screen = Screen::Confirm { ask: Ask::Abandon, yes: false },
                    }
                }
            }
            Screen::Guide { page } => {
                let last = story::GUIDE.len() - 1;
                match k {
                    Key::Left | Key::Up => self.screen = Screen::Guide { page: page.saturating_sub(1) },
                    Key::Right | Key::Down | Key::Tab => self.screen = Screen::Guide { page: (page + 1).min(last) },
                    _ if confirms(k) && page < last => self.screen = Screen::Guide { page: page + 1 },
                    _ => self.close(),
                }
            }
            Screen::Options { sel } => {
                let sideways = matches!(k, Key::Left | Key::Right);
                let n = if self.can_erase() { 4 } else { 3 };
                if k == Key::Esc {
                    self.close();
                } else if confirms(k) || sideways {
                    let set = &mut self.archive.settings;
                    match sel {
                        0 => set.animations = !set.animations,
                        1 => set.story = !set.story,
                        _ if sideways => {}
                        2 if n == 4 => self.screen = Screen::Confirm { ask: Ask::Erase, yes: false },
                        _ => self.close(),
                    }
                    self.dirty |= sel < 2;
                } else if let Some(s) = step(k, sel, n) {
                    self.screen = Screen::Options { sel: s };
                }
            }
            Screen::Confirm { ask, yes } => {
                if step(k, 0, 2).is_some() {
                    self.screen = Screen::Confirm { ask, yes: !yes };
                } else if confirms(k) && yes {
                    self.drop_run();
                    match ask {
                        Ask::Abandon => self.screen = Screen::Title { sel: 0 },
                        Ask::Replace(job) => self.start_run(job),
                        Ask::Erase => {
                            self.archive = Archive { settings: self.archive.settings, ..Default::default() };
                            self.screen = Screen::Options { sel: 0 };
                            self.note = Some(("The archive is empty. Nobody remembers anything.".to_string(), Tone::Info));
                        }
                    }
                } else if confirms(k) || k == Key::Esc {
                    self.screen = match ask {
                        Ask::Abandon => Screen::Pause { sel: 4 },
                        Ask::Replace(job) => Screen::Side { sel: job },
                        Ask::Erase => Screen::Options { sel: 2 },
                    };
                }
            }
            Screen::Credits => self.close(),
            Screen::Archive { sel } => match step(k, sel, data::KINDS.len()) {
                Some(s) if k != Key::Tab => self.screen = Screen::Archive { sel: s },
                _ => self.close(),
            },
            Screen::Over => {
                if confirms(k) || k == Key::Esc {
                    self.game = None;
                    self.screen = Screen::Title { sel: 0 };
                }
            }
            _ => {}
        }
    }

    /// The archive can only be cleared from the main menu, not during a run.
    fn can_erase(&self) -> bool {
        matches!(self.back, Screen::Title { .. })
    }

    // ── Drawing ──

    pub(super) fn draw_title(&self, f: &mut Frame, sel: usize) {
        for (i, l) in LOGO.iter().enumerate() {
            f.put(7, 1 + i, l, Color::Gold);
        }
        centre(f, 7, story::TAGLINE, Color::Dim);

        let items = self.items();
        let sel = sel.min(items.len() - 1);
        for (i, it) in items.iter().enumerate() {
            let y = 10 + i + (*it == Item::Quit) as usize;
            let on = i == sel;
            let name = match it {
                Item::Continue => "Continue",
                Item::NewRun => "New run",
                Item::Archive => "The archive",
                Item::Guide => "How to play",
                Item::Options => "Options",
                Item::Credits => "Credits",
                Item::Quit => "Quit",
            };
            f.put(9, y, if on { "▸" } else { " " }, Color::Gold);
            f.put(11, y, name, if on { Color::Bright } else { Color::Text });
            if on {
                f.highlight(8, y, 26);
            }
        }
        let a = &self.archive;
        let about = match items[sel] {
            Item::Continue => self.run.as_ref().map(|r| r.describe()).unwrap_or_default(),
            Item::NewRun => "Ten days underground. Choose who you work for.".to_string(),
            Item::Archive => format!("{}/{} findings on file. They stay with you between runs.", a.count(), Archive::total()),
            Item::Guide => "The job, the rooms, the tests, and what to do when one gets out.".to_string(),
            Item::Options => "Animations, story texts, and clearing the archive.".to_string(),
            Item::Credits => "Who made this.".to_string(),
            Item::Quit => "A run in progress is saved as you play.".to_string(),
        };
        self.draw_camera(f, 42, 9);
        f.hline(21, Color::Dim);
        f.put(9, 22, &about, Color::Text);
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter select", Color::Dim);
        if a.runs > 0 {
            let stats = format!("{} of {} runs won · best {}", a.wins, a.runs, a.best);
            f.put(W - 1 - stats.chars().count(), H - 1, &stats, Color::Violet);
        }
    }

    /// A security monitor cycling through the rooms. Anomalies the archive doesn't know are static.
    fn draw_camera(&self, f: &mut Frame, x: usize, y: usize) {
        const EACH: u32 = 12; // frames per room
        let (w, h) = (30, 11);
        let i = (self.clock / EACH) as usize % data::KINDS.len();
        let t = self.clock % EACH;
        let k = &data::KINDS[i];
        f.panel(x, y, w, h, &format!("CAM {:02}", i + 1), Color::Dim);
        if t % 2 == 0 {
            f.put(x + w - 8, y, " ● REC ", Color::Red);
        }
        if self.archive.met(k.id) && t > 0 {
            for (n, l) in chamber::profile(k.id).art.iter().enumerate() {
                f.put(x + 7, y + 2 + n, l, Color::Text);
            }
            let name = format!("#{} {}", k.id, k.name.strip_prefix("The ").unwrap_or(k.name));
            f.put_w(x + 2, y + h - 2, w - 4, &name, Color::Violet);
        } else {
            for row in 0..h - 3 {
                for col in 0..w - 2 {
                    let c = match noise(col as u32, row as u32, self.clock) % 23 {
                        0..=2 => "░",
                        3 => "▒",
                        4..=5 => "·",
                        _ => " ",
                    };
                    f.put(x + 1 + col, y + 1 + row, c, Color::Dim);
                }
            }
            f.put(x + 2, y + h - 2, "NO SIGNAL · not on file", Color::Dim);
        }
    }

    pub(super) fn draw_side(&self, f: &mut Frame, sel: usize) {
        centre(f, 1, "WHO DO YOU WORK FOR?", Color::Gold);
        for (i, j) in JOBS.iter().enumerate() {
            let x = 2 + i * 39;
            let on = i == sel;
            let edge = if on { Color::Gold } else { Color::Dim };
            let col = if on { Color::Text } else { Color::Dim };
            f.panel(x, 3, 37, 16, j.place, edge);
            f.put(x + 3, 5, j.title, if on { Color::Bright } else { Color::Text });
            paragraphs(f, x + 3, 7, 31, &[j.pitch], col);
            for (n, fact) in j.facts.iter().enumerate() {
                f.put(x + 3, 12 + n, "·", edge);
                f.put(x + 5, 12 + n, fact, col);
            }
            let fx = f.put(x + 3, 16, "Difficulty: ", Color::Dim);
            f.put(fx, 16, j.difficulty, if i == 0 { Color::Green } else { Color::Red });
        }
        if self.run.is_some() {
            centre(f, 20, "You have a run in progress. Starting a new one ends it.", Color::Red);
        }
        centre(f, 22, &format!("seed {}", self.seed), Color::Dim);
        f.put_w(0, H - 1, W, " ←→ choose · Enter start · r another seed · Esc back", Color::Dim);
    }

    pub(super) fn draw_briefing(&self, f: &mut Frame, page: usize) {
        let Some(g) = &self.game else { return };
        let pages = story::briefing(g.side);
        let p = &pages[page.min(pages.len() - 1)];
        f.panel(10, 2, 60, 20, g.side.branch(), Color::Dim);
        f.put(14, 4, p.title, Color::Gold);
        paragraphs(f, 14, 6, 52, p.text, Color::Text);
        f.put(64, 20, &format!("{}/{}", page + 1, pages.len()), Color::Dim);
        let last = page + 1 == pages.len();
        f.put_w(0, H - 1, W, if last { " Enter: take the lift down" } else { " Enter: next · Esc: skip" }, Color::Dim);
    }

    /// The morning: what happened overnight, and a note on the desk.
    pub(super) fn draw_memo(&self, f: &mut Frame) {
        let Some(g) = &self.game else { return };
        self.draw_header(f, g);
        f.hline(2, Color::Dim);
        f.put(3, 4, &format!("DAY {} OF {DAYS}", g.day), Color::Gold);

        let from = g.log.iter().rposition(|(t, _)| t.starts_with("End of day")).unwrap_or(g.log.len().saturating_sub(1));
        let lines = g.log[from..].iter().flat_map(|(t, tone)| wrap(t, 74).into_iter().map(move |l| (l, *tone)));
        for (i, (l, tone)) in lines.take(5).enumerate() {
            f.put(3, 6 + i, &l, tone_color(tone));
        }
        let people: Vec<_> = g.active_staff().collect();
        let weak = people.iter().filter(|(_, s)| s.body <= 1 || s.mind <= 1).count();
        let cracked = people.iter().filter(|(_, s)| s.strain.is_some_and(|x| x != Strain::Resolute)).count();
        let mut line = format!("{} on the roster", people.len());
        if weak > 0 {
            line.push_str(&format!(" · {weak} barely standing"));
        }
        if cracked > 0 {
            line.push_str(&format!(" · {cracked} not themselves"));
        }
        line.push_str(&format!(" · today's quota: {} {}", g.quota(), g.side.output()));
        f.put(3, 12, &line, Color::Text);

        f.panel(3, 14, 74, 8, story::memo_from(g.side), Color::Dim);
        for (i, l) in wrap(story::memo(g.side, g.day), 66).iter().enumerate() {
            f.put(7, 16 + i, l, Color::Bright);
        }
        f.put_w(0, H - 1, W, " Enter: start the day", Color::Dim);
    }

    pub(super) fn draw_pause(&self, f: &mut Frame, sel: usize) {
        f.panel(20, 6, 40, 10, "PAUSED", Color::Gold);
        for (i, t) in PAUSE.iter().enumerate() {
            let y = 8 + i + (i >= 3) as usize;
            let on = i == sel;
            f.put(23, y, if on { "▸" } else { " " }, Color::Gold);
            f.put(25, y, t, if i == 4 { Color::Red } else if on { Color::Bright } else { Color::Text });
            if on {
                f.highlight(22, y, 36);
            }
        }
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter select · Esc resume", Color::Dim);
    }

    pub(super) fn draw_guide(&self, f: &mut Frame, page: usize) {
        f.put(3, 1, "HOW TO PLAY", Color::Gold);
        for (i, p) in story::GUIDE.iter().enumerate() {
            let on = i == page;
            f.put(3, 4 + i * 2, if on { "▸" } else { " " }, Color::Gold);
            f.put(5, 4 + i * 2, p.title, if on { Color::Bright } else { Color::Dim });
            if on {
                f.highlight(2, 4 + i * 2, 20);
            }
        }
        for y in 3..H - 2 {
            f.put(23, y, "│", Color::Dim);
        }
        let mark_w = if page + 1 == story::GUIDE.len() { 8 } else { 3 };
        let mut y = 3;
        let mut in_list = false;
        for line in story::GUIDE[page].text {
            match line.split_once('\t') {
                Some((mark, text)) => {
                    let col = match mark {
                        "✓" | "▼" => Color::Green,
                        "✗" | "▲" | "✕" => Color::Red,
                        "◆" | "♥" | "☾" => Color::Violet,
                        _ => Color::Gold,
                    };
                    f.put(26, y, mark, col);
                    for l in wrap(text, 52 - mark_w) {
                        f.put(26 + mark_w, y, &l, Color::Text);
                        y += 1;
                    }
                    in_list = true;
                }
                None => {
                    y = paragraphs(f, 26, y + in_list as usize, 52, &[line], Color::Text);
                    in_list = false;
                }
            }
        }
        debug_assert!(y < H, "guide page {page} is too long");
        f.put_w(0, H - 1, W, " ←→ pages · Enter next · Esc back", Color::Dim);
    }

    pub(super) fn draw_options(&self, f: &mut Frame, sel: usize) {
        f.put(8, 3, "OPTIONS", Color::Gold);
        let set = self.archive.settings;
        let onoff = |b: bool| if b { "◂ on ▸" } else { "◂ off ▸" };
        let mut rows = vec![
            ("Animations", onoff(set.animations), "Staff walking to their rooms, and the cameras on the main menu."),
            ("Story texts", onoff(set.story), "The briefing before a run, and the note on your desk each morning."),
        ];
        if self.can_erase() {
            rows.push(("Erase the archive", "", "Forget every finding and record, and any run in progress."));
        }
        rows.push(("Back", "", ""));
        for (i, (name, value, about)) in rows.iter().enumerate() {
            let y = 6 + i * 3;
            let on = i == sel;
            f.put(8, y, if on { "▸" } else { " " }, Color::Gold);
            f.put(10, y, name, if on { Color::Bright } else { Color::Text });
            f.put(34, y, value, if on { Color::Gold } else { Color::Text });
            f.put(10, y + 1, about, Color::Dim);
            if on {
                f.highlight(7, y, 66);
            }
        }
        f.put_w(0, H - 1, W, " ↑↓ choose · Enter or ←→ change · Esc back", Color::Dim);
    }

    pub(super) fn draw_confirm(&self, f: &mut Frame, ask: Ask, yes: bool) {
        let (title, text, stay, go) = match ask {
            Ask::Abandon => ("ABANDON THIS RUN?", "It ends here, and won't count as a win or a loss. Your findings stay in the archive.", "Keep playing", "Abandon it"),
            Ask::Replace(_) => ("START A NEW RUN?", "You have a run in progress, and it will be lost. Your findings stay in the archive.", "Go back", "Start a new run"),
            Ask::Erase => ("ERASE THE ARCHIVE?", "Every finding, every record, and any run in progress. This can't be undone.", "Keep it", "Erase everything"),
        };
        f.panel(14, 7, 52, 10, title, Color::Red);
        for (i, l) in wrap(text, 44).iter().enumerate() {
            f.put(18, 9 + i, l, Color::Text);
        }
        for (i, label) in [stay, go].iter().enumerate() {
            let x = 18 + i * 24;
            let on = yes == (i == 1);
            f.put(x, 14, &format!("{} {label}", if on { "▸" } else { " " }), if on { Color::Bright } else { Color::Text });
            if on {
                f.highlight(x - 1, 14, 21);
            }
        }
        f.put_w(0, H - 1, W, " ←→ choose · Enter confirm · Esc back", Color::Dim);
    }

    pub(super) fn draw_credits(&self, f: &mut Frame) {
        for (i, l) in story::CREDITS.iter().enumerate() {
            let col = match i {
                0 => Color::Gold,
                1 => Color::Bright,
                _ => Color::Text,
            };
            centre(f, 5 + i, l, col);
        }
        f.put_w(0, H - 1, W, " any key back", Color::Dim);
    }

    pub(super) fn draw_over(&self, f: &mut Frame) {
        let Some(g) = &self.game else { return };
        let end = g.over.clone().unwrap_or(Ending::Won);
        let (title, text) = story::ending(g.side, &end);
        f.put(10, 2, title, if end == Ending::Won { Color::Green } else { Color::Red });
        for (i, l) in wrap(text, 60).iter().enumerate() {
            f.put(10, 4 + i, l, Color::Text);
        }
        f.hline(9, Color::Dim);
        let rules = g.cells.iter().filter(|c| c.rule_known).count();
        let numbers = [
            format!("{} · day {} of {DAYS}", g.side.branch(), g.day.min(DAYS)),
            format!("{} {} produced", g.total_output, g.side.output()),
            format!("Exposure {} of {EXPOSURE_MAX}", g.exposure),
            format!("Rules learned: {rules} of {}", g.cells.len()),
            format!("Archive: {} of {} findings", self.archive.count(), Archive::total()),
        ];
        for (i, s) in numbers.iter().enumerate() {
            f.put(10, 11 + i, s, Color::Text);
        }
        let x = f.put(10, 17, &format!("Score {}", g.score()), Color::Gold);
        let best = if g.score() >= self.archive.best { "your best".to_string() } else { format!("best {}", self.archive.best) };
        f.put(x + 2, 17, &best, Color::Violet);
        let lost: Vec<_> = g.staff.iter().filter(|s| s.gone.is_some()).collect();
        if lost.is_empty() {
            f.put(46, 11, "Nobody was lost.", Color::Green);
        } else {
            f.put(46, 11, "Lost:", Color::Dim);
        }
        for (i, s) in lost.iter().take(8).enumerate() {
            f.put(46, 12 + i, &format!("{}, {}", s.name, s.gone.as_deref().unwrap_or("")), Color::Dim);
        }
        f.put_w(0, H - 1, W, " Enter: main menu", Color::Dim);
    }
}

fn noise(x: u32, y: u32, t: u32) -> u32 {
    let mut n = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ t.wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) >> 3
}

/// One character a key, for the saved run. Letters are always lower case, so capitals are free.
fn encode(k: Key) -> Option<char> {
    Some(match k {
        Key::Up => 'U',
        Key::Down => 'D',
        Key::Left => 'L',
        Key::Right => 'R',
        Key::Enter => 'E',
        Key::Esc => 'S',
        Key::Tab => 'T',
        Key::Char(' ') => '_',
        Key::Char(c) => c,
        Key::Quit => return None,
    })
}

fn decode(c: char) -> Option<Key> {
    Some(match c {
        'U' => Key::Up,
        'D' => Key::Down,
        'L' => Key::Left,
        'R' => Key::Right,
        'E' => Key::Enter,
        'S' => Key::Esc,
        'T' => Key::Tab,
        '_' => Key::Char(' '),
        c if c.is_ascii_graphic() => Key::Char(c),
        _ => return None,
    })
}
