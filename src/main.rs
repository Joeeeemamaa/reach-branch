//! Terminal front end: raw key input, ANSI drawing. No dependencies: Windows console calls on Windows,
//! `stty` elsewhere.

use reach_branch::ui::{App, Key};
use std::io::{Read, Write};

fn main() {
    let seed = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1));

    let _guard = term::Raw::enter();
    let mut out = std::io::stdout();
    let _ = write!(out, "\x1b[?1049h\x1b[?25l\x1b[2J");
    let mut app = App::new(seed);
    let save = save_path();
    if let Some(text) = save.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
        app.load(&text);
    }
    // Keys come from a reader thread so the screen can animate between key presses.
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buf = [0u8; 64];
        while let Ok(n) = stdin.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let frame_time = std::time::Duration::from_millis(70);
    let idle_time = std::time::Duration::from_millis(400);
    loop {
        let _ = write!(out, "{}", app.render().to_ansi());
        let _ = out.flush();
        let wait = if app.animating() { Some(frame_time) } else { app.idling().then_some(idle_time) };
        let bytes = if let Some(wait) = wait {
            match rx.recv_timeout(wait) {
                Ok(b) => Some(b),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            }
        } else {
            match rx.recv() {
                Ok(b) => Some(b),
                Err(_) => break,
            }
        };
        match bytes {
            Some(b) => {
                for key in parse_keys(&b) {
                    app.key(key);
                }
            }
            None => {
                if app.animating() {
                    app.tick();
                } else {
                    app.idle();
                }
            }
        }
        if let (Some(text), Some(p)) = (app.unsaved(), &save) {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(p, text);
        }
        if app.quit {
            break;
        }
    }
    let _ = write!(out, "\x1b[0m\x1b[?25h\x1b[?1049l");
    let _ = out.flush();
}

/// Where the archive is kept: next to other app data, per user.
fn save_path() -> Option<std::path::PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))
    };
    base.map(|b| b.join("reach-branch").join("archive.txt"))
}

/// Turns raw terminal bytes into keys (arrow keys arrive as ESC [ A..D).
fn parse_keys(bytes: &[u8]) -> Vec<Key> {
    let mut keys = Vec::new();
    let text = String::from_utf8_lossy(bytes);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\x1b' {
            if i + 2 < chars.len() && (chars[i + 1] == '[' || chars[i + 1] == 'O') {
                // read up to the final letter (or ~) of the sequence
                let mut j = i + 2;
                while j < chars.len() && !(chars[j].is_ascii_alphabetic() || chars[j] == '~') {
                    j += 1;
                }
                let plain = j == i + 2;
                if plain {
                    match chars[j] {
                        'A' => keys.push(Key::Up),
                        'B' => keys.push(Key::Down),
                        'C' => keys.push(Key::Right),
                        'D' => keys.push(Key::Left),
                        _ => {}
                    }
                }
                i = j + 1;
                continue;
            }
            keys.push(Key::Esc);
        } else if c == '\r' || c == '\n' {
            keys.push(Key::Enter);
        } else if c == '\t' {
            keys.push(Key::Tab);
        } else if c == '\x03' {
            // Ctrl+C (the run in progress is saved)
            keys.push(Key::Quit);
        } else if !c.is_control() {
            keys.push(Key::Char(c.to_ascii_lowercase()));
        }
        i += 1;
    }
    keys
}

#[cfg(windows)]
mod term {
    type Handle = *mut core::ffi::c_void;
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ENABLE_PROCESSED_INPUT: u32 = 0x1;
    const ENABLE_LINE_INPUT: u32 = 0x2;
    const ENABLE_ECHO_INPUT: u32 = 0x4;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x200;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x4;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(n: u32) -> Handle;
        fn GetConsoleMode(h: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: Handle, mode: u32) -> i32;
        fn SetConsoleOutputCP(cp: u32) -> i32;
        fn GetConsoleOutputCP() -> u32;
    }

    pub struct Raw {
        input: (Handle, u32),
        output: (Handle, u32),
        cp: u32,
    }

    impl Raw {
        pub fn enter() -> Raw {
            unsafe {
                let hi = GetStdHandle(STD_INPUT_HANDLE);
                let ho = GetStdHandle(STD_OUTPUT_HANDLE);
                let (mut mi, mut mo) = (0u32, 0u32);
                GetConsoleMode(hi, &mut mi);
                GetConsoleMode(ho, &mut mo);
                let cp = GetConsoleOutputCP();
                SetConsoleOutputCP(65001);
                SetConsoleMode(hi, (mi & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT)) | ENABLE_VIRTUAL_TERMINAL_INPUT);
                SetConsoleMode(ho, mo | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
                Raw { input: (hi, mi), output: (ho, mo), cp }
            }
        }
    }

    impl Drop for Raw {
        fn drop(&mut self) {
            unsafe {
                SetConsoleMode(self.input.0, self.input.1);
                SetConsoleMode(self.output.0, self.output.1);
                SetConsoleOutputCP(self.cp);
            }
        }
    }
}

#[cfg(not(windows))]
mod term {
    use std::process::{Command, Stdio};

    pub struct Raw;

    impl Raw {
        pub fn enter() -> Raw {
            let _ = Command::new("stty").args(["raw", "-echo"]).stdin(Stdio::inherit()).status();
            Raw
        }
    }

    impl Drop for Raw {
        fn drop(&mut self) {
            let _ = Command::new("stty").arg("sane").stdin(Stdio::inherit()).status();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_arrows_enter_and_letters() {
        assert_eq!(
            parse_keys(b"\x1b[A\x1b[Bk\r \t\x1b"),
            vec![Key::Up, Key::Down, Key::Char('k'), Key::Enter, Key::Char(' '), Key::Tab, Key::Esc]
        );
        assert_eq!(parse_keys(b"\x1b[1;5Cx"), vec![Key::Char('x')]); // ctrl+right is skipped whole
    }
}
