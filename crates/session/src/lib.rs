pub use ansmath::*;
mod everyday;
mod sheet;
pub use sheet::*;
mod workflow;
pub use everyday::*;
mod storage;
pub use storage::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Grid(u8),
    Cell(usize),
    Word(&'static str),
    Mode(u8),
    Radix(u32),
    Format(bool),
    BaseWord(&'static str),
    Catalog(bool, usize),
    SelectAll,
    ExtendLeft,
    ExtendRight,
    Function(&'static str),
    Cube,
    Inverse,
    TenPower,
    Exponent,
    Mixed,
    Engineering(i32),
    Dms,
    Undo,
    Redo,
    Insert,
    On,
    Store(usize),
    Recall(usize),
    Memory(bool),
    Reset(u8),
    Type(char),
    Root,
    Pi,
    Ans,
    Power,
    Square,
    Fraction,
    Execute,
    Swap,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Clear,
    Back,
    Delete,
    Shift,
}
#[derive(Default, Clone)]
pub struct Session {
    pub sheet: Sheet,
    parked: Vec<Session>,
    mode_id: u8,
    radix_id: u32,
    pub once: Option<bool>,
    result: Option<Value>,
    pub cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub solution: Option<(char, f64)>,
    pub resume: Option<f64>,
    pub repeat: Option<bool>,
    anchor: Option<usize>,
    pub prefs: Preferences,
    pub registers: Registers,
    pub history: Vec<Record>,
    pub dirty: bool,
    pub disp: bool,
    pub overwrite: bool,
    pub dismissed: bool,
    pub choice: usize,
    pub xy: Option<(Value, Value)>,
    engineering: Option<i32>,
    dms: bool,
    mix: bool,
    undo: Vec<Draft>,
    redo: Vec<Draft>,
    replay: Vec<Draft>,
    browsing: usize,
    backup: Option<Draft>,
    step: usize,
    swapped: bool,
    pub tokens: Vec<Token>,
    pub cursor: usize,
    pub ans: Option<Value>,
    pub fault: Option<Fault>,
    pub committed: bool,
    pub shifted: bool,
}
use Action::*;
use Token::{Char, Next};
impl Session {
    pub fn mode(&self) -> u8 {
        self.mode_id.max(1)
    }
    pub fn radix(&self) -> u32 {
        if self.radix_id == 0 {
            10
        } else {
            self.radix_id
        }
    }
    pub fn displayed(&self) -> Option<&Value> {
        self.result.as_ref().or(self.ans.as_ref())
    }
    fn switch(&mut self, n: u8) {
        if !(1..=8).contains(&n) || n == self.mode() {
            return;
        }
        // Only the active workspace owns the parked list and shared state.
        let mut parked = std::mem::take(&mut self.parked);
        let mut next = parked
            .iter()
            .position(|s| s.mode() == n)
            .map(|i| parked.swap_remove(i))
            .unwrap_or_default();
        next.mode_id = n;
        if matches!(n, 6 | 8) && next.sheet.data[0].is_empty() {
            next.apply(Grid(10))
        }
        next.prefs = std::mem::take(&mut self.prefs);
        if n == 3 && next.sheet.model == 0 {
            next.sheet.model = 1;
            next.sheet.open = true;
        }
        next.registers = std::mem::take(&mut self.registers);
        next.ans = self.ans.take();
        next.history = std::mem::take(&mut self.history);
        next.dirty = std::mem::take(&mut self.dirty);
        self.shifted = false;
        parked.push(std::mem::replace(self, next));
        self.parked = parked;
    }
    pub fn focus_slot(&mut self, at: usize) {
        if !matches!(self.tokens.get(at), Some(Next | Token::End)) {
            return;
        }
        self.cursor = at;
        self.anchor = None;
        self.fault = None;
        self.dismissed = false;
        self.choice = 0;
        self.step = 0;
        self.committed = false;
        self.disp = false;
        self.repeat = None;
        self.solution = None;
        self.resume = None;
        self.xy = None;
    }
    pub fn jump_field(&mut self, backward: bool) -> bool {
        if self.sheet.open {
            self.apply(if backward { Left } else { Right });
            return true;
        }
        self.anchor = None;
        if self.sum_move(backward, true) {
            return true;
        }
        let mut slots = self
            .tokens
            .windows(2)
            .enumerate()
            .filter_map(|(i, pair)| match pair {
                [
                    Token::Root | Token::Power | Token::Fraction | Token::Call(_) | Next,
                    Next | Token::End,
                ] => Some(i + 1),
                _ => None,
            });
        let next = if backward {
            slots.rfind(|&i| i < self.cursor)
        } else {
            slots.find(|&i| i > self.cursor)
        };
        if let Some(i) = next {
            self.cursor = i;
            self.fault = None;
            true
        } else {
            false
        }
    }
    pub fn lines(&self) -> (String, String) {
        if self.committed
            && let Some((c, r)) = self.solution
        {
            return (
                format!(
                    "{c} = {}",
                    decimal(self.displayed().unwrap().number(), self.prefs.precision)
                ),
                format!("L − R = {}", decimal(r, 0)),
            );
        }
        if let Some(e) = &self.fault {
            return (e.message.into(), "Edit at the cursor".into());
        }
        if (self.mode() >= 5 || self.mode() == 3) && !self.committed {
            return (
                String::new(),
                match self.mode() {
                    3 => "F2 1 · Statistics   ·   F8 tools",
                    7 => "f(X)   ·   Enter for Start, End, Step",
                    5 => "Type an equation · F8 coefficients",
                    6 => "F2 4 · Matrix tools",
                    _ => "F2 5 · Vector tools",
                }
                .into(),
            );
        }
        if !self.sheet.roots.is_empty() {
            return self.root_lines();
        }
        let value = if self.committed {
            self.displayed().cloned()
        } else {
            self.evaluate_part(true).ok().map(|o| o.value)
        };
        value.map(|v| self.output(v)).unwrap_or_default()
    }
    fn insert(&mut self, items: &[Token], advance: usize) {
        self.tokens
            .splice(self.cursor..self.cursor, items.iter().cloned());
        self.cursor += advance;
    }
    fn wrap(&mut self) {
        let mut start = self.cursor;
        let mut depth = 0;
        let mut parens = 0;
        for t in self.tokens[..self.cursor].iter().rev() {
            match t {
                Token::End => depth += 1,
                Token::Power | Token::Fraction | Token::Root | Token::Call(_) => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1
                }
                Next if depth == 0 => break,
                Char(')') if depth == 0 => parens += 1,
                Char('(') if depth == 0 => {
                    if parens == 0 {
                        break;
                    }
                    parens -= 1
                }
                Char('+' | '-' | '*' | '÷' | '=' | ',' | ':') if depth == 0 && parens == 0 => {
                    break;
                }
                _ => (),
            };
            start -= 1;
        }
        self.insert(&[Next, Token::End], usize::from(start != self.cursor));
        self.tokens.insert(start, Token::Fraction);
        self.cursor += 1;
    }
    fn remove(&mut self, i: usize) {
        match self.tokens.get(i) {
            None => (),
            Some(Char(_) | Token::Ans | Token::Literal(_)) => {
                self.tokens.remove(i);
                self.cursor = i;
            }
            Some(_) => {
                let mut stack = vec![];
                let mut markers = vec![];
                for (j, t) in self.tokens.iter().enumerate() {
                    match t {
                        Token::Root | Token::Power | Token::Fraction | Token::Call(_) => {
                            stack.push(vec![j])
                        }
                        Next => stack.last_mut().unwrap().push(j),
                        Token::End => {
                            let mut row = stack.pop().unwrap();
                            row.push(j);
                            if row.contains(&i) {
                                markers = row;
                                break;
                            }
                        }
                        _ => (),
                    }
                }
                self.cursor = i - markers.iter().filter(|&&j| j < i).count();
                for j in markers.into_iter().rev() {
                    self.tokens.remove(j);
                }
            }
        }
    }
    pub fn apply(&mut self, action: Action) {
        if (self.raw_mode()
            || self.mode() == 7
                && (self.sheet.open
                    || matches!(
                        action,
                        Execute | Grid(_) | Memory(_) | Store(_) | Catalog(true, _)
                    )))
            && !matches!(action, Mode(_) | Reset(_) | Shift | On)
        {
            if let Err(e) = self.sheet_action(action) {
                if self.sheet.open {
                    self.fault = Some(e)
                } else {
                    self.fail(e)
                }
            }
            return;
        }
        if matches!(action, Reset(1 | 3)) {
            if self.prefs.freq {
                self.toggle_frequency()
            }
            self.switch(1)
        }
        if matches!(action, Reset(2 | 3)) {
            self.parked.retain(|s| matches!(s.mode(), 1 | 2 | 4));
            self.sheet = Sheet::default();
            if self.mode() == 3 {
                self.sheet.model = 1;
                self.sheet.open = true
            }
            if matches!(self.mode(), 6 | 8) {
                self.apply(Grid(10))
            }
        }
        if action == Reset(3) {
            self.parked.clear()
        }
        match action {
            Mode(n) => {
                self.switch(n);
                return;
            }
            Radix(n) => {
                if self.mode() == 4 && matches!(n, 2 | 8 | 10 | 16) {
                    self.radix_id = n;
                    self.fault = None
                }
                return;
            }
            Format(p) => {
                if self.mode() == 2 {
                    self.once = Some(p)
                }
                return;
            }
            BaseWord(w) => {
                if self.mode() == 4 {
                    if self.committed && matches!(w, "and" | "or" | "xor" | "xnor") {
                        self.apply(Ans)
                    }
                    for c in w.chars() {
                        self.apply(Type(c))
                    }
                }
                return;
            }
            _ => (),
        }
        if self.committed && !matches!(action, Swap | Shift | Execute | Store(_) | Memory(_)) {
            self.once = None
        }
        if self.mode() == 4
            && matches!(
                action,
                Function(_)
                    | Catalog(..)
                    | Root
                    | Pi
                    | Power
                    | Square
                    | Cube
                    | Inverse
                    | Dms
                    | Engineering(_)
                    | Exponent
                    | Mixed
                    | TenPower
            )
        {
            self.fault = Some(Fault {
                at: self.cursor,
                message: "Unavailable in BASE-N",
            });
            return;
        }
        if !matches!(action, Shift | Swap | Execute) {
            self.solution = None;
            self.repeat = None;
            self.resume = None
        }
        if matches!(action, SelectAll | ExtendLeft | ExtendRight) {
            self.committed = false;
            self.fault = None;
            self.step = 0;
            self.disp = false;
            self.xy = None;
            self.anchor.get_or_insert(self.cursor);
            match action {
                SelectAll => {
                    self.anchor = Some(0);
                    self.cursor = self.tokens.len()
                }
                ExtendLeft => self.cursor = self.cursor.saturating_sub(1),
                _ => self.cursor = (self.cursor + 1).min(self.tokens.len()),
            }
            return;
        }
        if self.anchor.is_some() && !matches!(action, Shift | Insert) {
            let range = self.selection();
            self.anchor = None;
            if !range.is_empty()
                && matches!(
                    action,
                    Delete
                        | Back
                        | Type(_)
                        | Root
                        | Fraction
                        | Pi
                        | Function(_)
                        | Ans
                        | Mixed
                        | Exponent
                        | TenPower
                )
            {
                self.checkpoint();
                self.cursor = range.start;
                self.tokens.drain(range);
                self.fault = None;
                if matches!(action, Delete | Back) {
                    return;
                }
                self.apply(action);
                self.undo.pop();
                return;
            }
        }
        if self.special(action) {
            return;
        }
        if action == Shift {
            self.shifted = !self.shifted;
            return;
        }
        let shift = std::mem::take(&mut self.shifted);
        let action = match action {
            Type('²') => Square,
            Type('³') => Cube,
            Type('∫') => Function("int"),
            Type('Σ' | '∑') => Function("sum"),
            Type('/') | Fraction if self.prefs.style == 2 || self.mode() == 4 => Type('÷'),
            Type('/') => Fraction,
            Type('^') if self.mode() != 4 => Power,
            Type('@') if self.mode() == 2 => Type('∠'),
            Type('√') => Root,
            Type('π') => Pi,
            Type(' ') => Right,
            Type('×') => Type('*'),
            Type('−') => Type('-'),
            a => a,
        };
        if action == Swap {
            self.engineering = None;
            self.dms = false;
            if shift {
                self.mix = !self.mix;
                return;
            }
            self.swapped = !self.swapped;
            return;
        }
        if action == Clear && shift {
            return;
        }
        self.fault = None;
        if action == Execute {
            self.execute(shift);
            return;
        }
        if matches!(action, Up | Down) {
            self.browse(action == Up);
            return;
        }
        if !matches!(action, Left | Right | Home | End) {
            self.checkpoint()
        }
        self.browsing = 0;
        self.step = 0;
        self.disp = false;
        self.xy = None;
        self.engineering = None;
        self.dms = false;
        self.mix = false;
        if self.committed {
            match action {
                Execute => return,
                Left | Back => {
                    self.committed = false;
                    self.cursor = self.tokens.len();
                    return;
                }
                Right | Down | Delete => return,
                Up | Home | End => (),
                a => {
                    self.tokens.clear();
                    self.cursor = 0;
                    if matches!(
                        a,
                        Type('+' | '-' | '*' | '÷' | '!' | '%' | 'ⓒ' | 'ⓟ' | 'ᵈ' | 'ʳ' | 'ᵍ')
                            | Fraction
                            | Power
                            | Square
                            | Cube
                            | Inverse
                            | Catalog(true, _)
                    ) {
                        self.insert(&[Token::Ans], 1)
                    }
                }
            }
            self.committed = false;
        }
        self.swapped = false;
        if self.tokens.len() > 504
            && !matches!(action, Back | Delete | Left | Right | Clear | Home | End)
        {
            self.fault = Some(Fault {
                at: self.cursor,
                message: "Input limit",
            });
            return;
        }
        if self.overwrite
            && self.prefs.style != 2
            && matches!(action, Root | Function(_) | Fraction | Power)
        {
            self.overwrite = false;
            if self.wrap_next(action) {
                return;
            }
        }
        match action {
            Clear => {
                self.tokens.clear();
                self.cursor = 0
            }
            Left => self.cursor = self.cursor.saturating_sub(1),
            Right | Down => {
                if !self.sum_move(false, false) {
                    self.cursor = (self.cursor + 1).min(self.tokens.len())
                }
            }
            Home => self.cursor = 0,
            End => self.cursor = self.tokens.len(),
            Back if self.cursor > 0 => self.remove(self.cursor - 1),
            Delete => self.remove(self.cursor),
            Fraction => self.wrap(),
            Root => self.insert(&[Token::Root, Token::End], 1),
            Power => self.insert(&[Token::Power, Token::End], 1),
            Square => self.insert(&[Token::Power, Char('2'), Token::End], 3),
            Cube => self.insert(&[Token::Power, Char('3'), Token::End], 3),
            Inverse => self.insert(&[Token::Power, Char('-'), Char('1'), Token::End], 4),
            Function(name) => self.call(name),
            Catalog(conv, code) if (1..=40).contains(&code) => self.catalog(conv, code),
            Mixed => self.call("mixed"),
            Exponent | TenPower => self.exponent(action == Exponent),
            Pi => self.insert(&[Char('π')], 1),
            Ans => self.insert(&[Token::Ans], 1),
            // Explicit function notation keeps sum(expression, lower, upper).
            Type('(') if self.fresh_sum() => self.cursor -= 2,
            Type('(')
                if matches!(
                    self.tokens[..self.cursor].last(),
                    Some(Token::Root | Token::Call(_))
                ) => {}
            Type(',' | '=' | ')' | ':')
                if matches!(self.tokens.get(self.cursor), Some(Token::End))
                    && self.in_script()
                    && !self.unclosed_paren() =>
            {
                self.cursor += 1;
                self.apply(action);
                self.undo.pop();
            }
            Type(',') if self.tokens.get(self.cursor) == Some(&Next) => self.cursor += 1,
            Type(')')
                if self.tokens.get(self.cursor) == Some(&Token::End) && !self.unclosed_paren() =>
            {
                self.cursor += 1
            }
            Type(c) if self.mode() == 4 => self.insert(&[Char(c)], 1),
            Type('⁻') if self.mode() == 2 => {
                self.insert(&[Token::Power, Char('-'), Token::End], 2)
            }
            Type('¹') if self.mode() == 2 => {
                self.character('1');
                if self.tokens.get(self.cursor) == Some(&Token::End) {
                    self.cursor += 1
                }
            }
            Type(c) => self.character(c),
            _ => (),
        }
    }
    fn unclosed_paren(&self) -> bool {
        let mut count = 0;
        for t in self.tokens[..self.cursor].iter().rev() {
            match t {
                Char(')') | Token::End => count += 1,
                Char('(') if count == 0 => return true,
                Char('(') | Token::Root | Token::Fraction | Token::Power | Token::Call(_) => {
                    if count == 0 {
                        break;
                    }
                    count -= 1
                }
                _ => (),
            }
        }
        false
    }
}
