use std::io::{IsTerminal, Write};
use std::thread;
use std::time::Duration;

use crate::detect;
use crate::i18n::T;

pub struct Style {
    colored: bool,
}

impl Style {
    pub fn new() -> Style {
        let colored = std::io::stdout().is_terminal()
            && std::env::var_os("NO_COLOR").is_none()
            && std::env::var("TERM").map(|v| v != "dumb").unwrap_or(true);
        Style { colored }
    }

    pub fn paint(&self, code: &str, text: &str) -> String {
        if self.colored {
            format!("\x1b[{}m{}\x1b[0m", code, text)
        } else {
            text.to_string()
        }
    }

    pub fn bold(&self, text: &str) -> String {
        self.paint("1", text)
    }

    pub fn dim(&self, text: &str) -> String {
        self.paint("2", text)
    }

    pub fn green(&self, text: &str) -> String {
        self.paint("32", text)
    }

    pub fn yellow(&self, text: &str) -> String {
        self.paint("33", text)
    }

    pub fn red(&self, text: &str) -> String {
        self.paint("31", text)
    }
}

pub fn strip_ansi(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c2 in chars.by_ref() {
                    if c2.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

pub fn visible_len(text: &str) -> usize {
    strip_ansi(text).chars().count()
}

fn pad(text: &str, width: usize) -> String {
    let len = visible_len(text);
    if len >= width {
        return text.to_string();
    }
    format!("{}{}", text, " ".repeat(width - len))
}

struct Row {
    text: String,
    style: &'static str,
}

fn row(text: impl Into<String>, style: &'static str) -> Row {
    Row {
        text: text.into(),
        style,
    }
}

fn card_row(card: &detect::Card, style: &'static str) -> Row {
    let name = format!(
        "{} {}  {}  [{}]",
        '▸',
        card.name,
        detect::gpu_label(&card.vendor, &card.device),
        card.pci_addr
    );
    row(name, style)
}

fn card_detail(t: &T, card: &detect::Card) -> Row {
    let driver = card.driver.as_deref().unwrap_or(t.lbl_no_driver);
    let monitor = if card.display_capable() {
        card.connected_outputs().join(", ")
    } else {
        "-".to_string()
    };
    row(
        format!("    {}: {}    {}: {}", t.lbl_driver, driver, t.lbl_monitor, monitor),
        "",
    )
}

pub fn panel(t: &T, style: &Style, current: Option<&detect::Card>, target: &detect::Card) {
    let (vbar, arrow) = if style.colored {
        ('│', '▼')
    } else {
        ('|', 'v')
    };

    let mut top: Vec<Row> = Vec::new();
    top.push(row(t.panel_current, "1"));
    match current {
        Some(card) => {
            top.push(card_row(card, "32"));
            top.push(card_detail(t, card));
        }
        None => top.push(row(t.panel_no_active, "")),
    }
    top.push(row("", ""));

    let mut bottom: Vec<Row> = Vec::new();
    bottom.push(row("", ""));
    bottom.push(row(t.panel_target, "1;33"));
    bottom.push(card_row(target, "33"));
    bottom.push(card_detail(t, target));

    let width = top
        .iter()
        .chain(bottom.iter())
        .map(|r| visible_len(&r.text))
        .max()
        .unwrap_or(0);

    let indent = " ".repeat(width / 2);
    let mut arrows: Vec<Row> = Vec::new();
    arrows.push(row(format!("{}{}", indent, vbar), "2"));
    arrows.push(row(format!("{}{}  {}", indent, arrow, t.panel_switch), "1;33"));
    arrows.push(row(format!("{}{}", indent, vbar), "2"));

    let mut rows: Vec<Row> = Vec::new();
    rows.push(row(t.panel_title, "1;36"));
    rows.extend(top);
    rows.extend(arrows);
    rows.extend(bottom);

    let (tl, tr, bl, br, hline) = if style.colored {
        ('┌', '┐', '└', '┘', "─")
    } else {
        ('+', '+', '+', '+', "-")
    };
    let h = hline.to_string();
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{}{}{}", tl, h.repeat(width + 2), tr);
    let title = rows[0].text.clone();
    let _ = writeln!(out, "{} {} {}", vbar, pad(&title, width), vbar);
    let _ = writeln!(out, "{} {} {}", vbar, h.repeat(width), vbar);
    for r in rows.iter().skip(1) {
        let painted = if r.style.is_empty() {
            pad(&r.text, width)
        } else {
            style.paint(r.style, &pad(&r.text, width))
        };
        let _ = writeln!(out, "{} {} {}", vbar, painted, vbar);
    }
    let _ = writeln!(out, "{}{}{}", bl, h.repeat(width + 2), br);

    blink_banner(t, style, target);
}

pub fn blink_banner(t: &T, style: &Style, target: &detect::Card) {
    let text = format!(
        ">>>  {}  {}  [{}]  <<<",
        t.panel_switch, target.name, target.pci_addr
    );
    let mut out = std::io::stdout();
    if !style.colored {
        let _ = writeln!(out, "{}", text);
        return;
    }
    let frames = ["1;33", "2;33", "1;33", "2;33", "1;33"];
    for (i, code) in frames.iter().enumerate() {
        let _ = write!(out, "\r\x1b[K{}", style.paint(code, &text));
        let _ = out.flush();
        if i + 1 < frames.len() {
            thread::sleep(Duration::from_millis(160));
        }
    }
    let _ = writeln!(out);
}