//! The guisesh manuscript language (spec §5): a line-oriented, plain-text
//! description of GUI actions — one action per line, readable in an editor,
//! generatable by an LLM, reviewable before execution. This module is the
//! parser and the static validator behind `validate`; playback (T09) only
//! ever runs a [`Manuscript`] that passed [`validate`].
//!
//! Grammar summary (the full contract lives in tasks/T08-manuscript-parser.md):
//!
//! - UTF-8 text, one action per line; blank lines and full-line `#` comments
//!   are skipped. A mid-line `#` is never a comment — `ASSERT_PIXEL 1 2 #FF0000`
//!   keeps its color. Keywords are case-insensitive; string values keep case.
//! - Double-quoted strings with exactly three escapes: `\"`, `\\`, `\n`.
//!   Raw control characters inside strings are rejected. Unterminated quotes
//!   and unknown escapes are errors.
//! - Durations are integers with a unit (`500ms`, `2s`); coordinates and
//!   counts are integers. Window-relative logical coordinates, origin at the
//!   top-left of the window frame (T04 defines the transform).
//! - No shell execution, loops, macros or variables. Validation reports every
//!   problem it can find with line numbers; playback stops at the first
//!   failure at runtime.
//!
//! Instructions: TARGET, FOCUS, MOVE, RESIZE, CLICK, RIGHTCLICK, DOUBLECLICK,
//! DRAG … TO …, SCROLL <dir> <n> AT <x> <y>, KEY <chord>, KEYDOWN/KEYUP <name>,
//! TYPE "text", WAIT <dur>, SCREENSHOT "name.png", ASSERT_PIXEL <x> <y>
//! #RRGGBB [TOLERANCE <n>], WAIT_PIXEL <x> <y> #RRGGBB TIMEOUT <dur>.

use std::collections::{HashMap, HashSet};

use crate::keys;

/// Most actions one manuscript may hold (§5: bound action counts).
pub const MAX_ACTIONS: usize = 1000;
/// Most bytes one TYPE string may hold after unescaping.
pub const MAX_TYPE_BYTES: usize = 64 * 1024;
/// Longest single WAIT.
pub const MAX_WAIT_MILLIS: u64 = 60_000;
/// Longest single WAIT_PIXEL timeout.
pub const MAX_TIMEOUT_MILLIS: u64 = 30_000;
/// Largest absolute coordinate accepted at parse time (a sanity bound against
/// typos and overflow; frame-bounds checking happens at runtime, T04).
pub const COORD_LIMIT: i64 = 1_000_000;
/// Most SCROLL steps in one instruction.
pub const MAX_SCROLL_STEPS: u32 = 100;
/// Diagnostics reported per manuscript before the rest are omitted.
pub const MAX_DIAGS: usize = 50;

/// One problem found by [`validate`]: a 1-based line number (0 for
/// file-level problems) and a human-readable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for Diag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

/// Which mouse action a CLICK-family instruction means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickWhich {
    Left,
    Right,
    DoubleLeft,
}

impl ClickWhich {
    /// The instruction keyword it was parsed from, for error messages.
    fn label(self) -> &'static str {
        match self {
            ClickWhich::Left => "CLICK",
            ClickWhich::Right => "RIGHTCLICK",
            ClickWhich::DoubleLeft => "DOUBLECLICK",
        }
    }
}

/// A SCROLL direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

/// One parsed instruction with its source position. `raw` is the original
/// line text, kept for error reports and the run journal.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    /// 1-based line number in the source.
    pub line: usize,
    /// The trimmed original line.
    pub raw: String,
    pub kind: Kind,
}

/// A validated instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Bind one window instance: exactly one of id/app/title (§4).
    Target {
        id: Option<u64>,
        app: Option<String>,
        title: Option<String>,
    },
    Focus,
    Move {
        x: i64,
        y: i64,
    },
    Resize {
        w: i64,
        h: i64,
    },
    Click {
        which: ClickWhich,
        x: i64,
        y: i64,
    },
    Drag {
        from: (i64, i64),
        to: (i64, i64),
    },
    Scroll {
        direction: ScrollDirection,
        amount: u32,
        at: (i64, i64),
    },
    /// A chord's keysyms, resolved and validated at parse time.
    Key {
        chord: Vec<u32>,
    },
    KeyDown {
        keysym: u32,
        name: String,
    },
    KeyUp {
        keysym: u32,
        name: String,
    },
    Type {
        text: String,
    },
    Wait {
        millis: u64,
    },
    Screenshot {
        filename: String,
    },
    AssertPixel {
        x: i64,
        y: i64,
        color: [u8; 3],
        tolerance: Option<u8>,
    },
    WaitPixel {
        x: i64,
        y: i64,
        color: [u8; 3],
        timeout_millis: u64,
    },
}

/// A fully parsed manuscript. Only returned when validation found nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Manuscript {
    pub actions: Vec<Action>,
}

