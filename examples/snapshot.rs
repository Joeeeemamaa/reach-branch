//! Prints one frame as the browser grid (characters, then styles), for screenshots.
//! Usage: cargo run --example snapshot -- <seed> "<keys>"   (keys: U D L R E=Enter S=Esc T=Tab, others literal)
use reach_branch::ui::{App, Key};

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let keys = args.next().unwrap_or_default();
    let mut app = App::new(seed);
    for c in keys.chars() {
        app.key(match c {
            'U' => Key::Up,
            'D' => Key::Down,
            'L' => Key::Left,
            'R' => Key::Right,
            'E' => Key::Enter,
            'S' => Key::Esc,
            'T' => Key::Tab,
            '_' => Key::Char(' '),
            c => Key::Char(c),
        });
        while app.tick() {}
    }
    print!("{}", app.render().to_grid());
}
