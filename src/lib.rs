//! Reach Branch: a containment-management roguelike set in Veridion.
//! The rules live in `game`, the screens in `ui`; `main.rs` runs it in a terminal and the
//! exported functions below run it in a browser (WebAssembly).

pub mod archive;
pub mod arrivals;
pub mod chamber;
pub mod data;
pub mod frame;
pub mod game;
pub mod people;
pub mod rng;
pub mod story;
pub mod ui;

#[cfg(target_arch = "wasm32")]
mod web {
    use crate::ui::{App, Key};
    use std::sync::Mutex;

    static APP: Mutex<Option<App>> = Mutex::new(None);
    static OUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    static IN: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    /// Makes room for a saved archive of `len` bytes and returns where to write it.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_in_ptr(len: u32) -> *mut u8 {
        let mut input = IN.lock().unwrap();
        *input = vec![0; len as usize];
        input.as_mut_ptr()
    }

    /// Loads the archive written at rb_in_ptr.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_load() {
        let text = String::from_utf8_lossy(&IN.lock().unwrap()).into_owned();
        if let Some(app) = APP.lock().unwrap().as_mut() {
            app.load(&text);
        }
    }

    /// Writes the archive to the output buffer if it changed. Returns its length, or 0.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_save() -> u32 {
        let text = APP.lock().unwrap().as_mut().and_then(|a| a.unsaved()).unwrap_or_default();
        let mut out = OUT.lock().unwrap();
        *out = text.into_bytes();
        out.len() as u32
    }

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

    /// Moves the main menu's background along. Returns 1 if there is something to redraw.
    #[unsafe(no_mangle)]
    pub extern "C" fn rb_idle() -> u32 {
        APP.lock().unwrap().as_mut().map(|a| a.idle() as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn rb_out_ptr() -> *const u8 {
        OUT.lock().unwrap().as_ptr()
    }
}
