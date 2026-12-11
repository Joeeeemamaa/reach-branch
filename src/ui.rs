//! Screens and keys. The same App runs in the terminal and in the browser.

use crate::data::{React, Work, WORKS};
use crate::frame::{meter, wrap, Color, Frame, H, W};
use crate::game::{self, Ending, Game, Shift, Side, Tone, DAYS, EXPOSURE_MAX, STRIKES_MAX, STAT_MAX};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Tab,
    Char(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Staff,
    Cells,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Screen {
    Title { sel: usize },
    Main,
    PickCell { staff: usize, sel: usize },
    PickWork { staff: usize, cell: usize, sel: usize },
    Dossier { cell: usize },
    Shop { sel: usize },
    Reinforce { sel: usize },
    Log { scroll: usize },
    Help,
    Over,
}

pub struct App {
    pub game: Option<Game>,
    screen: Screen,
    focus: Focus,
    staff_sel: usize,
    cell_sel: usize,
    seed: u64,
    note: Option<(String, Tone)>,
    pub quit: bool,
}

const SIDES: [(Side, &str, &str); 2] = [
    (Side::Bureau, "B.A.C. branch director", "Contain, study, keep it quiet. The Patrons pay for Data."),
    (Side::Collector, "Skarn Works site lead", "Harvest the anomalies for 'energy'. The board pays for output."),
];

impl App {
    pub fn new(seed: u64) -> Self {
        App { game: None, screen: Screen::Title { sel: 0 }, focus: Focus::Staff, staff_sel: 0, cell_sel: 0, seed, note: None, quit: false }
    }

    fn g(&mut self) -> &mut Game {
        self.game.as_mut().expect("no game")
    }

    /// Visible staff (not gone), as indices into game.staff.
    fn roster(&self) -> Vec<usize> {
        self.game.as_ref().map(|g| g.active_staff().map(|(i, _)| i).collect()).unwrap_or_default()
    }

    fn works(&self) -> Vec<Work> {
        let side = self.game.as_ref().map(|g| g.side).unwrap_or(Side::Bureau);
        WORKS.iter().copied().filter(|w| *w != Work::Extract || side == Side::Collector).collect()
    }

    pub fn key(&mut self, k: Key) {
        self.note = None;
        match self.screen.clone() {
            Screen::Title { sel } => match k {
                Key::Up | Key::Down => self.screen = Screen::Title { sel: 1 - sel },
                Key::Enter | Key::Char(' ') => {
                    self.game = Some(Game::new(self.seed, SIDES[sel].0));
                    self.seed = self.seed.wrapping_add(0x9E37_79B9);
                    self.staff_sel = 0;
                    self.cell_sel = 0;
                    self.focus = Focus::Staff;
                    self.screen = Screen::Main;
                }
                Key::Char('q') | Key::Esc => self.quit = true,
                _ => {}
            },
            Screen::Main => self.key_main(k),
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
                    Key::Esc | Key::Left => self.screen = Screen::PickCell { staff, sel: cell },
                    _ => {}
                }
                if let Some(w) = chosen {
                    match self.g().assign(staff, Some((cell, w))) {
                        Ok(()) => {
                            self.screen = Screen::Main;
                            let roster = self.roster();
                            if let Some(pos) = roster.iter().position(|i| *i == staff) {
                                self.staff_sel = (pos + 1).min(roster.len().saturating_sub(1));
                            }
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
            Screen::Help => self.screen = Screen::Main,
            Screen::Over => {
                if matches!(k, Key::Enter | Key::Char(' ') | Key::Esc) {
                    self.screen = Screen::Title { sel: 0 };
                    self.game = None;
                }
            }
        }
    }

    fn try_do(&mut self, f: impl FnOnce(&mut Game) -> Result<(), &'static str>) {
        if let Err(e) = f(self.g()) {
            self.note = Some((e.to_string(), Tone::Bad));
        }
    }

    fn key_main(&mut self, k: Key) {
        let roster = self.roster();
        let cells = self.g().cells.len();
        match k {
            Key::Tab | Key::Left | Key::Right => {
                self.focus = if self.focus == Focus::Staff { Focus::Cells } else { Focus::Staff };
            }
            Key::Up => match self.focus {
                Focus::Staff => self.staff_sel = (self.staff_sel + roster.len() - 1) % roster.len().max(1),
                Focus::Cells => self.cell_sel = (self.cell_sel + cells - 1) % cells,
            },
            Key::Down => match self.focus {
                Focus::Staff => self.staff_sel = (self.staff_sel + 1) % roster.len().max(1),
                Focus::Cells => self.cell_sel = (self.cell_sel + 1) % cells,
            },
            Key::Enter => match self.focus {
                Focus::Staff => {
                    if let Some(&si) = roster.get(self.staff_sel) {
                        let cur = self.g().staff[si].assign.map(|a| a.0).unwrap_or(0);
                        self.screen = Screen::PickCell { staff: si, sel: cur };
                    }
                }
                Focus::Cells => self.screen = Screen::Dossier { cell: self.cell_sel },
            },
            Key::Char('r') => {
                if let Some(&si) = roster.get(self.staff_sel) {
                    let _ = self.g().assign(si, None);
                }
            }
            Key::Char('d') | Key::Char('i') => self.screen = Screen::Dossier { cell: self.cell_sel.min(cells - 1) },
            Key::Char('l') => self.screen = Screen::Log { scroll: 0 },
            Key::Char('?') | Key::Char('h') => self.screen = Screen::Help,
            Key::Char(' ') | Key::Char('n') => {
                let day = self.g().day;
                self.g().run_shift();
                let g = self.game.as_ref().unwrap();
                if g.over.is_some() {
                    self.screen = Screen::Over;
                } else if g.day != day {
                    self.screen = Screen::Shop { sel: 0 };
                }
                let n = self.roster().len();
                self.staff_sel = self.staff_sel.min(n.saturating_sub(1));
            }
            Key::Esc | Key::Char('q') => self.screen = Screen::Title { sel: 0 },
            _ => {}
        }
    }

    // ───────────────────────────── drawing ─────────────────────────────

    pub fn render(&self) -> Frame {
        let mut f = Frame::new();
        match &self.screen {
            Screen::Title { sel } => self.draw_title(&mut f, *sel),
            Screen::Over => self.draw_over(&mut f),
            Screen::Help => self.draw_help(&mut f),
            Screen::Log { scroll } => self.draw_log(&mut f, *scroll),
            Screen::Dossier { cell } => self.draw_dossier(&mut f, *cell),
            s => {
                self.draw_main(&mut f);
                match s {
                    Screen::PickCell { staff, sel } => self.draw_pick_cell(&mut f, *staff, *sel),
                    Screen::PickWork { staff, cell, sel } => self.draw_pick_work(&mut f, *staff, *cell, *sel),
                    Screen::Shop { sel } => self.draw_shop(&mut f, *sel),
                    Screen::Reinforce { sel } => self.draw_reinforce(&mut f, *sel),
                    _ => {}
                }
            }
        }
        if let Some((msg, tone)) = &self.note {
            f.put_w(0, H - 1, W, &format!(" {msg}"), tone_color(*tone));
        }
        f
    }

    fn draw_title(&self, f: &mut Frame, sel: usize) {
        let art = [
            "  ____                 _       ____                       _     ",
            " |  _ \\ ___  __ _  ___| |__   | __ ) _ __ __ _ _ __   ___| |__  ",
            " | |_) / _ \\/ _` |/ __| '_ \\  |  _ \\| '__/ _` | '_ \\ / __| '_ \\ ",
            " |  _ <  __/ (_| | (__| | | | | |_) | | | (_| | | | | (__| | | |",
            " |_| \\_\\___|\\__,_|\\___|_| |_| |____/|_|  \\__,_|_| |_|\\___|_| |_|",
        ];
        for (i, l) in art.iter().enumerate() {
            f.put(7, 2 + i, l, Color::Gold);
        }
        f.put(12, 8, "A containment night shift in the Ashen Reach, Veridion.", Color::Dim);
        f.put(12, 10, "Choose who you work for:", Color::Text);
        for (i, (_, name, desc)) in SIDES.iter().enumerate() {
            let y = 12 + i * 3;
            let mark = if i == sel { "▸" } else { " " };
            f.put(12, y, &format!("{mark} {name}"), if i == sel { Color::Bright } else { Color::Text });
            f.put(16, y + 1, desc, Color::Dim);
            if i == sel {
                f.highlight(12, y, 56);
            }
        }
        f.put(12, 19, "Ten days. Three shifts a day. Learn every rule before it costs you.", Color::Text);
        f.put(12, 21, "↑↓ choose · Enter start · q quit", Color::Dim);
        f.put(12, 23, &format!("seed {}", self.seed), Color::Dim);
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
        f.hline(2, Color::Dim);
    }

    fn draw_main(&self, f: &mut Frame, ) {
        let Some(g) = &self.game else { return };
        self.draw_header(f, g);
        let cf = self.focus == Focus::Cells && self.screen == Screen::Main;
        let sf = self.focus == Focus::Staff && self.screen == Screen::Main;
        f.put(1, 3, "CELLS", if cf { Color::Gold } else { Color::Dim });
        f.put(48, 3, "STAFF", if sf { Color::Gold } else { Color::Dim });

        for (ci, c) in g.cells.iter().enumerate() {
            let y = 4 + ci * 2;
            let sel = cf && ci == self.cell_sel;
            let tcol = match c.kind.threat {
                0..=1 => Color::Green,
                2 => Color::Blue,
                3 => Color::Gold,
                _ => Color::Red,
            };
            f.put(0, y, if sel { "▸" } else { " " }, Color::Gold);
            f.put_w(1, y, 32, &format!("#{} {}", c.kind.id, c.kind.name), if sel { Color::Bright } else { Color::Text });
            f.put(34, y, &format!("T{} {}", c.kind.threat, c.kind.contain.symbol()), tcol);
            let near = c.unrest + 1 >= c.limit();
            let mut x = f.put(3, y + 1, &meter(c.unrest, c.limit(), c.limit()), if near { Color::Red } else { Color::Dim });
            x += 1;
            for w in self.works() {
                let i = w.index();
                let (mark, col) = if !c.known[i] {
                    ('?', Color::Dim)
                } else {
                    match c.kind.react[i] {
                        React::Good => ('✓', Color::Green),
                        React::Neutral => ('·', Color::Text),
                        React::Bad => ('✗', Color::Red),
                        React::Refuse => ('!', Color::Gold),
                    }
                };
                x = f.put(x, y + 1, &w.key().to_ascii_uppercase().to_string(), Color::Dim);
                x = f.put(x, y + 1, &format!("{mark} "), col);
            }
            let workers = g.active_staff().filter(|(_, s)| s.assign.map(|a| a.0) == Some(ci)).count();
            if workers > 0 {
                f.put(x, y + 1, &format!("◆{workers}"), Color::Blue);
            }
            if c.kind.nocturnal {
                f.put(41, y + 1, "☾", Color::Violet);
            }
            if sel {
                f.highlight(0, y, 46);
            }
        }

        let roster: Vec<usize> = g.active_staff().map(|(i, _)| i).collect();
        for (pos, &si) in roster.iter().enumerate() {
            let s = &g.staff[si];
            let y = 4 + pos * 2;
            if y + 1 >= 18 {
                break;
            }
            let sel = sf && pos == self.staff_sel;
            f.put(47, y, if sel { "▸" } else { " " }, Color::Gold);
            let x = f.put(48, y, &s.name, if sel { Color::Bright } else { Color::Text });
            let mut tag = format!(" {}", s.trait_.name());
            if s.host {
                tag.push_str(" ·host");
            }
            f.put(x, y, &tag, Color::Dim);
            let bc = if s.body <= 1 { Color::Red } else { Color::Text };
            let mc = if s.mind <= 1 { Color::Red } else { Color::Text };
            let mut x = f.put(49, y + 1, "B", Color::Dim);
            x = f.put(x, y + 1, &meter(s.body, STAT_MAX, STAT_MAX), bc);
            x = f.put(x, y + 1, " M", Color::Dim);
            x = f.put(x, y + 1, &meter(s.mind, STAT_MAX, STAT_MAX), mc);
            let job = if s.lost_next {
                ("lost hours".to_string(), Color::Red)
            } else {
                match s.assign {
                    Some((ci, w)) => (format!("{} #{}", w.short(), g.cells[ci].kind.id), Color::Blue),
                    None => ("rest".to_string(), Color::Dim),
                }
            };
            f.put(x + 1, y + 1, &job.0, job.1);
            if sel {
                f.highlight(47, y, 33);
            }
        }

        f.hline(18, Color::Dim);
        let log: Vec<&(String, Tone)> = g.log.iter().rev().take(5).collect();
        for (i, (t, tone)) in log.iter().rev().enumerate() {
            f.put_w(1, 19 + i, W - 2, t, tone_color(*tone));
        }
        f.put_w(0, H - 1, W, " ↑↓ pick · Tab switch · Enter assign · r rest · Space shift · l log · ? help", Color::Dim);
    }

    fn draw_pick_cell(&self, f: &mut Frame, staff: usize, sel: usize) {
        let g = self.game.as_ref().unwrap();
        let n = g.cells.len() + 1;
        f.panel(10, 3, 60, n + 4, &format!("Assign {}", g.staff[staff].name), Color::Gold);
        for (i, c) in g.cells.iter().enumerate() {
            let y = 5 + i;
            f.put_w(13, y, 54, &format!("#{} {}   unrest {}/{}", c.kind.id, c.kind.name, c.unrest, c.limit()), if i == sel { Color::Bright } else { Color::Text });
            if i == sel {
                f.put(12, y, "▸", Color::Gold);
                f.highlight(12, y, 56);
            }
        }
        let y = 5 + g.cells.len();
        f.put(13, y, "Rest this shift (recover Body and Mind)", if sel == n - 1 { Color::Bright } else { Color::Dim });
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
        f.panel(8, 3, 64, works.len() + 7, &format!("{} → {}", g.staff[staff].name, c.kind.name), Color::Gold);
        for (i, w) in works.iter().enumerate() {
            let y = 5 + i;
            let known = if c.known[w.index()] { game::react_word(c.kind.react[w.index()]) } else { "unknown" };
            let col = if !c.known[w.index()] {
                Color::Dim
            } else {
                match c.kind.react[w.index()] {
                    React::Good => Color::Green,
                    React::Neutral => Color::Text,
                    React::Bad => Color::Red,
                    React::Refuse => Color::Gold,
                }
            };
            f.put(11, y, &format!("[{}] {:<8}", w.key(), w.name()), if i == sel { Color::Bright } else { Color::Text });
            f.put(26, y, w.help(), Color::Dim);
            f.put(61, y, known, col);
            if i == sel {
                f.put(10, y, "▸", Color::Gold);
                f.highlight(10, y, 61);
            }
        }
        if c.kind.nocturnal {
            f.put(11, 6 + works.len(), "☾ Worse at night: harmless work turns dangerous on the night shift.", Color::Violet);
        }
        f.put_w(0, H - 1, W, " ↑↓ or letter to choose · Enter confirm · Esc back", Color::Dim);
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
        let c = &g.cells[cell];
        let k = c.kind;
        f.put(2, 4, &format!("FILE #{}", k.id), Color::Dim);
        f.put(2, 5, k.name, Color::Bright);
        let src = if k.record { "From the B.A.C. compendium" } else { "Written for this game" };
        f.put(2, 6, &format!("Threat {} · containment {} {} · {}{}", k.threat, game::contain_name(k.contain), k.contain.symbol(), src, if k.nocturnal { " · ☾ nocturnal" } else { "" }), Color::Dim);
        let mut y = 8;
        for line in wrap(k.blurb, 74) {
            f.put(2, y, &line, Color::Text);
            y += 1;
        }
        y += 1;
        f.put(2, y, "Known reactions", Color::Gold);
        y += 1;
        for w in self.works() {
            let i = w.index();
            let (word, col) = if c.known[i] {
                (game::react_word(k.react[i]), match k.react[i] {
                    React::Good => Color::Green,
                    React::Neutral => Color::Text,
                    React::Bad => Color::Red,
                    React::Refuse => Color::Gold,
                })
            } else {
                ("unknown", Color::Dim)
            };
            f.put(4, y, &format!("{:<8}", w.name()), Color::Text);
            f.put(14, y, word, col);
            y += 1;
        }
        y += 1;
        f.put(2, y, &format!("Research {}/{}", c.research, game::RESEARCH_STEPS[2]), Color::Gold);
        y += 1;
        if c.rule_known {
            for line in wrap(&format!("Rule: {}", k.rule), 74) {
                f.put(4, y, &line, Color::Bright);
                y += 1;
            }
        } else {
            f.put(4, y, "Rule: not understood yet. Observe it, carefully.", Color::Dim);
            y += 1;
        }
        if c.breaches > 0 {
            f.put(4, y, &format!("Breaches so far: {}", c.breaches), Color::Red);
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

    fn draw_help(&self, f: &mut Frame) {
        let lines: &[(&str, Color)] = &[
            ("HOW A SHIFT WORKS", Color::Gold),
            ("", Color::Text),
            ("Give each staff member a job: a cell and a kind of work. Then press Space.", Color::Text),
            ("Each anomaly reacts its own way to Observe, Tend, Talk, Seal (and Extract).", Color::Text),
            ("  ✓ safe: calms it and pays   · harmless   ✗ dangerous: unrest +2, harm   ! nerve", Color::Text),
            ("You only know a reaction once someone has tried it, or research reveals it.", Color::Text),
            ("Observing teaches the most. At 10 research you learn its containment rule.", Color::Text),
            ("", Color::Text),
            ("Unrest fills the bar under each cell. A full bar is a BREACH: staff get hurt,", Color::Text),
            ("Exposure rises, neighbours stir. Cells nobody handled well drift up overnight.", Color::Text),
            ("☾ anomalies are worse on the night shift. Resting heals Body and Mind.", Color::Text),
            ("", Color::Text),
            ("Body 0: dead. Mind 0: they quit. Losing staff raises Exposure.", Color::Text),
            ("Meet the day's quota or take a strike. 3 strikes or full Exposure ends the run.", Color::Text),
            ("Survive ten days to win. Each run deals different anomalies and staff.", Color::Text),
            ("", Color::Text),
            ("B.A.C.: safe and harmless work earns Data.  Collector: only Extract earns Energy.", Color::Dim),
        ];
        for (i, (t, c)) in lines.iter().enumerate() {
            f.put(3, 2 + i, t, *c);
        }
        f.put_w(0, H - 1, W, " any key back", Color::Dim);
    }

    fn draw_over(&self, f: &mut Frame) {
        let Some(g) = &self.game else { return };
        let (title, text, col) = match g.over.clone().unwrap_or(Ending::Won) {
            Ending::Won => ("THE BRANCH HOLDS", "Ten days, and the Reach never heard a thing. Someone else takes the next rotation.", Color::Green),
            Ending::Exposed => ("EXPOSED", "Too many people saw too much. The branch is closed by morning, and quietly moved.", Color::Red),
            Ending::Defunded => ("DEFUNDED", "Three missed quotas. Your access badge stops working at the gate.", Color::Red),
            Ending::Empty => ("NO ONE LEFT", "The roster is empty. Only the anomalies are still on shift.", Color::Red),
        };
        f.put(10, 5, title, col);
        for (i, l) in wrap(text, 60).iter().enumerate() {
            f.put(10, 7 + i, l, Color::Text);
        }
        let lost = g.staff.iter().filter(|s| s.gone.is_some()).count();
        let rules = g.cells.iter().filter(|c| c.rule_known).count();
        let stats = [
            format!("{} · day {} of {}", g.side.branch(), g.day.min(DAYS), DAYS),
            format!("{} {} produced in total", g.total_output, g.side.output()),
            format!("Staff lost: {lost} · rules learned: {rules}/{}", g.cells.len()),
            format!("Score {}", g.score()),
        ];
        for (i, s) in stats.iter().enumerate() {
            f.put(10, 11 + i, s, if i == 3 { Color::Gold } else { Color::Dim });
        }
        for (i, s) in g.staff.iter().filter(|s| s.gone.is_some()).take(5).enumerate() {
            f.put(10, 16 + i, &format!("  {} — {}", s.name, s.gone.as_deref().unwrap_or("")), Color::Dim);
        }
        f.put_w(0, H - 1, W, " Enter: back to the title", Color::Dim);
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

    fn press(app: &mut App, keys: &[Key]) {
        for k in keys {
            app.key(*k);
        }
    }

    #[test]
    fn title_to_assignment_to_shift() {
        let mut app = App::new(11);
        press(&mut app, &[Key::Enter]);
        assert!(app.game.is_some());
        // staff 0 → cell 0 → Observe
        press(&mut app, &[Key::Enter, Key::Enter, Key::Char('o')]);
        assert_eq!(app.game.as_ref().unwrap().staff[0].assign, Some((0, Work::Observe)));
        press(&mut app, &[Key::Char(' ')]);
        assert_eq!(app.game.as_ref().unwrap().shift, Shift::Afternoon);
        let text = app.render().text();
        assert!(text.contains("REACH BRANCH"));
        assert!(text.contains("AFTERNOON shift"));
    }

    #[test]
    fn bureau_has_no_extract_option() {
        let mut app = App::new(5);
        press(&mut app, &[Key::Enter, Key::Enter, Key::Enter]);
        assert!(!app.render().text().contains("[x] Extract"));
        let mut app = App::new(5);
        press(&mut app, &[Key::Down, Key::Enter, Key::Enter, Key::Enter]);
        assert!(app.render().text().contains("[x] Extract"));
    }

    #[test]
    fn every_screen_renders_without_panicking() {
        let mut app = App::new(3);
        let _ = app.render();
        press(&mut app, &[Key::Enter]);
        for k in [Key::Char('?'), Key::Esc, Key::Char('l'), Key::Esc, Key::Tab, Key::Enter, Key::Right, Key::Esc] {
            app.key(k);
            let _ = app.render();
        }
        // play idle until the run ends, rendering each step
        for _ in 0..60 {
            app.key(Key::Char('c')); // leave the shop if open (does nothing elsewhere)
            app.key(Key::Char(' '));
            let f = app.render();
            assert_eq!(f.cells.len(), W * H);
            if app.game.as_ref().is_some_and(|g| g.over.is_some()) {
                break;
            }
        }
        assert!(app.render().text().contains("Score"));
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