impl Manuscript {
    /// Number of actions by kind family — for the validate summary and the
    /// run journal (T03).
    pub fn action_counts(&self) -> HashMap<&'static str, usize> {
        let mut counts = HashMap::new();
        for a in &self.actions {
            let family = match a.kind {
                Kind::Target { .. } => "target",
                Kind::Focus => "focus",
                Kind::Move { .. } | Kind::Resize { .. } => "window-geometry",
                Kind::Click { .. } | Kind::Drag { .. } | Kind::Scroll { .. } => "pointer",
                Kind::Key { .. }
                | Kind::KeyDown { .. }
                | Kind::KeyUp { .. }
                | Kind::Type { .. } => "keyboard",
                Kind::Wait { .. } => "wait",
                Kind::Screenshot { .. } => "screenshot",
                Kind::AssertPixel { .. } | Kind::WaitPixel { .. } => "assertion",
            };
            *counts.entry(family).or_insert(0) += 1;
        }
        counts
    }
}

/// Parse and statically validate a manuscript. `Err` carries every problem
/// found (up to [`MAX_DIAGS`]); the manuscript is only returned when the
/// list would be empty. Never touches the daemon or the desktop: this is
/// the check `validate` runs before anything can be injected (§5, §7).
pub fn validate(source: &str) -> Result<Manuscript, Vec<Diag>> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source); // tolerate a BOM
    let mut v = Validator::default();
    for (i, raw) in source.lines().enumerate() {
        // str::lines already strips a trailing \r, so CRLF files work.
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue; // blank line or full-line comment
        }
        match parse_line(i + 1, trimmed) {
            Ok(action) => v.actions.push(action),
            Err(message) => v.err(i + 1, message),
        }
    }
    v.check_cross_line();
    if v.diags.is_empty() {
        Ok(Manuscript {
            actions: v.actions.clone(),
        })
    } else {
        Err(v.diags)
    }
}

/* ----- per-line parsing ----- */

#[derive(Default)]
struct Validator {
    actions: Vec<Action>,
    diags: Vec<Diag>,
    omitted: bool,
}

impl Validator {
    fn err(&mut self, line: usize, message: String) {
        if self.diags.len() < MAX_DIAGS {
            self.diags.push(Diag { line, message });
        } else if !self.omitted {
            self.omitted = true;
            self.diags.push(Diag {
                line: 0,
                message: format!("... further diagnostics omitted (showing the first {MAX_DIAGS})"),
            });
        }
    }

    /// Checks that need more than one line: the TARGET binding rule, held-key
    /// balance and duplicate screenshot names (§4, §5).
    fn check_cross_line(&mut self) {
        // Clone so `err` can borrow `diags` mutably while iterating.
        let actions = self.actions.clone();
        if actions.len() > MAX_ACTIONS {
            let line = actions[MAX_ACTIONS].line;
            self.err(
                line,
                format!(
                    "manuscript has {} actions; the limit is {MAX_ACTIONS}",
                    actions.len()
                ),
            );
        }
        let mut bound = false;
        // keysym -> (name as written, line of its KEYDOWN)
        let mut held: HashMap<u32, (String, usize)> = HashMap::new();
        let mut shots: HashSet<String> = HashSet::new();
        for a in &actions {
            match &a.kind {
                Kind::Target { .. } => bound = true,
                Kind::Wait { .. } | Kind::Screenshot { .. } => {}
                _ if !bound => {
                    self.err(
                        a.line,
                        format!(
                            "{} needs a TARGET first — bind the window instance to drive",
                            keyword_of(a)
                        ),
                    );
                }
                _ => {}
            }
            if let Kind::KeyDown { keysym, name } = &a.kind {
                if let Some((_, line)) = held.get(keysym) {
                    self.err(
                        a.line,
                        format!("{name} is already held (KEYDOWN at line {line}); release it before pressing again"),
                    );
                } else {
                    held.insert(*keysym, (name.clone(), a.line));
                }
            }
            if let Kind::KeyUp { keysym, name } = &a.kind {
                match held.remove(keysym) {
                    None => self.err(a.line, format!("KEYUP {name} has no matching KEYDOWN")),
                    Some(_) => {}
                }
            }
            if let Kind::Screenshot { filename } = &a.kind {
                if !shots.insert(filename.clone()) {
                    self.err(
                        a.line,
                        format!(
                            "SCREENSHOT {filename:?} duplicates an earlier one; names must be unique within a run"
                        ),
                    );
                }
            }
        }
        // Sorted so repeated runs report the same problems in the same order.
        let mut still_held: Vec<(usize, u32, String)> = held
            .into_iter()
            .map(|(keysym, (name, line))| (line, keysym, name))
            .collect();
        still_held.sort();
        for (line, keysym, name) in still_held {
            self.err(
                line,
                format!("{name} (keysym {keysym:#x}) is still held at the end of the manuscript — add a KEYUP or remove the KEYDOWN"),
            );
        }
    }
}

/// The instruction keyword as written, for error messages.
fn keyword_of(a: &Action) -> String {
    a.raw.split_whitespace().next().unwrap_or("?").to_string()
}

#[derive(Debug)]
enum Tok {
    Bare(String),
    Quoted(String),
}

impl Tok {
    fn text(&self) -> &str {
        match self {
            Tok::Bare(s) | Tok::Quoted(s) => s,
        }
    }
    fn describe(&self) -> String {
        match self {
            Tok::Bare(s) => format!("{s:?}"),
            Tok::Quoted(s) => format!("\"{s}\""),
        }
    }
}

