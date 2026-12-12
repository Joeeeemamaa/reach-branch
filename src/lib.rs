//! Reach Branch: a containment-management roguelike set in Veridion.
//! The rules live in `game`, the screens in `ui`; `main.rs` runs it in a terminal and the
//! exported functions below run it in a browser (WebAssembly).

pub mod arrivals;
pub mod chamber;
pub mod data;
pub mod frame;
pub mod game;
pub mod people;
pub mod rng;
pub mod ui;

#[cfg(target_arch = "wasm32")]
mod web {
    use crate::ui::{App, Key};
    use std::sync::Mutex;

    static APP: Mutex<Option<App>> = Mutex::new(None);
    static OUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    /// Starts the app with a seed (two halves, since JS numbers are 53-bit).
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_start(seed_lo: u32, seed_hi: u32) {
        *APP.lock().unwrap() = Some(App::new(((seed_hi as u64) << 32) | seed_lo as u64));
    }

    /// Sends a key: 1-4 arrows (up, down, left, right), 9 Tab, 13 Enter, 27 Esc, otherwise a character code.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_key(code: u32) {
        let key = match code {
            1 => Key::Up,
            2 => Key::Down,
            3 => Key::Left,
            4 => Key::Right,
            9 => Key::Tab,
            13 => Key::Enter,
            27 => Key::Esc,
            c => match char::from_u32(c) {
                Some(ch) => Key::Char(ch),
                None => return,
            },
        };
        if let Some(app) = APP.lock().unwrap().as_mut() {
            app.key(key);
        }
    }

    /// Renders the screen into the output buffer (see Frame::to_grid) and returns its length in bytes.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_render() -> u32 {
        let html = APP.lock().unwrap().as_ref().map(|a| a.render().to_grid()).unwrap_or_default();
        let mut out = OUT.lock().unwrap();
        *out = html.into_bytes();
        out.len() as u32
    }

    /// Advances the shift animation one frame. Returns 1 while it is still running.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_tick() -> u32 {
        APP.lock().unwrap().as_mut().map(|a| a.tick() as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn rb_out_ptr() -> *const u8 {
        OUT.lock().unwrap().as_ptr()
    }
}
