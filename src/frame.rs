//! An 80×25 grid of styled characters. The terminal prints it with ANSI codes; the browser gets HTML.

pub const W: usize = 80;
pub const H: usize = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Dim,
    Text,
    Bright,
    Gold,
    Green,
    Red,
    Blue,
    Violet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub fg: Color,
    /// Highlighted (selected row).
    pub sel: bool,
}

impl Style {
    pub const fn of(fg: Color) -> Self {
        Style { fg, sel: false }
    }
}

pub struct Frame {
    pub cells: Vec<(char, Style)>,
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl Frame {
    pub fn new() -> Self {
        Frame { cells: vec![(' ', Style::of(Color::Text)); W * H] }
    }

    /// Writes text from (x, y), clipped at the right edge. Returns the x after the text.
    pub fn put(&mut self, x: usize, y: usize, text: &str, fg: Color) -> usize {
        let mut cx = x;
        if y >= H {
            return x;
        }
        for ch in text.chars() {
            if cx >= W {
                break;
            }
            self.cells[y * W + cx] = (ch, Style::of(fg));
            cx += 1;
        }
        cx
    }

    /// Writes text clipped to a width, padding with spaces.
    pub fn put_w(&mut self, x: usize, y: usize, width: usize, text: &str, fg: Color) {
        let clipped: String = text.chars().take(width).collect();
        let end = self.put(x, y, &clipped, fg);
        for cx in end..(x + width).min(W) {
            self.cells[y * W + cx] = (' ', Style::of(fg));
        }
    }

    /// Marks a span as the selected row.
    pub fn highlight(&mut self, x: usize, y: usize, width: usize) {
        for cx in x..(x + width).min(W) {
            self.cells[y * W + cx].1.sel = true;
        }
    }

    pub fn hline(&mut self, y: usize, fg: Color) {
        for cx in 0..W {
            self.cells[y * W + cx] = ('─', Style::of(fg));
        }
    }

    pub fn clear_rect(&mut self, x: usize, y: usize, w: usize, h: usize) {
        for cy in y..(y + h).min(H) {
            for cx in x..(x + w).min(W) {
                self.cells[cy * W + cx] = (' ', Style::of(Color::Text));
            }
        }
    }

    /// A boxed panel with a title.
    pub fn panel(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str, fg: Color) {
        self.clear_rect(x, y, w, h);
        for cx in x..x + w {
            self.cells[y * W + cx] = ('─', Style::of(fg));
            self.cells[(y + h - 1) * W + cx] = ('─', Style::of(fg));
        }
        for cy in y..y + h {
            self.cells[cy * W + x] = ('│', Style::of(fg));
            self.cells[cy * W + x + w - 1] = ('│', Style::of(fg));
        }
        self.cells[y * W + x] = ('┌', Style::of(fg));
        self.cells[y * W + x + w - 1] = ('┐', Style::of(fg));
        self.cells[(y + h - 1) * W + x] = ('└', Style::of(fg));
        self.cells[(y + h - 1) * W + x + w - 1] = ('┘', Style::of(fg));
        if !title.is_empty() {
            self.put(x + 2, y, &format!(" {title} "), Color::Gold);
        }
    }

    pub fn row_text(&self, y: usize) -> String {
        self.cells[y * W..(y + 1) * W].iter().map(|c| c.0).collect()
    }

    pub fn text(&self) -> String {
        (0..H).map(|y| self.row_text(y).trim_end().to_string()).collect::<Vec<_>>().join("\n")
    }

    /// ANSI escape output for a terminal (redraws from the top-left).
    pub fn to_ansi(&self) -> String {
        let mut out = String::from("\x1b[H");
        for y in 0..H {
            let mut last: Option<Style> = None;
            for x in 0..W {
                let (ch, st) = self.cells[y * W + x];
                if last != Some(st) {
                    out.push_str("\x1b[0m");
                    out.push_str(ansi(st.fg));
                    if st.sel {
                        out.push_str("\x1b[48;5;236m");
                    }
                    last = Some(st);
                }
                out.push(ch);
            }
            out.push_str("\x1b[0m");
            if y + 1 < H {
                out.push_str("\r\n");
            }
        }
        out
    }

    /// Compact grid for the browser canvas: 25 lines of characters, then 25 lines of styles
    /// (one hex digit per cell: color 0-7, +8 when selected).
    pub fn to_grid(&self) -> String {
        let mut out = String::new();
        for y in 0..H {
            out.extend(self.cells[y * W..(y + 1) * W].iter().map(|c| c.0));
            out.push('\n');
        }
        for y in 0..H {
            for c in &self.cells[y * W..(y + 1) * W] {
                let v = c.1.fg as u32 + if c.1.sel { 8 } else { 0 };
                out.push(char::from_digit(v, 16).unwrap());
            }
            out.push('\n');
        }
        out
    }

    /// HTML spans for the browser: one class per color, plus `s` for the selected row.
    pub fn to_html(&self) -> String {
        let mut out = String::new();
        for y in 0..H {
            let mut x = 0;
            while x < W {
                let st = self.cells[y * W + x].1;
                let mut run = String::new();
                while x < W && self.cells[y * W + x].1 == st {
                    match self.cells[y * W + x].0 {
                        '&' => run.push_str("&amp;"),
                        '<' => run.push_str("&lt;"),
                        '>' => run.push_str("&gt;"),
                        c => run.push(c),
                    }
                    x += 1;
                }
                out.push_str(&format!("<span class=\"c{}{}\">{}</span>", st.fg as u8, if st.sel { " s" } else { "" }, run));
            }
            out.push('\n');
        }
        out
    }
}

fn ansi(c: Color) -> &'static str {
    match c {
        Color::Dim => "\x1b[38;5;244m",
        Color::Text => "\x1b[38;5;252m",
        Color::Bright => "\x1b[1;38;5;231m",
        Color::Gold => "\x1b[38;5;178m",
        Color::Green => "\x1b[38;5;114m",
        Color::Red => "\x1b[38;5;203m",
        Color::Blue => "\x1b[38;5;110m",
        Color::Violet => "\x1b[38;5;141m",
    }
}

/// A five-step meter: ▰▰▱▱▱
pub fn meter(cur: u8, max: u8, steps: u8) -> String {
    let n = if max == 0 { 0 } else { ((cur as u32 * steps as u32 + max as u32 / 2) / max as u32).min(steps as u32) as usize };
    "▰".repeat(n) + &"▱".repeat(steps as usize - n)
}

/// Splits text into lines of at most `width` characters, on spaces.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
