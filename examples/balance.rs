//! Plays many runs with simple strategies and prints how they end, to check the balance.
//! Usage: cargo run --release --example balance
use reach_branch::chamber::{self, STIMULI};
use reach_branch::data::{React, Work, WORKS};
use reach_branch::game::{Ending, Game, Mood, Side};

#[derive(Clone, Copy, PartialEq)]
enum Tests {
    Never,
    /// Tries everything new, and calms it before it gets angry.
    Careful,
    /// Provokes it for the rare findings, then calms it down.
    Provoke,
}

/// The best work the branch knows for a cell; unknown work counts as a gamble.
fn best_work(g: &Game, ci: usize) -> (Work, i32) {
    let c = &g.cells[ci];
    WORKS
        .iter()
        .filter(|w| **w != Work::Extract || g.side == Side::Collector)
        .map(|w| {
            let i = w.index();
            let mut v = match (c.known[i], c.kind.react[i]) {
                (false, _) => 2,
                (true, React::Good) => 4 + c.kind.threat as i32 + c.unrest as i32,
                (true, React::Neutral) => 1,
                (true, _) => -5,
            };
            if *w == Work::Extract {
                v += if c.mood() == Mood::Angry { -8 } else { 5 };
            }
            (*w, v)
        })
        .max_by_key(|x| x.1)
        .unwrap()
}

fn run_test(g: &mut Game, how: Tests) {
    // The cell with the most left to learn, not already angry; a healthy tester.
    let Some(ci) = (0..g.cells.len()).filter(|c| !g.cells[*c].rule_known && g.cells[*c].mood() != Mood::Angry).min_by_key(|c| (g.cells[*c].kind.threat, g.cells[*c].findings())) else { return };
    let Some(si) = g.active_staff().filter(|(_, s)| !s.lost_next && s.mind >= 4 && s.body >= 3).map(|(i, _)| i).next() else { return };
    if g.begin_test(si, ci).is_err() {
        return;
    }
    while let Some(t) = g.test.clone() {
        if t.done {
            break;
        }
        let c = &g.cells[ci];
        let p = chamber::profile(c.kind.id);
        let room = c.limit() as i32 - c.unrest as i32; // steps before a breach
        // Only uses what it has learned; an unknown stimulus is treated as a possible +2.
        let guess = |i: usize| -> i32 {
            if !c.stimuli[i] { return 2; }
            if i == 4 && c.kind.react[2] == React::Refuse { return 2; }
            if p.effects[i].0 < 0 { (p.effects[i].0 + t.uses[i] as i8).min(0) as i32 } else { p.effects[i].0 as i32 }
        };
        let phone = |i: usize| c.kind.id == "0731" && i == 1 && !g.staff[si].answered.is_empty();
        let angry = c.mood() == Mood::Angry;
        let wind_down = t.left <= 2 || (how == Tests::Careful && angry);
        let pick = (0..STIMULI.len()).filter(|i| guess(*i) < room && !phone(*i)).max_by_key(|i| {
            let new = !c.stimuli[*i] as i32;
            let d = guess(*i);
            if wind_down {
                -d * 3
            } else if angry {
                (!c.angry_tried[*i]) as i32 * 5 - d * 2
            } else if how == Tests::Provoke && c.stimuli.iter().filter(|s| **s).count() >= 4 {
                d * 2
            } else {
                new * 5 - d
            }
        });
        match pick {
            Some(i) => g.stimulate(STIMULI[i]),
            None => break,
        }
    }
    g.end_test();
}

fn play(seed: u64, side: Side, how: Tests) -> Game {
    let mut g = Game::new(seed, side);
    let mut day = 1;
    while g.over.is_none() {
        if how != Tests::Never {
            run_test(&mut g, how);
        }
        let staff: Vec<usize> = g.active_staff().map(|(i, _)| i).collect();
        let mut cells: Vec<usize> = (0..g.cells.len()).collect();
        cells.sort_by_key(|c| -(g.cells[*c].unrest as i32 * 3 - g.cells[*c].limit() as i32 * 2 + best_work(&g, *c).1));
        let mut n = 0;
        for si in staff {
            let s = &g.staff[si];
            if s.tested.is_some() {
                continue;
            }
            let job = if s.body <= 2 || s.mind <= 2 { None } else { let c = cells[n % cells.len()]; n += 1; Some((c, best_work(&g, c).0)) };
            let _ = g.assign(si, job);
        }
        if g.over.is_some() {
            break;
        }
        g.run_shift();
        if g.day != day {
            day = g.day;
            if g.active_staff().count() < 6 {
                let _ = g.hire();
            }
            for ci in 0..g.cells.len() {
                if g.cells[ci].mood() == Mood::Angry {
                    let _ = g.reinforce(ci);
                }
            }
        }
    }
    g
}

fn main() {
    const N: u64 = 2000;
    println!("{:<10} {:<9} {:>5} {:>8} {:>9} {:>6} {:>6} {:>6} {:>7}", "side", "tests", "won", "exposed", "defunded", "empty", "rules", "lost", "score");
    for side in [Side::Bureau, Side::Collector] {
        for (name, how) in [("never", Tests::Never), ("careful", Tests::Careful), ("provoke", Tests::Provoke)] {
            let (mut ends, mut rules, mut lost, mut score) = ([0u64; 4], 0, 0, 0u64);
            for seed in 0..N {
                let g = play(seed, side, how);
                ends[match g.over { Some(Ending::Won) => 0, Some(Ending::Exposed) => 1, Some(Ending::Defunded) => 2, _ => 3 }] += 1;
                rules += g.cells.iter().filter(|c| c.rule_known).count();
                lost += g.staff.iter().filter(|s| s.gone.is_some()).count();
                score += g.score() as u64;
            }
            let pc = |n: u64| format!("{}%", n * 100 / N);
            println!("{:<10} {:<9} {:>5} {:>8} {:>9} {:>6} {:>6.1} {:>6.1} {:>7}", format!("{side:?}"), name, pc(ends[0]), pc(ends[1]), pc(ends[2]), pc(ends[3]), rules as f64 / N as f64, lost as f64 / N as f64, score / N);
        }
    }
}