/// Split one line into tokens. Whitespace separates bare tokens; a `"` starts
/// a double-quoted section anywhere (so `id="42"` lexes as `id=` + `"42"`) and
/// may not contain raw control characters. Escapes inside quotes are exactly
/// `\"`, `\\` and `\n`; anything else is an error (§5).
fn tokenize(line: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = line.chars().collect();
    let mut toks = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            ' ' | '\t' => {
                if !buf.is_empty() {
                    toks.push(Tok::Bare(std::mem::take(&mut buf)));
                }
                i += 1;
            }
            '"' => {
                if !buf.is_empty() {
                    toks.push(Tok::Bare(std::mem::take(&mut buf)));
                }
                i += 1;
                let mut s = String::new();
                loop {
                    if i >= chars.len() {
                        return Err("unterminated string (missing closing \")".into());
                    }
                    match chars[i] {
                        '"' => {
                            i += 1;
                            break;
                        }
                        '\\' => {
                            i += 1;
                            if i >= chars.len() {
                                return Err(
                                    "a backslash at the end of the line is not an escape".into()
                                );
                            }
                            s.push(match chars[i] {
                                '"' => '"',
                                '\\' => '\\',
                                'n' => '\n',
                                other => {
                                    return Err(format!(
                                        "unknown escape \\{other} in a string (the valid escapes are \\\" \\\\ and \\n)"
                                    ))
                                }
                            });
                            i += 1;
                        }
                        c if (c as u32) < 0x20 => {
                            return Err(format!(
                                "control character U+{:04X} inside a string is not allowed; use the \\n escape for newlines",
                                c as u32
                            ));
                        }
                        c => {
                            s.push(c);
                            i += 1;
                        }
                    }
                }
                toks.push(Tok::Quoted(s));
            }
            c => {
                buf.push(c);
                i += 1;
            }
        }
    }
    if !buf.is_empty() {
        toks.push(Tok::Bare(buf));
    }
    Ok(toks)
}

type Parsed = Result<Kind, String>;

fn parse_line(line_no: usize, trimmed: &str) -> Result<Action, String> {
    let toks = tokenize(trimmed)?;
    let mut it = toks.into_iter().peekable();
    let first = it.next().ok_or_else(|| "empty instruction".to_string())?;
    let keyword = match &first {
        Tok::Bare(b) => b.to_ascii_uppercase(),
        Tok::Quoted(_) => return Err("an instruction keyword must not be quoted".into()),
    };
    let kind = match keyword.as_str() {
        "TARGET" => parse_target(&mut it)?,
        "FOCUS" => {
            no_extra(&mut it)?;
            Kind::Focus
        }
        "MOVE" => {
            let (x, y) = two_ints(&mut it, "MOVE")?;
            Kind::Move { x, y }
        }
        "RESIZE" => {
            let (w, h) = two_ints(&mut it, "RESIZE")?;
            Kind::Resize { w, h }
        }
        "CLICK" => click_kind(&mut it, ClickWhich::Left)?,
        "RIGHTCLICK" => click_kind(&mut it, ClickWhich::Right)?,
        "DOUBLECLICK" => click_kind(&mut it, ClickWhich::DoubleLeft)?,
        "DRAG" => parse_drag(&mut it)?,
        "SCROLL" => parse_scroll(&mut it)?,
        "KEY" => parse_key(&mut it)?,
        "KEYDOWN" => key_down_up(&mut it, true)?,
        "KEYUP" => key_down_up(&mut it, false)?,
        "TYPE" => {
            let text = next_string(&mut it, "TYPE")?;
            if text.len() > MAX_TYPE_BYTES {
                return Err(format!(
                    "TYPE string is {} bytes; the limit is {MAX_TYPE_BYTES}",
                    text.len()
                ));
            }
            Kind::Type { text }
        }
        "WAIT" => {
            let s = next_arg(&mut it, "WAIT")?;
            let millis = parse_duration(&s, "WAIT")?;
            if millis > MAX_WAIT_MILLIS {
                return Err(format!(
                    "WAIT of {millis}ms exceeds the {MAX_WAIT_MILLIS}ms limit"
                ));
            }
            Kind::Wait { millis }
        }
        "SCREENSHOT" => {
            let filename = next_string(&mut it, "SCREENSHOT")?;
            check_screenshot_name(&filename)?;
            Kind::Screenshot { filename }
        }
        "ASSERT_PIXEL" => {
            let (x, y) = two_ints(&mut it, "ASSERT_PIXEL")?;
            let color = next_color(&mut it)?;
            let mut tolerance = None;
            if it
                .peek()
                .is_some_and(|t| t.text().eq_ignore_ascii_case("tolerance"))
            {
                it.next();
                let s = next_arg(&mut it, "TOLERANCE")?;
                let n: u32 = s
                    .parse()
                    .map_err(|_| format!("TOLERANCE must be an integer 0-255 (got {s:?})"))?;
                if n > 255 {
                    return Err(format!("TOLERANCE {n} is out of range (0-255 per channel)"));
                }
                tolerance = Some(n as u8);
            }
            no_extra(&mut it)?;
            Kind::AssertPixel {
                x,
                y,
                color,
                tolerance,
            }
        }
        "WAIT_PIXEL" => {
            let (x, y) = two_ints(&mut it, "WAIT_PIXEL")?;
            let color = next_color(&mut it)?;
            let kw = next_arg(&mut it, "WAIT_PIXEL")?;
            if !kw.eq_ignore_ascii_case("timeout") {
                return Err(format!(
                    "WAIT_PIXEL needs a TIMEOUT <duration> after the color (got {kw:?})"
                ));
            }
            let s = next_arg(&mut it, "TIMEOUT")?;
            let timeout_millis = parse_duration(&s, "WAIT_PIXEL TIMEOUT")?;
            if timeout_millis > MAX_TIMEOUT_MILLIS {
                return Err(format!(
                    "WAIT_PIXEL timeout of {timeout_millis}ms exceeds the {MAX_TIMEOUT_MILLIS}ms limit"
                ));
            }
            no_extra(&mut it)?;
            Kind::WaitPixel {
                x,
                y,
                color,
                timeout_millis,
            }
        }
        other => {
            return Err(format!(
                "unknown instruction {other:?} (see `validate --help` for the grammar)"
            ));
        }
    };
    // A line that parsed must have consumed everything.
    no_extra(&mut it)?;
    Ok(Action {
        line: line_no,
        raw: trimmed.to_string(),
        kind,
    })
}

