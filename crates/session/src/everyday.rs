use super::*;
use Token::{Call, Literal};
use serde::{Deserialize, Serialize};
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub freq: bool,
    pub polar: bool,
    pub angle: u8,
    pub style: u8,
    pub precision: u8,
    pub mixed: bool,
    pub comma: bool,
    pub contrast: u8,
    pub no_suggestions: bool,
    pub save_history: bool,
    pub bindings: std::collections::BTreeMap<String, String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Registers(pub [Value; 9]);
impl Default for Registers {
    fn default() -> Self {
        Self(std::array::from_fn(|_| int(0)))
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    #[serde(default)]
    pub mode: u8,
    #[serde(default)]
    pub radix: u32,
    pub tokens: Vec<Token>,
    pub value: Value,
    pub pinned: bool,
}
#[derive(Clone)]
pub(super) struct Draft(Vec<Token>, usize, u32);
pub const WORDS: &[&str] = &[
    "arg", "conjg", "sin", "sqrt", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "log", "ln", "exp", "root", "cbrt", "abs", "pol", "rec", "rnd",
    "ranint", "ncr", "npr", "pi", "ans", "mixed", "int", "diff", "sum", "const", "conv",
];
pub const CONSTANT_NAMES: [&str; 40] = [
    "protonmass",
    "neutronmass",
    "electronmass",
    "muonmass",
    "bohrradius",
    "planckconstant",
    "nuclearmagneton",
    "bohrmagneton",
    "reducedplanck",
    "finestructure",
    "classicalelectronradius",
    "comptonwavelength",
    "protongyromagneticratio",
    "protoncompton",
    "neutroncompton",
    "rydbergconstant",
    "atomicmassunit",
    "protonmagneticmoment",
    "electronmagneticmoment",
    "neutronmagneticmoment",
    "muonmagneticmoment",
    "faradayconstant",
    "elementarycharge",
    "avogadroconstant",
    "boltzmannconstant",
    "molarvolume",
    "gasconstant",
    "speedoflight",
    "firstradiation",
    "secondradiation",
    "stefanboltzmann",
    "electricconstant",
    "magneticconstant",
    "fluxquantum",
    "gravity",
    "conductancequantum",
    "vacuumimpedance",
    "celsiusoffset",
    "gravitation",
    "atmosphere",
];
pub fn linear(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut stack = vec![];
    for t in tokens {
        match t {
            Char('ⓒ') => out.push_str("nCr"),
            Char('ⓟ') => out.push_str("nPr"),
            Char(c) => out.push(*c),
            Token::Ans => out.push_str("Ans"),
            Literal(v) => out.push_str(&format!("({})", v.reusable())),
            Next => out.push_str(if stack.last() == Some(&true) {
                ")÷("
            } else {
                ","
            }),
            Token::End => {
                out.push(')');
                if stack.pop() == Some(true) {
                    out.push(')')
                }
            }
            _ => {
                stack.push(*t == Token::Fraction);
                out.push_str(match t {
                    Call(n) => n,
                    Token::Root => "sqrt",
                    Token::Power => "^",
                    _ => "(",
                });
                out.push('(')
            }
        }
    }
    out
}
impl Session {
    // Expand across structural boundaries so deleting a selection never leaves orphan markers.
    pub fn selection(&self) -> std::ops::Range<usize> {
        let Some(anchor) = self.anchor else {
            return 0..0;
        };
        let mut range = anchor.min(self.cursor)..anchor.max(self.cursor);
        let mut stack = Vec::new();
        for (i, t) in self.tokens.iter().enumerate() {
            match t {
                Token::Call(_) | Token::Root | Token::Fraction | Token::Power => {
                    stack.push((i, range.contains(&i)))
                }
                Next if range.contains(&i) => {
                    if let Some((_, selected)) = stack.last_mut() {
                        *selected = true
                    }
                }
                Token::End => {
                    if let Some((start, selected)) = stack.pop()
                        && (selected || range.contains(&i))
                    {
                        range = range.start.min(start)..range.end.max(i + 1)
                    }
                }
                _ => (),
            }
        }
        range
    }
    fn draft(&self) -> Draft {
        Draft(self.tokens.clone(), self.cursor, self.radix())
    }
    fn load_draft(&mut self, Draft(t, i, radix): Draft) {
        self.radix_id = radix;
        self.once = None;
        self.solution = None;
        self.repeat = None;
        self.resume = None;
        self.anchor = None;
        self.tokens = t;
        self.cursor = i;
        self.committed = false;
        self.step = 0;
        self.disp = false;
        self.fault = None;
        self.xy = None;
        self.engineering = None;
        self.dms = false;
        self.swapped = false;
        self.mix = false;
    }
    pub(super) fn checkpoint(&mut self) {
        if self.undo.len() >= 80 {
            self.undo.remove(0);
        }
        self.undo.push(self.draft());
        self.redo.clear();
    }
    pub fn restore(&mut self, i: usize, answer: bool) {
        self.anchor = None;
        let Some(row) = self.history.get(i).cloned() else {
            return;
        };
        if answer && (self.raw_mode() || self.sheet.open) {
            self.paste(&format!("({})", row.value.reusable()));
            return;
        }
        if !answer {
            self.switch(row.mode.max(1));
            if self.mode() >= 5 || self.mode() == 3 {
                self.sheet.close()
            }
            if self.mode() == 4 {
                self.apply(Radix(row.radix))
            }
        }
        self.checkpoint();
        self.browsing = 0;
        if answer {
            if self.committed {
                self.load_draft(Draft(vec![], 0, self.radix()))
            }
            if self.tokens.len() < 512 {
                self.insert(&[Literal(row.value)], 1);
                self.fault = None
            }
        } else {
            let n = row.tokens.len();
            self.load_draft(Draft(row.tokens, n, self.radix()))
        }
    }
    pub(super) fn browse(&mut self, up: bool) {
        if up && self.browsing < self.replay.len() {
            if self.browsing == 0 {
                self.backup = Some(if self.committed {
                    Draft(vec![], 0, self.radix())
                } else {
                    self.draft()
                })
            }
            self.browsing += 1
        } else if !up && self.browsing > 0 {
            self.browsing -= 1
        } else {
            return;
        }
        if self.browsing == 0 {
            if let Some(d) = self.backup.take() {
                self.load_draft(d)
            }
        } else {
            self.load_draft(self.replay[self.replay.len() - self.browsing].clone())
        }
    }
    pub fn clear_replay(&mut self) {
        for s in &mut self.parked {
            s.replay.clear();
            s.browsing = 0;
            s.backup = None;
        }
        self.sheet.close();
        self.replay.clear();
        self.browsing = 0;
        self.backup = None;
        self.undo.clear();
        self.redo.clear();
        self.overwrite = false;
        self.load_draft(Draft(vec![], 0, self.radix()))
    }
    fn part(&self) -> &[Token] {
        let rest = &self.tokens[self.step..];
        &rest[..rest
            .iter()
            .position(|t| *t == Char(':'))
            .unwrap_or(rest.len())]
    }
    pub(super) fn evaluate_part(&self, preview: bool) -> Result<Output, Fault> {
        if preview && self.tokens.contains(&Char(':')) {
            return Err(Fault {
                at: 0,
                message: "Disp",
            });
        }
        if self.mode() == 4 {
            return base_eval(self.part(), self.radix(), self.ans.as_ref());
        }
        let (body, offset) = match self.part() {
            [Char(c), Char('='), rest @ ..] if REGISTERS.contains(*c) && !preview => (rest, 2),
            t => (t, 0),
        };
        calculate(body, self.ans.as_ref(), &self.environment(preview)).map_err(|mut e| {
            e.at += offset;
            e
        })
    }
    pub(super) fn fail(&mut self, mut e: Fault) {
        e.at = (e.at + self.step).min(self.tokens.len());
        self.cursor = e.at;
        self.fault = Some(e);
        self.committed = false;
    }
    pub(super) fn execute(&mut self, shift: bool) {
        if self.committed {
            if self.disp {
                self.step += self.part().len() + 1
            } else {
                if shift {
                    self.swapped = self.prefs.style == 0
                }
                return;
            }
        }
        self.disp = false;
        let result = self.evaluate_part(false);
        self.publish(result, shift)
    }
    pub(super) fn publish(&mut self, result: Result<Output, Fault>, shift: bool) {
        match result {
            Err(e) => self.fail(e),
            Ok(out) => {
                if self.solution.is_none()
                    && let [Char(c), Char('='), ..] = self.part()
                    && let Some(i) = REGISTERS.find(*c)
                {
                    self.registers.0[i] = out.value.clone()
                }
                self.xy = out.xy;
                if let Some((x, y)) = &self.xy {
                    self.registers.0[6] = x.clone();
                    self.registers.0[7] = y.clone()
                }
                self.dms = self.part().contains(&Char('°'));
                self.disp = self.step + self.part().len() < self.tokens.len();
                if self.step == 0 {
                    self.record_replay();
                }
                self.browsing = 0;
                self.remember(self.part().to_vec(), out.value.clone());
                self.result = Some(out.value.clone());
                self.ans = Some(out.value);
                self.dirty = true;
                self.committed = true;
                self.swapped = shift && self.prefs.style == 0;
            }
        }
    }
    pub(super) fn record_replay(&mut self) {
        if self.replay.len() >= 100 {
            self.replay.remove(0);
        }
        self.replay
            .push(Draft(self.tokens.clone(), self.tokens.len(), self.radix()));
    }
    pub(super) fn remember(&mut self, tokens: Vec<Token>, value: Value) {
        self.history.insert(
            0,
            Record {
                mode: self.mode(),
                radix: self.radix(),
                tokens,
                value,
                pinned: false,
            },
        );
        if self.history.len() > 200 {
            let i = self.history.iter().rposition(|r| !r.pinned).unwrap_or(200);
            self.history.remove(i);
        }
        self.dirty = true;
    }
    pub(super) fn output(&self, v: Value) -> (String, String) {
        let p = &self.prefs;
        if self.mode() == 4 {
            return (
                base_text(&v, self.radix()).unwrap_or_else(|| "Math ERROR".into()),
                String::new(),
            );
        }
        if self.mode() == 2 && (matches!(v, Value::Complex(_)) || self.once.unwrap_or(p.polar)) {
            let (mut a, mut b) = v.complex_lines(
                self.once.unwrap_or(p.polar),
                p.angle,
                p.precision,
                p.style == 2,
            );
            if p.style != 2 && (self.swapped ^ (p.style != 0)) && !b.is_empty() {
                std::mem::swap(&mut a, &mut b)
            }
            if p.comma {
                a = a.replace('.', ",");
                b = b.replace('.', ",")
            }
            return (a, b);
        }
        let x = v.number();
        let (mut a, mut b) = v.formatted(p.precision, p.mixed ^ self.mix);
        if (self.swapped ^ (p.style != 0)) && !b.is_empty() {
            std::mem::swap(&mut a, &mut b)
        }
        if let Some(exp) = self.engineering {
            a = format!("{} ×10^{}", decimal(x / 10f64.powi(exp), 0), exp);
            b.clear()
        }
        if self.dms {
            let seconds = (x.abs() * 360000.).round() / 100.;
            a = format!(
                "{}{}°{}′{}″",
                if x < 0. { "-" } else { "" },
                (seconds / 3600.).floor(),
                (seconds / 60.).floor() % 60.,
                decimal(seconds % 60., 0)
            );
            b.clear()
        }
        if let Some((x, y)) = &self.xy {
            a = format!("X = {}", decimal(x.number(), p.precision));
            b = format!("Y = {}", decimal(y.number(), p.precision))
        }
        if p.comma {
            a = a.replace('.', ",");
            b = b.replace('.', ",")
        }
        (a, b)
    }
    pub(super) fn special(&mut self, action: Action) -> bool {
        self.dismissed = false;
        self.choice = 0;
        match action {
            Undo | Redo => {
                let d = if action == Undo {
                    self.undo.pop()
                } else {
                    self.redo.pop()
                };
                if let Some(d) = d {
                    let now = self.draft();
                    if action == Undo {
                        self.redo.push(now)
                    } else {
                        self.undo.push(now)
                    }
                    self.load_draft(d);
                    self.browsing = 0
                }
            }
            On | Reset(_) => {
                self.clear_replay();
                if matches!(action, Reset(1 | 3)) {
                    self.mode_id = 1;
                    self.radix_id = 10;
                    self.prefs.polar = false;
                    self.prefs.angle = 0;
                    self.prefs.style = 0;
                    self.prefs.precision = 0;
                    self.prefs.mixed = false;
                    self.prefs.comma = false;
                    self.prefs.contrast = 0
                }
                if matches!(action, Reset(2 | 3)) {
                    self.registers = Registers::default();
                    self.ans = None
                }
                self.dirty = true
            }
            Insert => self.overwrite = !self.overwrite,
            Dms if self.committed => {
                self.dms = !self.dms;
                self.engineering = None
            }
            Dms => self.apply(Type('°')),
            Engineering(dir) => {
                if !self.committed {
                    self.execute(false)
                }
                if self.committed {
                    let x = self.displayed().unwrap().number();
                    if x != 0. {
                        let exp = self.engineering.map_or_else(
                            || {
                                (x.abs().log10() / 3.).floor() as i32 * 3
                                    + if dir > 0 { 3 } else { 0 }
                            },
                            |e| e + dir * 3,
                        );
                        self.engineering = Some(exp.clamp(-99, 99));
                        self.dms = false
                    }
                }
            }
            Recall(i) if i < 9 => {
                self.clear_entry();
                self.insert(&[Literal(self.registers.0[i].clone())], 1);
                self.execute(false)
            }
            Store(_) | Memory(_) => {
                let value = if self.committed || self.tokens.is_empty() {
                    if self.committed {
                        self.displayed().cloned().unwrap_or(int(0))
                    } else {
                        self.ans.clone().unwrap_or(int(0))
                    }
                } else {
                    match self.evaluate_part(false) {
                        Ok(o) if o.xy.is_none() => o.value,
                        Ok(_) => {
                            self.fail(Fault {
                                at: 0,
                                message: "Argument ERROR",
                            });
                            return true;
                        }
                        Err(e) => {
                            self.fail(e);
                            return true;
                        }
                    }
                };
                let (i, result) = match action {
                    Store(i) if i < 9 => (i, Ok(value.clone())),
                    Memory(sub) => (
                        8,
                        self.registers.0[8].clone().combine(
                            if sub { '-' } else { '+' },
                            value.clone(),
                            0,
                        ),
                    ),
                    _ => return true,
                };
                match result {
                    Err(e) => self.fail(e),
                    Ok(v) => {
                        self.registers.0[i] = v;
                        self.result = Some(value.clone());
                        self.ans = Some(value);
                        self.committed = true;
                        self.fault = None;
                        self.dirty = true
                    }
                }
            }
            _ => return false,
        }
        self.shifted = false;
        true
    }
    fn clear_entry(&mut self) {
        self.load_draft(Draft(vec![], 0, self.radix()));
        self.browsing = 0
    }
    pub(super) fn call(&mut self, name: &str) {
        let mut items = vec![Call(if name == "logbase" { "log" } else { name }.into())];
        if matches!(
            name,
            "root"
                | "logbase"
                | "mixed"
                | "pol"
                | "rec"
                | "ranint"
                | "int"
                | "diff"
                | "sum"
                | "conv"
        ) {
            items.push(Next)
        }
        if matches!(name, "mixed" | "int" | "sum") {
            items.push(Next)
        }
        items.push(Token::End);
        self.insert(
            &items,
            if name == "sum" && self.prefs.style != 2 {
                3
            } else {
                1
            },
        )
    }
    pub(super) fn wrap_next(&mut self, a: Action) -> bool {
        let start = self.cursor;
        let mut stop = start;
        let mut depth = 0;
        for t in &self.tokens[start..] {
            match t {
                Token::Root | Token::Power | Token::Fraction | Call(_) | Char('(') => depth += 1,
                Token::End | Char(')') if depth > 0 => depth -= 1,
                Token::End | Next | Char(')' | '+' | '-' | '*' | '÷' | ':' | ',') if depth == 0 => {
                    break;
                }
                _ => (),
            }
            stop += 1;
        }
        if stop == start || depth != 0 {
            return false;
        }
        let op = match a {
            Root => Token::Root,
            Power => Token::Power,
            Fraction => Token::Fraction,
            Function(n)
                if !matches!(n, "pol" | "rec" | "logbase" | "root" | "ranint" | "conv")
                    && !numerical_name(n) =>
            {
                Call(n.into())
            }
            _ => return false,
        };
        self.tokens.insert(stop, Token::End);
        if a == Fraction {
            self.tokens.insert(stop, Next)
        }
        self.tokens.insert(start, op);
        self.cursor = stop + 2;
        true
    }
    pub(super) fn exponent(&mut self, multiply: bool) {
        if multiply
            && matches!(
                self.tokens[..self.cursor].last(),
                Some(Char('0'..='9' | ')' | 'π') | Token::Ans | Token::End)
            )
        {
            self.insert(&[Char('*')], 1)
        }
        self.insert(&[Char('1'), Char('0'), Token::Power, Token::End], 3)
    }
    fn prefix(&self) -> String {
        self.tokens[..self.cursor]
            .iter()
            .rev()
            .map_while(|t| {
                if let Char(c) = t
                    && c.is_ascii_alphabetic()
                {
                    Some(c.to_ascii_lowercase())
                } else {
                    None
                }
            })
            .take(32)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }
    pub fn suggestions(&self) -> Vec<&'static str> {
        if self.raw_mode() || self.sheet.open {
            return vec![];
        }
        if self.mode() == 4 || (self.mode() == 2 && self.prefix() == "i") {
            return vec![];
        }
        if self.prefs.no_suggestions || self.dismissed || self.committed || self.anchor.is_some() {
            return vec![];
        }
        let prefix = self.prefix();
        if prefix.is_empty() {
            return vec![];
        }
        WORDS
            .iter()
            .chain(CONSTANT_NAMES.iter().filter(|_| prefix.len() >= 2))
            .copied()
            .filter(|n| self.mode() == 2 || !matches!(*n, "arg" | "conjg"))
            .filter(|n| {
                self.mode() != 7 || !matches!(*n, "conv" | "pol" | "rec" | "diff" | "int" | "sum")
            })
            .filter(|n| n.starts_with(&prefix) && n.len() > prefix.len())
            .collect()
    }
    pub fn complete(&mut self) -> bool {
        let Some(name) = self.suggestions().get(self.choice).copied() else {
            return false;
        };
        self.checkpoint();
        let count = self.prefix().len();
        self.tokens.drain(self.cursor - count..self.cursor);
        self.cursor -= count;
        self.expand(name);
        self.choice = 0;
        true
    }
    fn expand(&mut self, name: &str) {
        if let Some(i) = CONSTANT_NAMES.iter().position(|&n| n == name) {
            self.catalog(false, i + 1);
            return;
        }
        match name {
            "sqrt" => self.insert(&[Token::Root, Token::End], 1),
            "pi" => self.insert(&[Char('π')], 1),
            "ans" => self.insert(&[Token::Ans], 1),
            "ncr" => self.insert(&[Char('ⓒ')], 1),
            "npr" => self.insert(&[Char('ⓟ')], 1),
            _ => self.call(name),
        }
    }
    pub(super) fn character(&mut self, c: char) {
        if c == 'h'
            && self.cursor > 0
            && let Call(n) = &mut self.tokens[self.cursor - 1]
            && matches!(n.as_str(), "sin" | "cos" | "tan" | "asin" | "acos" | "atan")
        {
            n.push('h');
            return;
        }
        if c == 'e' && matches!(self.tokens[..self.cursor].last(), Some(Char('0'..='9'))) {
            self.exponent(true);
            return;
        }
        if self.overwrite
            && self.prefs.style == 2
            && matches!(self.tokens.get(self.cursor), Some(Char(_)))
        {
            self.tokens.remove(self.cursor);
        }
        let c = match c {
            'x' | 'y' | 'm' => c.to_ascii_uppercase(),
            _ => c,
        };
        self.insert(&[Char(c)], 1);
        if c.is_ascii_alphabetic() {
            let p = self.prefix();
            if CONSTANT_NAMES.iter().any(|n| n.starts_with(&p)) {
                if CONSTANT_NAMES.contains(&p.as_str()) {
                    self.tokens.drain(self.cursor - p.len()..self.cursor);
                    self.cursor -= p.len();
                    self.expand(&p);
                }
                return;
            }
            if let Some(name) = WORDS
                .iter()
                .filter(|n| p.ends_with(**n))
                .max_by_key(|n| n.len())
            {
                self.tokens.drain(self.cursor - name.len()..self.cursor);
                self.cursor -= name.len();
                self.expand(name)
            }
        }
    }
    pub fn paste(&mut self, text: &str) -> bool {
        if self.raw_mode() || self.sheet.open {
            return self.sheet_paste(text);
        }
        if text.len() > 2048 || text.trim().is_empty() {
            return false;
        }
        let mut tmp = Self {
            mode_id: self.mode(),
            radix_id: self.radix(),
            prefs: self.prefs.clone(),
            ..Self::default()
        };
        for c in text.chars().filter(|c| !c.is_whitespace()) {
            if !c.is_ascii_alphanumeric() && !"+-*/÷×−^().,%!√π°ᵈʳᵍ²³=:∫Σ∑∠@".contains(c)
            {
                return false;
            }
            tmp.apply(match c {
                '²' => Square,
                '³' => Cube,
                '/' => Type('÷'),
                _ => Type(c),
            });
            if tmp.fault.is_some() {
                return false;
            }
        }
        if !tmp.expensive()
            && !tmp.tokens.iter().any(|t| matches!(t, Char('=' | ':')))
            && tmp
                .evaluate_part(true)
                .is_err_and(|e| e.message == "Syntax ERROR")
            || tmp.tokens.len()
                + if self.committed {
                    0
                } else {
                    self.tokens.len() - self.selection().len()
                }
                > 504
        {
            return false;
        }
        self.checkpoint();
        let range = self.selection();
        self.anchor = None;
        if !range.is_empty() {
            self.cursor = range.start;
            self.tokens.drain(range);
        }
        if self.committed {
            self.clear_entry()
        }
        self.fault = None;
        self.insert(&tmp.tokens, tmp.tokens.len());
        true
    }
}
