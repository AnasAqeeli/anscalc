use super::*;
use Token::{Call, End as Close};
impl Session {
    pub(super) fn fresh_sum(&self) -> bool {
        matches!(&self.tokens[..self.cursor],[..,Call(n),Next,Next] if n=="sum")
            && self.tokens.get(self.cursor) == Some(&Close)
    }
    // Natural Σ: visit the bounds from top to bottom, then the expression.
    // Keep the token order stable for existing history and comma-separated input.
    pub(super) fn sum_move(&mut self, back: bool, tab: bool) -> bool {
        if self.prefs.style == 2
            || (!tab && !matches!(self.tokens.get(self.cursor), Some(Next | Close)))
        {
            return false;
        }
        let mut stack: Vec<Vec<usize>> = vec![];
        for (i, t) in self.tokens.iter().enumerate() {
            match t {
                Call(_) | Token::Fraction | Token::Power | Token::Root => stack.push(vec![i]),
                Next => {
                    if let Some(v) = stack.last_mut() {
                        v.push(i)
                    }
                }
                Close => {
                    let Some(v) = stack.pop() else { return false };
                    if v[0] >= self.cursor || i < self.cursor {
                        continue;
                    }
                    let &[start, a, b] = v.as_slice() else {
                        return false;
                    };
                    if !matches!(&self.tokens[start],Call(n) if n=="sum") {
                        return false;
                    }
                    self.cursor = match (self.cursor <= a, self.cursor <= b, back) {
                        (true, _, true) => b,
                        (true, _, false) if b + 1 == i => i,
                        (true, _, false) if a + 1 == b => b,
                        (true, _, false) => i + 1,
                        (_, true, true) => i,
                        (_, true, false) if b + 1 == i => i,
                        (_, true, false) => a,
                        (_, _, true) => return false,
                        (_, _, false) if a + 1 == b => b,
                        (_, _, false) if start + 1 == a => a,
                        _ => i + 1,
                    };
                    self.fault = None;
                    return true;
                }
                _ => (),
            }
        }
        false
    }
    pub fn expensive(&self) -> bool {
        self.tokens
            .iter()
            .any(|t| matches!(t,Call(n) if numerical_name(n)))
    }
    pub(super) fn environment(&self, preview: bool) -> Environment<'_> {
        Environment {
            complex: self.mode() == 2,
            angle: self.prefs.angle,
            precision: self.prefs.precision,
            registers: &self.registers.0,
            preview,
            linear: self.prefs.style == 2,
            cancel: self.cancel.as_deref(),
        }
    }
    pub(super) fn in_script(&self) -> bool {
        let mut depth = 0;
        for t in self.tokens[..self.cursor].iter().rev() {
            match t {
                Close => depth += 1,
                Token::Power | Token::Fraction | Token::Root | Call(_) => {
                    if depth == 0 {
                        return matches!(t, Token::Power | Token::Fraction);
                    }
                    depth -= 1
                }
                _ => (),
            }
        }
        false
    }
    pub(super) fn catalog(&mut self, conv: bool, code: usize) {
        let digits = [
            Char((b'0' + (code / 10) as u8) as char),
            Char((b'0' + (code % 10) as u8) as char),
            Close,
        ];
        if conv {
            let mut start = self.cursor;
            let mut depth = 0;
            for t in self.tokens[..self.cursor].iter().rev() {
                match t {
                    Close => depth += 1,
                    Token::Power | Token::Root | Token::Fraction | Call(_) => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1
                    }
                    Next | Char(':') if depth == 0 => break,
                    _ => (),
                }
                start -= 1
            }
            let empty = start == self.cursor;
            self.tokens.insert(start, Call("conv".into()));
            self.cursor += 1;
            self.insert(&[Next], 1);
            self.insert(&digits, 3);
            if empty {
                self.cursor = start + 1
            }
        } else {
            self.insert(&[Token::Literal(Value::Approx(CONSTANTS[code - 1].1))], 1)
        }
    }
    fn equation(&self) -> (&[Token], char) {
        match &self.tokens[..] {
            [expr @ .., Char(','), Char(c)] if REGISTERS.contains(*c) => (expr, *c),
            t => (t, 'X'),
        }
    }
    pub fn prompts(&self, solve: bool) -> Result<Vec<char>, Fault> {
        if self.mode() >= 3 || (solve && self.mode() != 1) {
            return Err(Fault {
                at: 0,
                message: "Mode ERROR",
            });
        }
        let (t, target) = if solve {
            self.equation()
        } else {
            (&self.tokens[..], ' ')
        };
        let mut vars = vec![];
        let mut parens = 0;
        let mut bound = vec![];
        for (i, tok) in t.iter().enumerate() {
            if solve && (forbidden(tok) || matches!(tok, Char(':'))) {
                return Err(Fault {
                    at: i,
                    message: "Syntax ERROR",
                });
            }
            match tok {
                Char('(') => parens += 1,
                Char(')') => parens -= 1,
                Call(n) => bound.push(numerical_name(n)),
                Token::Power | Token::Root | Token::Fraction => bound.push(false),
                Next => {
                    if let Some(v) = bound.last_mut() {
                        *v = false
                    }
                }
                Close => {
                    bound.pop();
                }
                Char(c)
                    if REGISTERS.contains(*c)
                        && !vars.contains(c)
                        && !(*c == 'X' && bound.contains(&true))
                        && (solve || t.get(i + 1) != Some(&Char('='))) =>
                {
                    vars.push(*c)
                }
                _ => (),
            }
        }
        if solve {
            if parens != 0 {
                return Err(Fault {
                    at: t.len(),
                    message: "Syntax ERROR",
                });
            }
            if !vars.contains(&target) {
                return Err(Fault {
                    at: 0,
                    message: "Variable ERROR",
                });
            }
            vars.retain(|c| *c != target);
            vars.push(target)
        }
        if vars.is_empty() {
            return Err(Fault {
                at: 0,
                message: "Variable ERROR",
            });
        }
        Ok(vars)
    }
    pub fn solve_auto(&mut self, parameters: &[Value]) {
        let mut inputs = parameters.to_vec();
        let mut resume = None;
        for seed in [1, -1, 0, 10, -10, 100, -100] {
            inputs.push(int(seed));
            self.workflow(true, &inputs, 0);
            inputs.pop();
            if self.committed
                || self
                    .fault
                    .as_ref()
                    .is_some_and(|e| !matches!(e.message, "Can't Solve" | "Math ERROR"))
            {
                return;
            }
            resume = resume.or(self.resume);
        }
        if resume.is_some() {
            self.resume = resume;
            self.fault = None
        }
    }
    pub fn workflow(&mut self, solve: bool, values: &[Value], round: u8) {
        self.step = 0;
        self.disp = false;
        self.solution = None;
        self.resume = None;
        self.fault = None;
        self.committed = false;
        self.repeat = None;
        self.anchor = None;
        self.engineering = None;
        self.mix = false;
        let vars = match self.prompts(solve) {
            Ok(v) if v.len() == values.len() => v,
            Err(e) => return self.fail(e),
            _ => {
                return self.fail(Fault {
                    at: 0,
                    message: "Argument ERROR",
                });
            }
        };
        let old = self.registers.clone();
        for (c, v) in vars.iter().zip(values) {
            self.registers.0[REGISTERS.find(*c).unwrap()] = v.clone()
        }
        if solve {
            let (t, c) = self.equation();
            let idx = REGISTERS.find(c).unwrap();
            match newton(t, idx, &self.environment(false), self.ans.as_ref()) {
                Ok(Newton::Root(x, r)) => {
                    self.solution = Some((c, r));
                    self.registers.0[idx] = Value::Approx(x);
                    self.publish(
                        Ok(Output {
                            value: Value::Approx(x),
                            xy: None,
                        }),
                        false,
                    )
                }
                Ok(Newton::Continue(x)) if round < 7 => self.resume = Some(x),
                Ok(_) => self.fail(Fault {
                    at: 0,
                    message: "Can't Solve",
                }),
                Err(e) => self.fail(e),
            }
        } else {
            self.execute(false)
        }
        if self.committed {
            self.repeat = Some(solve)
        } else {
            self.registers = old
        }
    }
}