fn click_kind(it: &mut Peekable<impl Iterator<Item = Tok>>, which: ClickWhich) -> Parsed {
    let (x, y) = two_ints(it, which.label())?;
    no_extra(it)?;
    Ok(Kind::Click { which, x, y })
}

fn parse_drag(it: &mut Peekable<impl Iterator<Item = Tok>>) -> Parsed {
    let from = two_ints(it, "DRAG")?;
    let to_kw = next_arg(it, "DRAG")?;
    if !to_kw.eq_ignore_ascii_case("to") {
        return Err(format!(
            "DRAG needs the form DRAG <x> <y> TO <x> <y> (expected \"TO\", got {to_kw:?})"
        ));
    }
    let to = two_ints(it, "DRAG")?;
    no_extra(it)?;
    Ok(Kind::Drag { from, to })
}

fn parse_scroll(it: &mut Peekable<impl Iterator<Item = Tok>>) -> Parsed {
    let dir = next_arg(it, "SCROLL")?;
    let direction = match dir.to_ascii_lowercase().as_str() {
        "up" => ScrollDirection::Up,
        "down" => ScrollDirection::Down,
        "left" => ScrollDirection::Left,
        "right" => ScrollDirection::Right,
        other => {
            return Err(format!(
                "unknown scroll direction {other:?} (use up, down, left or right)"
            ));
        }
    };
    let amount_s = next_arg(it, "SCROLL")?;
    let amount: u32 = amount_s
        .parse()
        .map_err(|_| format!("scroll amount must be an integer (got {amount_s:?})"))?;
    if amount == 0 || amount > MAX_SCROLL_STEPS {
        return Err(format!(
            "scroll amount {amount} is out of range (1-{MAX_SCROLL_STEPS})"
        ));
    }
    // AT is required (§5 safety): scrolling must never land on an unrelated
    // window because the pointer happened to be somewhere else. Documented
    // deviation from the spec's illustrative `SCROLL DOWN 3`.
    let at_kw =
        match it.next() {
            Some(t) => t.text().to_string(),
            None => return Err(
                "SCROLL needs an explicit position: SCROLL <up|down|left|right> <n> AT <x> <y> \
                 — scrolling without a position could hit an unrelated window"
                    .into(),
            ),
        };
    if !at_kw.eq_ignore_ascii_case("at") {
        return Err(format!(
            "SCROLL needs an explicit position: SCROLL <up|down|left|right> <n> AT <x> <y> \
             (expected \"AT\", got {at_kw:?}) — scrolling without a position could hit an \
             unrelated window"
        ));
    }
    let at = two_ints(it, "SCROLL AT")?;
    no_extra(it)?;
    Ok(Kind::Scroll {
        direction,
        amount,
        at,
    })
}

fn parse_key(it: &mut Peekable<impl Iterator<Item = Tok>>) -> Parsed {
    let chord_s = next_arg(it, "KEY")?;
    Ok(Kind::Key {
        chord: parse_chord(&chord_s)?,
    })
}

/// Resolve a `Ctrl+Shift+S`-style chord to keysyms with the same name rules
/// as `guisesh key-chord` (aliases, XKB names, single characters).
fn parse_chord(chord: &str) -> Result<Vec<u32>, String> {
    if chord.is_empty() {
        return Err("empty chord".into());
    }
    let mut syms = Vec::new();
    for part in chord.split('+') {
        if part.is_empty() {
            return Err(format!(
                "empty key name in chord {chord:?} (check for a stray '+')"
            ));
        }
        match keys::keysym_from_name(part) {
            Some(sym) => syms.push(sym),
            None => {
                return Err(format!(
                    "unknown key name {part:?} in chord {chord:?} \
                     (XKB keysym names, aliases like Ctrl/Enter/Esc, or single characters)"
                ));
            }
        }
    }
    Ok(syms)
}

fn key_down_up(it: &mut Peekable<impl Iterator<Item = Tok>>, down: bool) -> Parsed {
    let name = next_arg(it, if down { "KEYDOWN" } else { "KEYUP" })?;
    let sym = keys::keysym_from_name(&name).ok_or_else(|| {
        format!("unknown key name {name:?} (XKB keysym names, aliases like Ctrl/Enter/Esc, or single characters)")
    })?;
    no_extra(it)?;
    Ok(if down {
        Kind::KeyDown { keysym: sym, name }
    } else {
        Kind::KeyUp { keysym: sym, name }
    })
}

