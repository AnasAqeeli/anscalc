use super::{registry::*, *};
use crate::Item;
use Command::*;
use session::{Storage, linear};
mod jobs;
#[test]
fn bindings() {
    let mut d = Desktop::new(true);
    let mut keys = std::collections::HashSet::new();
    for entry in &d.entries {
        assert!(
            entry.chord.is_empty() || keys.insert(&entry.chord),
            "{}",
            entry.name
        )
    }
    let i = d.entries.iter().position(|e| e.id == "sqrt").unwrap();
    d.bind(i, "Ctrl+P");
    assert!(d.notice.contains("Conflict"));
    assert_eq!(d.entries[i].key(&d.s), "Ctrl+R");
    d.bind(i, "Ctrl+J");
    assert_eq!(d.entries[i].key(&d.s), "Ctrl+J");
    d.bind(i, "");
    assert_eq!(d.entries[i].key(&d.s), "");
    d.bind(i, "Ctrl+R");
    assert!(d.s.prefs.bindings.is_empty())
}
#[derive(Default)]
pub struct Desktop {
    pending_stat: u8,
    jobs: jobs::Worker,
    prompt: Option<jobs::Prompt>,
    pub s: Session,
    entries: Vec<Entry>,
    pub page: &'static str,
    query: String,
    notice: String,
    choice: usize,
    capture: Option<usize>,
    alpha: bool,
    clipboard: Option<arboard::Clipboard>,
    storage: Option<Storage>,
    timer: Timer,
}
type Row = (String, String, usize);
const SETTINGS: [&str; 11] = [
    "shortcuts",
    "angle",
    "precision",
    "fractionStyle",
    "style",
    "separator",
    "contrast",
    "suggestions",
    "persistence",
    "polarDefault",
    "freq",
];
fn format_name(p: u8) -> String {
    match p {
        0 | 1 => format!("Norm {}", p + 1),
        2..12 => format!("Fix {}", p - 2),
        _ => format!("Sci {}", p - 12),
    }
}
impl Desktop {
    pub fn new(smoke: bool) -> Self {
        let storage = if smoke {
            std::env::var_os("ANSCALC_SMOKE_DIR").map(|dir| {
                let root = std::path::PathBuf::from(dir);
                Storage {
                    config: root.join("test-config.json"),
                    state: root.join("test-state.json"),
                }
            })
        } else {
            Storage::local()
        };
        let s = storage.as_ref().map(Storage::load).unwrap_or_default();
        Self {
            s,
            storage,
            entries: registry(),
            ..Self::default()
        }
    }
    fn open(&mut self, page: &'static str) {
        self.page = page;
        self.query.clear();
        self.notice.clear();
        self.choice = 0;
        self.capture = None;
        self.alpha = false;
        self.s.shifted = false
    }
    fn search(&self) -> bool {
        matches!(
            self.page,
            "History" | "Commands" | "Shortcuts" | "Settings" | "Key guide" | "CONST" | "CONV"
        )
    }
    fn rows(&self) -> Vec<Row> {
        let p = &self.s.prefs;
        let single = self.s.sheet.model == 1;
        let ids: &[&str] = match self.page {
            "Statistics" => &[
                "stType",
                "stData",
                "stEdit",
                "stSum",
                "stVar",
                if single { "stDist" } else { "stReg" },
                "stMin",
                "freq",
                "formula",
            ],
            "Type" => &[
                "fit0", "fit1", "fit2", "fit3", "fit4", "fit5", "fit6", "fit7",
            ],
            "Edit" => &["stIns", "stClear", "stDel"],
            "Sum" if single => &["stat:sumx2", "stat:sumx"],
            "Sum" => &[
                "stat:sumx2",
                "stat:sumx",
                "stat:sumy2",
                "stat:sumy",
                "stat:sumxy",
                "stat:sumx3",
                "stat:sumx2y",
                "stat:sumx4",
            ],
            "Var" if single => &["stat:n", "stat:mean", "stat:sigmax", "stat:sx"],
            "Var" => &[
                "stat:n",
                "stat:mean",
                "stat:sigmax",
                "stat:sx",
                "stat:meany",
                "stat:sigmay",
                "stat:sy",
            ],
            "MinMax" if single => &["stat:minx", "stat:maxx"],
            "MinMax" => &["stat:minx", "stat:maxx", "stat:miny", "stat:maxy"],
            "Regression" if self.s.sheet.model == 3 => &[
                "stat:a",
                "stat:b",
                "stat:c",
                "stat:xhat1(",
                "stat:xhat2(",
                "stat:yhat(",
            ],
            "Regression" => &["stat:a", "stat:b", "stat:r", "stat:xhat(", "stat:yhat("],
            "Distribution" => &["stat:p(", "stat:q(", "stat:r(", "stat:t("],
            "Table" => &["range", "returnFn", "history", "settings"],
            "Menu" => &[
                "history",
                "settings",
                "palette",
                "guide",
                "shortcuts",
                "sto",
                "rcl",
                "clearMenu",
            ],
            "Settings" => &SETTINGS,
            "Setup" => &SETTINGS[1..],
            "Equations" => &[
                "sys2", "sys3", "quad", "cubic", "coeff", "formula", "newLine",
            ],
            "Matrix" => &[
                "dim",
                "data",
                "MatA",
                "MatB",
                "MatC",
                "MatAns",
                "det",
                "trn",
                "formula",
                "arrayCopy",
            ],
            "Vector" => &[
                "dim",
                "data",
                "VctA",
                "VctB",
                "VctC",
                "VctAns",
                "dot",
                "formula",
                "arrayCopy",
            ],
            "Data" | "Dimensions" => &["dataA", "dataB", "dataC"],
            "Matrix size" => &[
                "size8", "size7", "size6", "size5", "size4", "size3", "size2", "size1", "size0",
            ],
            "Vector size" => &["v3", "v2"],
            "Copy array" => &["copyA", "copyB", "copyC"],
            "CMPLX" => &["arg", "conjg", "toPolar", "toRect"],
            "BASE" => &[
                "and", "or", "xor", "xnor", "not", "neg", "prefixD", "prefixH", "prefixB",
                "prefixO",
            ],
            "Hyperbolic" => &["sinh", "cosh", "tanh", "asinh", "acosh", "atanh"],
            "Angle suffix" => &["deg", "rad", "gra"],
            _ => &[],
        };
        let mut rows = Vec::new();
        if !ids.is_empty() {
            for id in ids {
                let i = self.entries.iter().position(|e| e.id == *id).unwrap();
                let e = &self.entries[i];
                let hint = match *id {
                    "freq" => format!("Calculation   ·   {}", if p.freq { "On" } else { "Off" }),
                    "polarDefault" => {
                        format!("Calculation   ·   {}", if p.polar { "r∠θ" } else { "a+bi" })
                    }
                    "angle" => format!(
                        "Calculation   ·   {}",
                        ["Degrees", "Radians", "Gradians"][p.angle as usize]
                    ),
                    "precision" => format!("Calculation   ·   {}", format_name(p.precision)),
                    "fractionStyle" => format!(
                        "Calculation   ·   {}",
                        if p.mixed { "Mixed" } else { "Improper" }
                    ),
                    "style" => format!(
                        "Input & display   ·   {}",
                        ["MathIO · MathO", "MathIO · LineO", "LineIO"][p.style as usize]
                    ),
                    "separator" => format!(
                        "Input & display   ·   {}",
                        if p.comma { "Comma" } else { "Dot" }
                    ),
                    "contrast" => format!("Input & display   ·   {}", p.contrast + 1),
                    "suggestions" => format!(
                        "Input & display   ·   {}",
                        if p.no_suggestions { "Off" } else { "On" }
                    ),
                    "persistence" => format!(
                        "History   ·   {}",
                        if p.save_history {
                            "On"
                        } else {
                            "Off · session only"
                        }
                    ),
                    "shortcuts" => "Search, record or restore bindings".into(),
                    _ => e.hint(&self.s),
                };
                rows.push((e.name.clone(), hint, i))
            }
        } else {
            match self.page {
                "Commands" | "Shortcuts" | "Key guide" | "CONST" | "CONV" => {
                    for (i, e) in self.entries.iter().enumerate() {
                        if matches!(self.page, "CONST" | "CONV") && !e.id.starts_with(self.page) {
                            continue;
                        }
                        if self.page != "Shortcuts" && e.id.starts_with("alt:") {
                            continue;
                        }
                        let mut hint = e.hint(&self.s);
                        if hint.is_empty() {
                            hint = "Unassigned".into()
                        }
                        rows.push((e.name.clone(), hint, i))
                    }
                }
                "History" => {
                    for (i, r) in self.s.history.iter().enumerate() {
                        let title =
                            format!("{}{}", if r.pinned { "★  " } else { "" }, linear(&r.tokens));
                        rows.push((
                            title,
                            if r.mode == 4 {
                                format!(
                                    "BASE {} · {}",
                                    r.radix,
                                    session::base_text(&r.value, r.radix).unwrap_or_default()
                                )
                            } else {
                                format!("= {}", r.value.formatted(p.precision, p.mixed).0)
                            },
                            i,
                        ))
                    }
                    rows.sort_by_key(|r| !self.s.history[r.2].pinned)
                }
                "Store" | "Recall" => {
                    for (i, c) in session::REGISTERS.chars().enumerate() {
                        rows.push((
                            c.to_string(),
                            self.s.registers.0[i].formatted(0, false).0,
                            i,
                        ))
                    }
                }
                "Number format" => {
                    for i in 0..22 {
                        rows.push((
                            format_name(i),
                            if p.precision == i { "Current" } else { "" }.into(),
                            i as usize,
                        ))
                    }
                }
                _ => {
                    let labels: &[&str] = match self.page {
                        "Mode" => &[
                            "COMP", "CMPLX", "STAT", "BASE-N", "EQN", "MATRIX", "TABLE", "VECTOR",
                        ],
                        "Reset" => &["Setup", "Memory", "All"],
                        "Angle unit" => &["Deg · Degrees", "Rad · Radians", "Gra · Gradians"],
                        "Input & output" => &["MathIO – MathO", "MathIO – LineO", "LineIO"],
                        "Reset setup?" | "Reset memory?" | "Reset all?" | "Clear history?"
                        | "Restore shortcuts?" | "Clear STAT data?" => &["Cancel", "Confirm"],
                        _ => &[],
                    };
                    for (i, label) in labels.iter().enumerate() {
                        rows.push((
                            label.to_string(),
                            if self.page == "Mode" {
                                self.entries
                                    .iter()
                                    .find(|e| e.cmd == Edit(Mode(i as u8 + 1)))
                                    .map_or(String::new(), |e| e.key(&self.s).to_string())
                            } else {
                                String::new()
                            },
                            i,
                        ))
                    }
                }
            }
        }
        if !self.search() {
            for (i, r) in rows.iter_mut().enumerate() {
                r.0 = format!("{}   {}", i + 1, r.0)
            }
        }
        if !self.query.is_empty() {
            let q = self.query.to_lowercase();
            rows.retain(|(a, b, i)| {
                if matches!(self.page, "CONST" | "CONV") && q.chars().all(|c| c.is_ascii_digit()) {
                    return self.entries[*i].id[5.min(self.page.len())..].starts_with(&q);
                }
                format!("{a} {b}").to_lowercase().contains(&q)
                    || self.page != "History" && self.entries[*i].id.to_lowercase().contains(&q)
            });
            if self.page != "History" {
                rows.sort_by_key(|r| self.entries[r.2].id.to_lowercase() != q)
            }
        }
        rows
    }
    fn tools(&self) -> &'static [&'static str] {
        if self.capture.is_some() {
            return &["Cancel"];
        }
        match self.page {
            "Shortcuts" => &["Record", "Clear", "Default", "Reset all"],
            "History" => &["Insert", "Pin ±", "Copy", "Delete", "Clear"],
            _ => &["↑", "↓", "Select", "Close"],
        }
    }
    pub fn render(&mut self, app: &Calculator) {
        if self.s.dirty {
            if let Some(store) = &self.storage
                && store.save(&self.s).is_err()
            {
                self.notice = "Could not save local state".into()
            } else {
                self.s.dirty = false
            }
        }
        let mode = match self.s.mode() {
            3 => "STAT",
            7 => "TABLE",
            2 => "CMPLX",
            4 => "BASE-N",
            5 => "EQN",
            6 => "MATRIX",
            8 => "VECTOR",
            _ => "COMP",
        };
        if !app.get_status().starts_with(mode) {
            app.set_caps(caps(self.s.mode()).as_slice().into())
        }
        let s = self.prompt.as_ref().map_or(&self.s, |p| &p.input);
        update(app, s);
        app.set_panel(self.page.into());
        let p = &s.prefs;
        let status = if s.mode() == 4 {
            format!(
                "BASE-N   {}   Line",
                match s.radix() {
                    16 => "HEX",
                    2 => "BIN",
                    8 => "OCT",
                    _ => "DEC",
                }
            )
        } else {
            format!(
                "{mode}   {}   {}{}{}{}{}{}",
                if p.style == 2 || s.raw_mode() {
                    "Line"
                } else {
                    "Math"
                },
                ["D", "R", "G"][p.angle as usize],
                if s.mode() == 2 {
                    if s.once.unwrap_or(p.polar) {
                        "  r∠θ"
                    } else {
                        "  a+bi"
                    }
                } else {
                    ""
                },
                if s.registers.0[8].number() != 0. {
                    "  M"
                } else {
                    ""
                },
                if s.disp { "  Disp" } else { "" },
                if s.overwrite { "  INS" } else { "" },
                if p.precision > 1 {
                    format!("  {}", format_name(p.precision))
                } else {
                    String::new()
                }
            )
        };
        app.set_status(status.into());
        app.set_layer(
            if self.alpha {
                "ALPHA"
            } else if s.shifted {
                "SHIFT"
            } else {
                ""
            }
            .into(),
        );
        app.set_contrast(p.contrast.into());
        let suggestions = s.suggestions();
        app.set_suggestion(
            if !self.notice.is_empty() && self.page.is_empty() {
                self.notice.clone()
            } else if let Some(n) = suggestions.get(s.choice) {
                format!(
                    "{n}   ·   Tab to insert    ↑ ↓   {}/{}",
                    s.choice + 1,
                    suggestions.len()
                )
            } else {
                String::new()
            }
            .into(),
        );
        self.job_display(app);
        if self.page.is_empty() {
            return;
        }
        let rows = self.rows();
        self.choice = self.choice.min(rows.len().saturating_sub(1));
        let start = self.choice.saturating_sub(7);
        app.set_rows(
            rows.iter()
                .skip(start)
                .take(8)
                .map(|(a, b, _)| Item {
                    title: a.as_str().into(),
                    sub: b.as_str().into(),
                })
                .collect::<Vec<_>>()
                .as_slice()
                .into(),
        );
        app.set_selected((self.choice - start) as i32);
        let tools = self
            .tools()
            .iter()
            .map(|t| slint::SharedString::from(*t))
            .collect::<Vec<_>>();
        app.set_tools(tools.as_slice().into());
        app.set_prompt(
            if let Some(i) = self.capture {
                format!("Press shortcut for {}", self.entries[i].name)
            } else if matches!(self.page, "CONST" | "CONV") {
                format!("Code 01–40 or search   {}│", self.query)
            } else if self.search() {
                if self.query.is_empty() {
                    "Type to search…".into()
                } else {
                    format!("{}│", self.query)
                }
            } else {
                "Choose a number or use ↑ ↓ and Enter".into()
            }
            .into(),
        );
        let help = if !self.notice.is_empty() {
            &self.notice
        } else if self.capture.is_some() {
            "Esc cancels. Use Ctrl, Alt or a function key."
        } else {
            match self.page {
                "History" => {
                    "Enter restores · → inserts · Ctrl+P pins · Ctrl+C copies · Delete removes · Esc closes"
                }
                "Shortcuts" => {
                    "Enter records · Delete clears · Ctrl+R restores one · Ctrl+Shift+R restores all"
                }
                _ => "↑ ↓ select   ·   Enter opens   ·   Esc closes",
            }
        };
        app.set_footer(
            format!(
                "{} / {}     {}",
                if rows.is_empty() { 0 } else { self.choice + 1 },
                rows.len(),
                help
            )
            .into(),
        );
    }
    fn setting(&mut self, id: &str) {
        let p = &mut self.s.prefs;
        match id {
            "angle" => {
                self.open("Angle unit");
                return;
            }
            "precision" => {
                self.open("Number format");
                return;
            }
            "style" => {
                self.open("Input & output");
                return;
            }
            "fractionStyle" => p.mixed = !p.mixed,
            "polarDefault" => p.polar = !p.polar,
            "separator" => p.comma = !p.comma,
            "contrast" => p.contrast = (p.contrast + 1) % 4,
            "suggestions" => p.no_suggestions = !p.no_suggestions,
            "persistence" => p.save_history = !p.save_history,
            _ => return,
        }
        self.s.dirty = true;
        if self.page == "Commands" {
            self.open("Settings")
        }
    }
    fn copy(&mut self, text: String) {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok()
        }
        self.notice = if self
            .clipboard
            .as_mut()
            .is_some_and(|c| c.set_text(text).is_ok())
        {
            "Copied"
        } else {
            "Clipboard unavailable"
        }
        .into()
    }
    fn perform(&mut self, app: &Calculator, cmd: Command) {
        self.notice.clear();
        if self.prompt.is_some() {
            self.prompt_command(cmd);
            return;
        }
        if self.s.resume.is_some() {
            if cmd == Edit(Execute) {
                self.continue_solver();
                return;
            }
            self.s.resume = None;
            if cmd == Edit(Clear) {
                return;
            }
        }
        if cmd == Edit(Execute)
            && self.s.committed
            && !self.s.disp
            && let Some(solve) = self.s.repeat
        {
            self.start_prompt(solve);
            return;
        }
        let shifted = self.s.shifted;
        if cmd != Edit(Shift) {
            self.s.shifted = false
        }
        if cmd != Alpha {
            self.alpha = false
        }
        match cmd {
            Page("Menu") if self.s.mode() == 3 => self.open("Statistics"),
            Page("Menu") if self.s.mode() == 7 => self.open("Table"),
            Setting("freq") => {
                self.open("");
                if self.s.has_stat_data() {
                    self.pending_stat = 59;
                    self.open("Clear STAT data?")
                } else {
                    self.s.toggle_frequency()
                }
            }
            Edit(Grid(51..=63))
            | Page(
                "Statistics" | "Type" | "Edit" | "Var" | "Sum" | "Regression" | "Distribution"
                | "MinMax",
            ) if self.s.mode() != 3 => self.notice = "Requires STAT · Alt+3".into(),
            Edit(Word(w))
                if self.s.mode() != 3
                    && self
                        .entries
                        .iter()
                        .any(|e| e.id.starts_with("stat:") && e.cmd == Edit(Word(w))) =>
            {
                self.notice = "Requires STAT · Alt+3".into()
            }
            Edit(Grid(k @ 51..=58 | k @ 63))
                if self.s.has_stat_data()
                    && (k == 63 || (k == 51) != (self.s.sheet.model == 1)) =>
            {
                self.pending_stat = k;
                self.open("Clear STAT data?")
            }
            Edit(Grid(k @ 61..=63)) => {
                self.edit(Grid(60));
                self.edit(Grid(k))
            }
            Edit(Grid(70 | 71)) if self.s.mode() != 7 => {
                self.notice = "Requires TABLE · Alt+7".into()
            }
            Edit(Grid(70)) if self.s.sheet.open => {
                if self.s.sheet.slot == 3 {
                    self.edit(Grid(71));
                    self.edit(Grid(70))
                }
            }
            Page("CONV") | Edit(Catalog(true, _) | Function("pol" | "rec"))
                if self.s.mode() == 7 =>
            {
                self.notice = "Unavailable in TABLE".into()
            }
            Page("Menu") if self.s.mode() >= 5 => self.open(match self.s.mode() {
                5 => "Equations",
                6 => "Matrix",
                _ => "Vector",
            }),
            Page("Store") if matches!(self.s.mode(), 6 | 8) && self.s.sheet.open => {
                self.open("Copy array")
            }
            Page("Equations") | Edit(Grid(1..=5) | Word(";")) if self.s.mode() != 5 => {
                self.notice = "Requires EQN · Alt+5".into()
            }
            Page("Matrix")
            | Edit(Grid(31..=39) | Word("MatA" | "MatB" | "MatC" | "MatAns" | "det(" | "Trn("))
                if self.s.mode() != 6 =>
            {
                self.notice = "Requires MATRIX · Alt+6".into()
            }
            Page("Vector")
            | Edit(Grid(42 | 43) | Word("VctA" | "VctB" | "VctC" | "VctAns" | "·"))
                if self.s.mode() != 8 =>
            {
                self.notice = "Requires VECTOR · Alt+8".into()
            }
            Page("Data" | "Dimensions" | "Copy array") | Edit(Grid(10..=22))
                if !matches!(self.s.mode(), 6 | 8) =>
            {
                self.notice = "Requires MATRIX or VECTOR".into()
            }
            Edit(Word(w)) if self.s.sheet.open && self.s.sheet.slot != 3 => {
                self.edit(Grid(0));
                if !self.s.sheet.open {
                    self.edit(Word(w))
                }
            }
            Edit(Mode(5)) if self.s.mode() == 5 => self.open("Equations"),
            Edit(Radix(_) | BaseWord(_)) | Page("BASE") if self.s.mode() != 4 => {
                self.notice = "Requires BASE-N · Alt+4".into()
            }
            Edit(Format(_) | Type('∠') | Function("arg" | "conjg")) | Page("CMPLX")
                if self.s.mode() != 2 =>
            {
                self.notice = "Requires CMPLX · Alt+2".into()
            }
            Workflow(true) | Edit(Function("diff" | "sum" | "int")) if self.s.mode() != 1 => {
                self.notice = "Requires COMP · Alt+1".into()
            }
            Workflow(false) | Page("CONST" | "CONV") if self.s.mode() == 4 => {
                self.notice = "Unavailable in BASE-N".into()
            }
            Workflow(solve) => self.start_prompt(solve),
            Edit(a) => {
                if shifted && matches!(a, Execute | Swap) {
                    self.s.shifted = true
                }
                self.edit(a)
            }
            Alpha => self.alpha = !self.alpha,
            Page(page) => self.open(page),
            Setting(id) => self.setting(id),
            Decimal | Mix => {
                self.s.shifted = true;
                self.edit(if cmd == Mix { Swap } else { Execute })
            }
            Off => manage(app, 2),
            Copy if self.s.sheet.open => self.copy(self.s.sheet.tsv()),
            Copy => {
                let range = self.s.selection();
                if !range.is_empty() {
                    self.copy(linear(&self.s.tokens[range]))
                } else if let Some(v) = self
                    .s
                    .displayed()
                    .filter(|_| self.s.committed)
                    .or(self.s.ans.as_ref())
                {
                    self.copy(if self.s.mode() == 4 {
                        session::base_text(v, self.s.radix()).unwrap_or_default()
                    } else {
                        v.reusable()
                    })
                }
            }
            Paste => {
                if self.clipboard.is_none() {
                    self.clipboard = arboard::Clipboard::new().ok()
                }
                if !self
                    .clipboard
                    .as_mut()
                    .and_then(|c| c.get_text().ok())
                    .is_some_and(|text| self.s.paste(&text))
                {
                    self.notice = "Paste rejected · check expression".into()
                }
            }
        }
    }
    fn activate(&mut self, app: &Calculator, kind: i32) {
        let Some((_, _, i)) = self.rows().get(self.choice).cloned() else {
            return;
        };
        match self.page {
            "History" => {
                if kind == 2 {
                    self.notice = "Choose Insert, Pin, Copy or Delete below".into();
                    return;
                }
                self.s.restore(i, kind == 1);
                self.open("")
            }
            "Shortcuts" => self.capture = Some(i),
            "Mode" => {
                let choose_type = i == 2 && !self.s.has_stat_data() && self.s.mode() != 3;
                self.open("");
                self.perform(app, Edit(Mode(i as u8 + 1)));
                if choose_type && self.s.tokens.is_empty() {
                    self.open("Type")
                }
            }
            "Clear STAT data?" => {
                if i == 1 {
                    if self.pending_stat == 59 {
                        self.s.toggle_frequency()
                    } else {
                        if self.pending_stat == 63 {
                            self.edit(Grid(60))
                        }
                        self.edit(Grid(self.pending_stat))
                    }
                }
                self.open("")
            }
            "Dimensions" => {
                self.perform(app, self.entries[i].cmd);
                if self.s.fault.is_none() {
                    self.open(if self.s.mode() == 6 {
                        "Matrix size"
                    } else {
                        "Vector size"
                    })
                } else {
                    self.open("")
                }
            }
            "Store" | "Recall" => {
                self.edit(if self.page == "Store" {
                    Store(i)
                } else {
                    Recall(i)
                });
                self.open("")
            }
            "Reset" => self.open(["Reset setup?", "Reset memory?", "Reset all?"][i]),
            "Reset setup?" | "Reset memory?" | "Reset all?" | "Clear history?"
            | "Restore shortcuts?" => {
                if i == 1 {
                    match self.page {
                        "Clear history?" => self.s.history.clear(),
                        "Restore shortcuts?" => self.s.prefs.bindings.clear(),
                        _ => self.s.apply(Reset(match self.page {
                            "Reset setup?" => 1,
                            "Reset memory?" => 2,
                            _ => 3,
                        })),
                    }
                    self.s.dirty = true
                }
                self.open("")
            }
            "Angle unit" | "Number format" | "Input & output" => {
                match self.page {
                    "Angle unit" => self.s.prefs.angle = i as u8,
                    "Number format" => self.s.prefs.precision = i as u8,
                    _ => {
                        self.s.prefs.style = i as u8;
                        self.s.clear_replay()
                    }
                }
                self.s.dirty = true;
                self.open("")
            }
            _ => {
                let cmd = self.entries[i].cmd;
                if !matches!(cmd, Setting(_)) {
                    self.open("")
                }
                self.perform(app, cmd)
            }
        }
    }
    fn bind(&mut self, i: usize, key: &str) {
        if !key.is_empty()
            && let Some(e) = self
                .entries
                .iter()
                .find(|e| e.id != self.entries[i].id && e.key(&self.s) == key)
        {
            self.notice = format!("Conflict: {key} is assigned to {}", e.name);
            return;
        }
        let e = &self.entries[i];
        if key == e.chord {
            self.s.prefs.bindings.remove(&e.id);
        } else {
            self.s.prefs.bindings.insert(e.id.clone(), key.into());
        }
        self.s.dirty = true;
        self.capture = None;
        self.notice = "Shortcut saved".into();
    }
    fn tool(&mut self, app: &Calculator, i: usize) {
        let Some(&name) = self.tools().get(i) else {
            return;
        };
        let row = self.rows().get(self.choice).map(|r| r.2);
        self.notice.clear();
        match name {
            "Cancel" => self.capture = None,
            "Clear" if self.page == "History" => self.open("Clear history?"),
            "Reset all" => self.open("Restore shortcuts?"),
            "↑" => self.move_by(-1),
            "↓" => self.move_by(1),
            "Close" => self.open(""),
            "Select" | "Record" => self.activate(app, 0),
            "Insert" => self.activate(app, 1),
            _ => {
                if let Some(j) = row {
                    match name {
                        "Pin ±" => {
                            self.s.history[j].pinned = !self.s.history[j].pinned;
                            self.s.dirty = true;
                            self.choice = self.rows().iter().position(|r| r.2 == j).unwrap_or(0)
                        }
                        "Copy" => self.copy(self.s.history[j].value.reusable()),
                        "Delete" => {
                            self.s.history.remove(j);
                            self.s.dirty = true
                        }
                        "Clear" => self.bind(j, ""),
                        "Default" => self.bind(j, &self.entries[j].chord.clone()),
                        _ => (),
                    }
                }
            }
        }
    }
    fn move_by(&mut self, dir: i32) {
        self.choice = self
            .choice
            .saturating_add_signed(dir as isize)
            .min(self.rows().len().saturating_sub(1))
    }
    pub fn select(&mut self, app: &Calculator, i: i32, kind: i32) {
        match i {
            -2 => self.open(""),
            -3 => self.tool(app, kind as usize),
            _ if self.capture.is_some() => (),
            -1 => self.move_by(kind),
            _ => {
                self.choice = self.choice.saturating_sub(7) + i as usize;
                self.activate(app, kind)
            }
        }
    }
    fn panel_key(&mut self, app: &Calculator, c: char, key: &str) {
        if key.is_empty() {
            return;
        }
        self.notice.clear();
        if let Some(i) = self.capture {
            if key == "Esc" {
                self.capture = None
            } else if matches!(key, "Tab" | "Shift+Tab" | "Space" | "Alt+F4")
                || key.len() == 1 && c.is_alphabetic()
            {
                self.notice = "Reserved for editing · add Ctrl or Alt".into()
            } else {
                self.bind(i, key)
            }
            return;
        }
        match key {
            "Esc" => self.open(""),
            "Enter" => self.activate(app, 0),
            "Up" | "Shift+Tab" => self.move_by(-1),
            "Down" | "Tab" => self.move_by(1),
            "Home" => self.choice = 0,
            "End" => self.choice = self.rows().len().saturating_sub(1),
            "Backspace" => {
                self.query.pop();
                self.choice = 0
            }
            "Ctrl+Delete" if self.page == "History" => self.open("Clear history?"),
            "Right" | "Ctrl+P" | "Ctrl+C" | "Delete" if self.page == "History" => self.tool(
                app,
                match key {
                    "Right" => 0,
                    "Ctrl+P" => 1,
                    "Ctrl+C" => 2,
                    _ => 3,
                },
            ),
            "Delete" | "Ctrl+R" | "Ctrl+Shift+R" if self.page == "Shortcuts" => self.tool(
                app,
                match key {
                    "Delete" => 1,
                    "Ctrl+R" => 2,
                    _ => 3,
                },
            ),
            _ if self.search()
                && !c.is_control()
                && !key.contains("Ctrl+")
                && !key.contains("Alt+")
                && self.query.len() < 80
                && c < '\u{e000}' =>
            {
                self.query.push(c);
                self.choice = 0;
                if matches!(self.page, "CONST" | "CONV")
                    && self.query.len() == 2
                    && self.query.chars().all(|c| c.is_ascii_digit())
                {
                    if self.rows().is_empty() {
                        self.notice = "Use a code from 01 to 40".into();
                        self.query.clear()
                    } else {
                        self.activate(app, 0)
                    }
                }
            }
            _ if matches!(self.page, "Store" | "Recall")
                && session::REGISTERS.contains(c.to_ascii_uppercase()) =>
            {
                self.choice = session::REGISTERS.find(c.to_ascii_uppercase()).unwrap();
                self.activate(app, 0)
            }
            "0" if matches!(self.page, "BASE" | "Matrix") => {
                self.choice = 9;
                self.activate(app, 0)
            }
            _ if !self.search() && matches!(c, '1'..='9') => {
                self.choice = c as usize - '1' as usize;
                self.activate(app, 0)
            }
            _ => (),
        }
    }
    pub fn press(&mut self, app: &Calculator, i: usize) {
        if self.cancel_job() && i == 34 {
            return;
        }
        if self.prompt.is_some() && i >= 50 {
            return;
        }
        app.set_control(-1);
        if i == 50 {
            self.perform(app, Page("Menu"));
            return;
        }
        if i >= 52 {
            let cmd = match i {
                52 => Page("Menu"),
                53 if self.s.mode() == 5 => Edit(Execute),
                53 => Edit(Grid(0)),
                _ => Edit(Cell(i - 54 + grid_offset(&self.s))),
            };
            self.perform(app, cmd);
            return;
        }
        if i == 51 {
            self.s.complete();
            return;
        }
        let offset = if self.alpha {
            100
        } else if self
            .prompt
            .as_ref()
            .map_or(self.s.shifted, |p| p.input.shifted)
        {
            50
        } else {
            0
        };
        let special = match (self.s.mode(), offset, i) {
            (2, 0, 25) => Some(Type('i')),
            (4, 0, 14..=17) => Some(Radix([10, 16, 2, 8][i - 14])),
            (4, 0, 18..=23) => Some(Type((b'A' + (i - 18) as u8) as char)),
            _ => None,
        };
        if let Some(a) = special {
            self.perform(app, Edit(a));
            self.light(app, i);
            return;
        }
        let entry = self
            .entries
            .iter()
            .find(|e| e.face == Some(i + offset))
            .or_else(|| self.entries.iter().find(|e| e.face == Some(i)));
        if let Some(e) = entry {
            self.perform(app, e.cmd);
            self.light(app, i)
        }
    }
    fn light(&self, app: &Calculator, i: usize) {
        app.set_lit(i as i32);
        let weak = app.as_weak();
        self.timer.start(
            TimerMode::SingleShot,
            Duration::from_millis(115),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.set_lit(-1)
                }
            },
        )
    }
    pub fn input(
        &mut self,
        app: &Calculator,
        c: char,
        ctrl: bool,
        shift: bool,
        alt: bool,
        repeat: bool,
    ) {
        let key = chord(c, ctrl, shift, alt);
        if key.is_empty() {
            return;
        }
        if self.cancel_job() && key == "Esc" {
            return;
        }
        if self.prompt.is_some() {
            let cmd = self
                .entries
                .iter()
                .find(|e| e.key(&self.s) == key)
                .map(|e| e.cmd)
                .or_else(|| (!alt && !ctrl && c.is_ascii_alphabetic()).then_some(Edit(Type(c))));
            if let Some(cmd) = cmd {
                self.prompt_command(cmd)
            }
            return;
        }
        if !self.page.is_empty() {
            if !repeat
                || matches!(key.as_str(), "Up" | "Down" | "Backspace")
                || c.is_ascii_alphanumeric() && !ctrl
            {
                self.panel_key(app, c, &key)
            }
            return;
        }
        let focus = app.get_control();
        if key == "Tab" || key == "Shift+Tab" {
            if focus < 0 && ((!shift && self.s.complete()) || self.s.jump_field(shift)) {
                return;
            }
            app.set_control((focus + 1 + if shift { 3 } else { 1 }) % 4 - 1);
            return;
        }
        app.set_control(-1);
        if focus >= 0 && matches!(key.as_str(), "Enter" | "Esc") {
            if key == "Enter" {
                manage(app, focus)
            }
            return;
        }
        let count = self.s.suggestions().len();
        if count > 0 && matches!(key.as_str(), "Up" | "Down") {
            self.s.choice = (self.s.choice + if key == "Up" { count - 1 } else { 1 }) % count;
            return;
        }
        if key == "Esc" && (self.alpha || self.s.shifted || count > 0 || !self.notice.is_empty()) {
            self.alpha = false;
            self.s.shifted = false;
            self.s.dismissed = true;
            self.notice.clear();
            return;
        }
        let entry = self.entries.iter().find(|e| e.key(&self.s) == key);
        if let Some(e) = entry {
            if repeat
                && !matches!(
                    e.cmd,
                    Edit(Type(_) | Back | Delete | Left | Right | Up | Down)
                )
            {
                return;
            }
            let face = e.face;
            if (self.s.shifted || self.alpha)
                && let Some(i) = face.filter(|i| *i < 50)
            {
                self.press(app, i);
                return;
            }
            self.perform(app, e.cmd);
            if let Some(i) = face {
                self.light(app, i % 50)
            }
        } else if !alt && !ctrl && !self.entries.iter().any(|e| e.chord == key) {
            match c {
                ' ' => self.perform(app, Edit(Right)),
                'π' => self.perform(app, Edit(Pi)),
                '√' => self.perform(app, Edit(Root)),
                '²' => self.perform(app, Edit(Square)),
                '³' => self.perform(app, Edit(Cube)),
                _ if c.is_ascii_alphabetic()
                    || "÷×−∫Σ∑∠".contains(c)
                    || self.s.mode() >= 5 && ";·∙•⁻¹".contains(c) =>
                {
                    self.perform(app, Edit(Type(c)))
                }
                _ => (),
            }
        }
    }
}
