//! Plays many runs with simple strategies and prints how they end, to check the balance.
//! Usage: cargo run --release --example balance
use reach_branch::chamber::{self, STIMULI};
use reach_branch::data::{React, Work, WORKS};
use reach_branch::game::{adjacent, Ending, Game, Mood, Response, Side};

#[derive(Clone, Copy, PartialEq)]
enum Tests {
    Never,
    /// Tries everything new, and calms it before it gets angry.
    Careful,
    /// Provokes it for the rare findings, then calms it down.
    Provoke,
}

#[derive(Clone, Copy, PartialEq)]
struct Plan {
    tests: Tests,
    /// Takes the most dangerous file instead of the safest.
    risky: bool,
    /// Deals with breaches instead of letting them run out.
    fights: bool,
}

/// Takes a file and puts it where it has the fewest neighbours.
fn arrivals(g: &mut Game, risky: bool) {
    if g.offers.is_empty() {
        return;
    }
    let threat = |i: &usize| reach_branch::data::kind(g.offers[*i]).threat;
    let offer = if risky { (0..g.offers.len()).max_by_key(threat) } else { (0..g.offers.len()).min_by_key(threat) }.unwrap();
    let room = g.free_rooms().into_iter().min_by_key(|r| g.cells.iter().filter(|c| adjacent(c.room, *r)).count()).unwrap();
    g.accept(offer, room).unwrap();
}

/// Uses what it knows to calm a loose anomaly, gambles on the rest, and holds the door near the exit.
fn fight(g: &mut Game, count: &mut [u32; 2]) {
    while let Some(e) = g.escapes.first().cloned() {
        if let Some(held) = e.result {
            count[!held as usize] += 1;
            g.close_escape();
            continue;
        }
        let Some(si) = g.active_staff().filter(|(i, _)| g.can_respond(*i).is_ok()).max_by_key(|(_, s)| s.mind.min(s.body)).map(|(i, _)| i) else { return };
        let c = &g.cells[e.cell];
        let p = chamber::profile(c.kind.id);
        let value = |i: usize| -> i32 {
            if e.last == Some(STIMULI[i]) { return 9; }
            if c.kind.id == "0731" && i == 1 { return 9; }
            if !c.stimuli[i] { return 0; }
            if i == 4 && c.kind.react[2] == React::Refuse { return if g.staff[si].mind >= 4 { -2 } else { 9 }; }
            p.effects[i].0 as i32
        };
        let best = (0..STIMULI.len()).min_by_key(|i| value(*i)).unwrap();
        let what = if !e.held && value(best) >= 0 && e.path.len() <= 2 && g.staff[si].mind.min(g.staff[si].body) > 2 { Response::Hold } else { Response::Use(STIMULI[best]) };
        if g.respond(si, what).is_err() {
            return;
        }
    }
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

fn play(seed: u64, side: Side, plan: Plan) -> (Game, [u32; 2]) {
    let how = plan.tests;
    let mut breaches = [0; 2]; // contained, got out
    let mut g = Game::new(seed, side);
    let mut day = 1;
    while g.over.is_none() {
        arrivals(&mut g, plan.risky);
        if how != Tests::Never {
            run_test(&mut g, how);
        }
        breach(&mut g, plan.fights, &mut breaches);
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
        breach(&mut g, plan.fights, &mut breaches);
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
    (g, breaches)
}

fn breach(g: &mut Game, fights: bool, count: &mut [u32; 2]) {
    if fights {
        fight(g, count);
    } else {
        count[1] += g.escapes.len() as u32;
    }
}

fn main() {
    const N: u64 = 2000;
    println!("{:<10} {:<22} {:>5} {:>8} {:>9} {:>6} {:>6} {:>6} {:>6} {:>11}", "side", "plan", "won", "exposed", "defunded", "empty", "rules", "lost", "score", "held/out");
    let plans = [
        ("no tests", Plan { tests: Tests::Never, risky: false, fights: true }),
        ("careful tests", Plan { tests: Tests::Careful, risky: false, fights: true }),
        ("provoke", Plan { tests: Tests::Provoke, risky: false, fights: true }),
        ("provoke, risky files", Plan { tests: Tests::Provoke, risky: true, fights: true }),
        ("provoke, ignore breach", Plan { tests: Tests::Provoke, risky: false, fights: false }),
    ];
    for side in [Side::Bureau, Side::Collector] {
        for (name, plan) in plans {
            let (mut ends, mut rules, mut lost, mut score, mut b) = ([0u64; 4], 0, 0, 0u64, [0u32; 2]);
            for seed in 0..N {
                let (g, breaches) = play(seed, side, plan);
                ends[match g.over { Some(Ending::Won) => 0, Some(Ending::Exposed) => 1, Some(Ending::Defunded) => 2, _ => 3 }] += 1;
                rules += g.cells.iter().filter(|c| c.rule_known).count();
                lost += g.staff.iter().filter(|s| s.gone.is_some()).count();
                score += g.score() as u64;
                b[0] += breaches[0];
                b[1] += breaches[1];
            }
            let pc = |n: u64| format!("{}%", n * 100 / N);
            let per = |n: u32| n as f64 / N as f64;
            println!("{:<10} {:<22} {:>5} {:>8} {:>9} {:>6} {:>6.1} {:>6.1} {:>6} {:>11}", format!("{side:?}"), name, pc(ends[0]), pc(ends[1]), pc(ends[2]), pc(ends[3]), rules as f64 / N as f64, lost as f64 / N as f64, score / N, format!("{:.1}/{:.1}", per(b[0]), per(b[1])));
        }
    }
}