fn parse_target(it: &mut Peekable<impl Iterator<Item = Tok>>) -> Parsed {
    let mut id = None;
    let mut app = None;
    let mut title = None;
    while let Some(tok) = it.next() {
        let (key, value) = match &tok {
            Tok::Bare(b) if b.ends_with('=') => {
                let key = b[..b.len() - 1].to_ascii_lowercase();
                match it.next() {
                    Some(Tok::Quoted(v)) => (key, v),
                    Some(other) => {
                        return Err(format!(
                            "{key}= needs a double-quoted value (got {})",
                            other.describe()
                        ));
                    }
                    None => return Err(format!("{key}= is missing its double-quoted value")),
                }
            }
            other => {
                // `id=7` and friends: point at the missing quotes instead of
                // dumping the whole grammar at the user.
                if let Tok::Bare(b) = other {
                    if let Some((key, val)) = b.split_once('=') {
                        return Err(format!(
                            "{}= needs a double-quoted value (got {val:?} unquoted)",
                            key.to_ascii_lowercase()
                        ));
                    }
                }
                return Err(format!(
                    "expected an attribute like id=\"42\", app=\"org.gnome.Nautilus\" or \
                     title=\"Files\" (got {})",
                    other.describe()
                ));
            }
        };
        if value.is_empty() {
            return Err(format!("{key}= must not be empty"));
        }
        match key.as_str() {
            "id" => {
                if id.is_some() {
                    return Err("duplicate id= attribute in TARGET".into());
                }
                id = Some(value.parse::<u64>().map_err(|_| {
                    format!("window id must be a number (got {value:?}) — ids come from `windows`")
                })?);
            }
            "app" => {
                if app.is_some() {
                    return Err("duplicate app= attribute in TARGET".into());
                }
                app = Some(value);
            }
            "title" => {
                if title.is_some() {
                    return Err("duplicate title= attribute in TARGET".into());
                }
                title = Some(value);
            }
            other => {
                return Err(format!(
                    "unknown TARGET attribute {other:?} (use id, app or title)"
                ));
            }
        }
    }
    let given = id.is_some() as usize + app.is_some() as usize + title.is_some() as usize;
    if given == 0 {
        return Err("TARGET needs exactly one of id=\"N\", app=\"...\" or title=\"...\"".into());
    }
    if given > 1 {
        return Err(
            "TARGET takes exactly one attribute — give only one of id=, app=, title=".into(),
        );
    }
    Ok(Kind::Target { id, app, title })
}

/* ----- argument helpers ----- */

use std::iter::Peekable;

fn next_arg(it: &mut Peekable<impl Iterator<Item = Tok>>, what: &str) -> Result<String, String> {
    match it.next() {
        Some(t) => Ok(t.text().to_string()),
        None => Err(format!("{what} is missing an argument")),
    }
}

/// TYPE and SCREENSHOT values must be quoted strings (§5): quoting keeps
/// spaces meaningful and makes shell-mangled input fail loudly.
fn next_string(it: &mut Peekable<impl Iterator<Item = Tok>>, what: &str) -> Result<String, String> {
    match it.next() {
        Some(Tok::Quoted(s)) if !s.is_empty() => Ok(s),
        Some(Tok::Quoted(_)) => Err(format!("{what} needs a non-empty double-quoted string")),
        Some(Tok::Bare(s)) => Err(format!(
            "{what} needs a double-quoted string (got the bare word {s:?})"
        )),
        None => Err(format!("{what} needs a double-quoted string")),
    }
}

fn two_ints(
    it: &mut Peekable<impl Iterator<Item = Tok>>,
    what: &str,
) -> Result<(i64, i64), String> {
    let x = parse_coord(&next_arg(it, what)?, what)?;
    let y = parse_coord(&next_arg(it, what)?, what)?;
    Ok((x, y))
}

fn parse_coord(s: &str, what: &str) -> Result<i64, String> {
    let n: i64 = s
        .parse()
        .map_err(|_| format!("{what} expects integer coordinates (got {s:?})"))?;
    if n.abs() > COORD_LIMIT {
        return Err(format!(
            "coordinate {n} is out of range (±{COORD_LIMIT} at parse time)"
        ));
    }
    Ok(n)
}

/// `500ms` / `2s`, case-insensitive units, no sign, no fraction.
fn parse_duration(s: &str, what: &str) -> Result<u64, String> {
    let lower = s.to_ascii_lowercase();
    let (digits, factor): (&str, u64) = if let Some(d) = lower.strip_suffix("ms") {
        (d, 1)
    } else if let Some(d) = lower.strip_suffix('s') {
        (d, 1000)
    } else {
        return Err(format!(
            "{what} needs a duration like 500ms or 2s (got {s:?})"
        ));
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "{what} needs a whole number of ms or s (got {s:?})"
        ));
    }
    let n: u64 = digits
        .parse()
        .map_err(|_| format!("{what} duration is too large (got {s:?})"))?;
    n.checked_mul(factor)
        .ok_or_else(|| format!("{what} duration is too large (got {s:?})"))
}

/// `#RRGGBB`, case-insensitive hex.
fn next_color(it: &mut Peekable<impl Iterator<Item = Tok>>) -> Result<[u8; 3], String> {
    let s = next_arg(it, "color")?;
    parse_color(&s)
}

fn parse_color(s: &str) -> Result<[u8; 3], String> {
    let hex = s
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| format!("expected a color like #FF0000 (got {s:?})"))?;
    Ok([
        u8::from_str_radix(&hex[0..2], 16).unwrap(),
        u8::from_str_radix(&hex[2..4], 16).unwrap(),
        u8::from_str_radix(&hex[4..6], 16).unwrap(),
    ])
}

/// SCREENSHOT names live inside the run directory (T03 confinement): a plain
/// filename, no separators, nothing hidden, `.png` extension.
fn check_screenshot_name(name: &str) -> Result<(), String> {
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err(format!(
            "SCREENSHOT {name:?} must be a plain filename inside the run directory — \
             no path separators"
        ));
    }
    if name.starts_with('.') {
        return Err(format!("SCREENSHOT {name:?} must not start with '.'"));
    }
    if !name.to_ascii_lowercase().ends_with(".png") {
        return Err(format!("SCREENSHOT {name:?} must end in .png"));
    }
    Ok(())
}

fn no_extra(it: &mut Peekable<impl Iterator<Item = Tok>>) -> Result<(), String> {
    match it.next() {
        Some(t) => Err(format!("unexpected trailing argument {}", t.describe())),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(src: &str) -> Manuscript {
        validate(src).unwrap_or_else(|ds| panic!("expected valid, got: {ds:#?}\nsource:\n{src}"))
    }

    fn diag_of(src: &str, needle: &str) -> Diag {
        let ds = validate(src).expect_err("expected invalid");
        ds.iter()
            .find(|d| d.message.contains(needle))
            .cloned()
            .unwrap_or_else(|| panic!("no diagnostic containing {needle:?}; got {ds:#?}"))
    }

    fn kinds(src: &str) -> Vec<Kind> {
        ok(src).actions.into_iter().map(|a| a.kind).collect()
    }

    const TARGETED: &str = "TARGET app=\"org.gnome.Nautilus\"\n";

    #[test]
    fn spec_example_validates() {
        // The illustrative manuscript from spec §5, with real coordinates.
        let m = ok(&format!(
            "{TARGETED}FOCUS\nKEY Ctrl+L\nTYPE \"/home/fat64/github\"\nKEY Return\n\
             WAIT 500ms\nSCREENSHOT \"repositories.png\"\nCLICK 240 180\n\
             DOUBLECLICK 380 210\nWAIT 200ms\nASSERT_PIXEL 100 200 #FFFFFF TOLERANCE 5\n\
             SCREENSHOT \"result.png\"\n"
        ));
        assert_eq!(m.actions.len(), 12);
        assert_eq!(m.action_counts()["pointer"], 2);
        assert_eq!(m.action_counts()["keyboard"], 3);
        assert_eq!(m.action_counts()["assertion"], 1);
    }

    #[test]
    fn comments_blanks_and_crlf() {
        let m = ok("# leading comment\r\n\r\n   \r\nTARGET id=\"7\"\r\nFOCUS\r\n");
        assert_eq!(m.actions.len(), 2);
        // A mid-line '#' is data, not a comment: this must NOT parse as a
        // comment-only line, and the color survives tokenization.
        let k = &kinds("TARGET id=\"1\"\nASSERT_PIXEL 3 4 #ff00aa\n")[1];
        assert_eq!(
            *k,
            Kind::AssertPixel {
                x: 3,
                y: 4,
                color: [0xff, 0x00, 0xaa],
                tolerance: None
            }
        );
    }

    #[test]
    fn keywords_are_case_insensitive_values_are_not() {
        let ks = kinds("target app=\"Org.Gnome.Nautilus\"\nfocus\nkey ctrl+shift+s\n");
        assert_eq!(
            ks[0],
            Kind::Target {
                id: None,
                app: Some("Org.Gnome.Nautilus".into()),
                title: None
            }
        );
        assert_eq!(ks[1], Kind::Focus);
        assert!(matches!(ks[2], Kind::Key { ref chord } if chord.len() == 3));
    }

    #[test]
    fn strings_and_escapes() {
        // Source line: TYPE "a\"b\\c\nd"  →  decoded: a"b\c<newline>d
        let ks = kinds(
            r#"TARGET id="1"
TYPE "a\"b\\c\nd""#,
        );
        assert_eq!(
            ks[1],
            Kind::Type {
                text: "a\"b\\c\nd".into()
            }
        );
        // `\\n` is a literal backslash followed by n, not a newline.
        let ks = kinds(
            r#"TARGET id="1"
TYPE "\\n""#,
        );
        assert_eq!(ks[1], Kind::Type { text: "\\n".into() });
        // Unknown escape rejected with a helpful message.
        diag_of("TARGET id=1\nTYPE \"a\\tb\"", "unknown escape");
        // Unterminated string.
        diag_of("TARGET id=1\nTYPE \"abc", "unterminated string");
        // Raw control character inside a string.
        diag_of("TARGET id=1\nTYPE \"a\tb\"", "control character");
        // Bare word where a string is required fails loudly.
        diag_of("TARGET id=1\nTYPE hello", "double-quoted string");
        // Empty string.
        diag_of("TARGET id=1\nTYPE \"\"", "non-empty");
    }

    #[test]
    fn quoted_keyword_rejected() {
        diag_of("\"FOCUS\"", "must not be quoted");
    }

    #[test]
    fn target_attributes() {
        assert_eq!(
            kinds("TARGET id=\"42\"\n")[0],
            Kind::Target {
                id: Some(42),
                app: None,
                title: None
            }
        );
        assert_eq!(
            kinds("TARGET title=\"Files\"\n")[0],
            Kind::Target {
                id: None,
                app: None,
                title: Some("Files".into())
            }
        );
        diag_of("TARGET\n", "exactly one of");
        diag_of("TARGET id=\"1\" app=\"x\"\n", "exactly one attribute");
        diag_of("TARGET id=\"abc\"\n", "must be a number");
        diag_of("TARGET pid=\"1\"\n", "unknown TARGET attribute");
        diag_of("TARGET id=7\n", "double-quoted value");
        diag_of("TARGET app=\"\"\n", "must not be empty");
    }

    #[test]
    fn coordinates_and_durations() {
        let ks = kinds(&format!("{TARGETED}MOVE -3 17\nWAIT 2s\n"));
        assert_eq!(ks[1], Kind::Move { x: -3, y: 17 });
        assert_eq!(ks[2], Kind::Wait { millis: 2000 });
        diag_of(&format!("{TARGETED}MOVE 1 two\n"), "integer coordinates");
        diag_of(
            &format!("{TARGETED}WAIT 500\n"),
            "duration like 500ms or 2s",
        );
        diag_of(
            &format!("{TARGETED}WAIT 500mss\n"),
            "whole number of ms or s",
        );
        diag_of(&format!("{TARGETED}WAIT 99999s\n"), "exceeds the");
        diag_of(
            &format!("{TARGETED}CLICK {} 1\n", COORD_LIMIT + 1),
            "out of range",
        );
        diag_of(&format!("{TARGETED}CLICK 1 1 2\n"), "trailing argument");
    }

    #[test]
    fn chords_validate_key_names() {
        let ks = kinds(&format!(
            "{TARGETED}KEY Ctrl+Shift+S\nKEYDOWN Shift\nKEYUP shift\n"
        ));
        assert!(matches!(&ks[1], Kind::Key { chord } if chord.len() == 3));
        assert!(matches!(&ks[2], Kind::KeyDown { name, .. } if name == "Shift"));
        assert!(matches!(&ks[3], Kind::KeyUp { .. }));
        diag_of(&format!("{TARGETED}KEY Ctrl+Nope\n"), "unknown key name");
        diag_of(&format!("{TARGETED}KEY Ctrl++S\n"), "empty key name");
        diag_of(&format!("{TARGETED}KEY \n"), "missing an argument");
    }

    #[test]
    fn drag_and_scroll_shapes() {
        let ks = kinds(&format!(
            "{TARGETED}DRAG 1 2 to 3 4\nSCROLL Down 3 AT -5 6\n"
        ));
        assert_eq!(
            ks[1],
            Kind::Drag {
                from: (1, 2),
                to: (3, 4)
            }
        );
        assert_eq!(
            ks[2],
            Kind::Scroll {
                direction: ScrollDirection::Down,
                amount: 3,
                at: (-5, 6)
            }
        );
        diag_of(&format!("{TARGETED}DRAG 1 2 3 4\n"), "\"TO\"");
        // SCROLL without AT is refused: it could scroll an unrelated window.
        diag_of(&format!("{TARGETED}SCROLL down 3\n"), "explicit position");
        diag_of(
            &format!("{TARGETED}SCROLL sideways 3 AT 1 2\n"),
            "unknown scroll direction",
        );
        diag_of(&format!("{TARGETED}SCROLL down 0 AT 1 2\n"), "out of range");
        diag_of(
            &format!("{TARGETED}SCROLL down 101 AT 1 2\n"),
            "out of range",
        );
    }

    #[test]
    fn colors_and_tolerance() {
        let ks = kinds(&format!(
            "{TARGETED}ASSERT_PIXEL 1 2 #AaBbCc TOLERANCE 255\n"
        ));
        assert_eq!(
            ks[1],
            Kind::AssertPixel {
                x: 1,
                y: 2,
                color: [0xaa, 0xbb, 0xcc],
                tolerance: Some(255)
            }
        );
        diag_of(&format!("{TARGETED}ASSERT_PIXEL 1 2 FFFFFF\n"), "#FF0000");
        diag_of(&format!("{TARGETED}ASSERT_PIXEL 1 2 #FFF\n"), "#FF0000");
        diag_of(
            &format!("{TARGETED}ASSERT_PIXEL 1 2 #FFFFFF TOLERANCE 256\n"),
            "out of range",
        );
        diag_of(
            &format!("{TARGETED}ASSERT_PIXEL 1 2 #FFFFFF TOL 3\n"),
            "trailing argument",
        );
    }

    #[test]
    fn wait_pixel_needs_timeout() {
        let ks = kinds(&format!("{TARGETED}WAIT_PIXEL 9 8 #010203 TIMEOUT 5s\n"));
        assert_eq!(
            ks[1],
            Kind::WaitPixel {
                x: 9,
                y: 8,
                color: [1, 2, 3],
                timeout_millis: 5000
            }
        );
        diag_of(&format!("{TARGETED}WAIT_PIXEL 9 8 #010203 5s\n"), "TIMEOUT");
        diag_of(
            &format!("{TARGETED}WAIT_PIXEL 9 8 #010203 TIMEOUT 99s\n"),
            "exceeds the",
        );
    }

    #[test]
    fn screenshot_names_confined() {
        ok(&format!("{TARGETED}SCREENSHOT \"shot-1.png\"\n"));
        diag_of(
            "TARGET id=1\nSCREENSHOT \"/etc/passwd.png\"\n",
            "path separators",
        );
        diag_of(
            "TARGET id=1\nSCREENSHOT \"../evil.png\"\n",
            "path separators",
        );
        diag_of(
            "TARGET id=1\nSCREENSHOT \".hidden.png\"\n",
            "must not start with '.'",
        );
        diag_of("TARGET id=1\nSCREENSHOT \"shot.jpg\"\n", "must end in .png");
        diag_of(
            "TARGET id=1\nSCREENSHOT \"a.png\"\nSCREENSHOT \"a.png\"\n",
            "duplicates an earlier one",
        );
    }

    #[test]
    fn target_required_before_input() {
        // WAIT and SCREENSHOT need no window; everything positional does.
        ok("WAIT 10ms\nSCREENSHOT \"s.png\"\n");
        for src in [
            "FOCUS\n",
            "CLICK 1 2\n",
            "TYPE \"x\"\n",
            "KEY Return\n",
            "ASSERT_PIXEL 1 2 #FFFFFF\n",
            "MOVE 1 2\n",
        ] {
            let d = diag_of(src, "needs a TARGET first");
            assert_eq!(d.line, 1);
        }
        // Re-targeting mid-manuscript is explicit and allowed.
        ok("TARGET id=\"1\"\nFOCUS\nTARGET app=\"x\"\nFOCUS\n");
    }

    #[test]
    fn held_keys_must_balance() {
        ok(&format!(
            "{TARGETED}KEYDOWN Shift\nKEY ctrl+shift+s\nKEYUP Shift\n"
        ));
        diag_of(&format!("{TARGETED}KEYUP Shift\n"), "no matching KEYDOWN");
        diag_of(
            &format!("{TARGETED}KEYDOWN Shift\nKEYDOWN shift\n"),
            "already held",
        );
        let d = diag_of(&format!("{TARGETED}KEYDOWN Shift\nFOCUS\n"), "still held");
        assert_eq!(
            d.line, 2,
            "the still-held diagnostic points at the KEYDOWN line"
        );
        // Chords press and release atomically; they never affect the held set.
        ok(&format!("{TARGETED}KEY ctrl+alt+f1\n"));
    }

    #[test]
    fn limits_enforced() {
        let mut src = String::from(TARGETED);
        for _ in 0..=MAX_ACTIONS {
            src.push_str("WAIT 1ms\n");
        }
        diag_of(&src, "the limit is");
        let long = "x".repeat(MAX_TYPE_BYTES + 1);
        diag_of(&format!("{TARGETED}TYPE \"{long}\"\n"), "bytes; the limit");
    }

    #[test]
    fn unknown_instruction_and_empty_file() {
        diag_of("TELEPORT 1 2\n", "unknown instruction");
        assert!(ok("").actions.is_empty());
        assert!(ok("# only a comment\n\n").actions.is_empty());
    }

    #[test]
    fn diagnostics_carry_line_numbers() {
        let ds = validate("TARGET id=\"1\"\nWAIT 5ms\nCLICK 1 2\nBOGUS\n").unwrap_err();
        assert_eq!(ds.len(), 1);
        assert_eq!(ds[0].line, 4);
        assert!(ds[0].message.contains("BOGUS"));
    }

    #[test]
    fn raw_text_is_preserved_for_the_journal() {
        let m = ok("target   id=\"7\"   \n");
        assert_eq!(m.actions[0].raw, "target   id=\"7\"");
        assert_eq!(m.actions[0].line, 1);
    }

    #[test]
    fn golden_corpus() {
        // tests/data/manuscripts/valid/*.gui must all pass; invalid/*.gui must
        // all fail, and an optional <stem>.err sidecar names a substring that
        // one diagnostic must contain.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/manuscripts");
        let mut checked = 0;
        for kind in ["valid", "invalid"] {
            let d = dir.join(kind);
            let mut entries: Vec<_> = std::fs::read_dir(&d)
                .unwrap_or_else(|e| panic!("read {}: {e}", d.display()))
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|x| x == "gui"))
                .collect();
            entries.sort();
            assert!(!entries.is_empty(), "no golden files in {}", d.display());
            for path in entries {
                let src = std::fs::read_to_string(&path).unwrap();
                let stem = path.file_stem().unwrap().to_str().unwrap();
                let result = validate(&src);
                match kind {
                    "valid" => {
                        result.unwrap_or_else(|ds| {
                            panic!("{} should be valid, got {ds:#?}", path.display())
                        });
                    }
                    _ => {
                        let ds = result.expect_err(&format!("{stem}.gui should be invalid"));
                        if let Ok(expected) = std::fs::read_to_string(path.with_extension("err")) {
                            let needle = expected.trim();
                            assert!(
                                ds.iter().any(|d| d.message.contains(needle)),
                                "{}: no diagnostic containing {needle:?}; got {ds:#?}",
                                path.display()
                            );
                        }
                    }
                }
                checked += 1;
            }
        }
        assert!(checked >= 10, "only {checked} golden files checked");
    }
}
