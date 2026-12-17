use super::*;

pub fn base_text(v: &Value, radix: u32) -> Option<String> {
    let x = v.number();
    if x.fract() != 0. || !fits(x as i64, radix) {
        return None;
    }
    let n = x as i32;
    Some(match radix {
        2 => format!("{:016b}", n as u16),
        8 => format!("{:011o}", n as u32),
        16 => format!("{:08X}", n as u32),
        _ => n.to_string(),
    })
}
fn fits(n: i64, r: u32) -> bool {
    if r == 2 {
        i16::try_from(n).is_ok()
    } else {
        i32::try_from(n).is_ok()
    }
}
pub fn base_eval(t: &[Token], r: u32, ans: Option<&Value>) -> Result<Output, Fault> {
    if t.len() > 512 || !matches!(r, 2 | 8 | 10 | 16) {
        return Err(syntax(0));
    }
    let mut p = Base { t, r, i: 0, ans };
    let n = p.expr(0, 0)?;
    if p.i != t.len() {
        return Err(syntax(p.i));
    }
    Ok(Output {
        value: int(n),
        xy: None,
    })
}
struct Base<'a> {
    t: &'a [Token],
    r: u32,
    i: usize,
    ans: Option<&'a Value>,
}
impl Base<'_> {
    fn word(&self, s: &str) -> bool {
        s.chars().enumerate().all(
            |(j, c)| matches!(self.t.get(self.i+j),Some(Char(k)) if k.eq_ignore_ascii_case(&c)),
        )
    }
    fn take(&mut self, s: &str) -> bool {
        if self.word(s) {
            self.i += s.chars().count();
            true
        } else {
            false
        }
    }
    fn literal(&mut self, minus: bool) -> Result<i64, Fault> {
        let r = match self.t.get(self.i) {
            Some(Char('d')) => 10,
            Some(Char('h')) => 16,
            Some(Char('b')) => 2,
            Some(Char('o')) => 8,
            _ => 0,
        };
        let r = if r == 0 {
            self.r
        } else {
            self.i += 1;
            r
        };
        let at = self.i;
        let mut n = 0i64;
        while let Some(Char(c)) = self.t.get(self.i) {
            if self.word("and") {
                break;
            }
            let Some(d) = c.to_digit(r) else { break };
            n = n * i64::from(r) + i64::from(d);
            if n > u32::MAX as i64 || (r == 2 && n > 65535) {
                return Err(domain(at));
            }
            self.i += 1;
        }
        if self.i == at {
            return Err(syntax(at));
        }
        n = match r {
            2 => n as i16 as i64,
            10 => n,
            _ => n as i32 as i64,
        };
        if minus {
            n = -n
        }
        if !fits(n, r) {
            return Err(domain(at));
        }
        Ok(n)
    }
    fn expr(&mut self, min: u8, depth: u8) -> Result<i64, Fault> {
        let start = self.i;
        if depth > 48 {
            return Err(syntax(start));
        }
        let mut x = if self.word("not(") || self.word("neg(") || self.word("(") {
            let not = self.take("not");
            let neg = self.take("neg");
            self.i += 1;
            let n = self.expr(0, depth + 1)?;
            if !self.take(")") && self.i != self.t.len() {
                return Err(syntax(self.i));
            }
            if not {
                !n
            } else if neg {
                -n
            } else {
                n
            }
        } else if self.take("-") {
            if matches!(
                self.t.get(self.i),
                Some(Char('0'..='9' | 'd' | 'b' | 'o' | 'h' | 'A'..='F'))
            ) {
                self.literal(true)?
            } else {
                -self.expr(5, depth + 1)?
            }
        } else if self.take("+") {
            self.expr(5, depth + 1)?
        } else if matches!(self.t.get(self.i), Some(Ans | Literal(_))) || self.word("ans") {
            let v = match &self.t[self.i] {
                Literal(v) => Some(v),
                _ => self.ans,
            };
            self.i += if self.word("ans") { 3 } else { 1 };
            let n = v.map_or(0., Value::number);
            if n.fract() != 0. {
                return Err(domain(start));
            }
            n as i64
        } else {
            self.literal(false)?
        };
        if !fits(x, self.r) {
            return Err(domain(start));
        }
        while let Some((op, prec)) = [
            ("and", 2),
            ("or", 1),
            ("xor", 1),
            ("xnor", 1),
            ("+", 3),
            ("-", 3),
            ("*", 4),
            ("÷", 4),
        ]
        .into_iter()
        .find(|(s, p)| *p >= min && self.word(s))
        {
            self.take(op);
            let at = self.i;
            let y = self.expr(prec + 1, depth + 1)?;
            x = match op {
                "and" => x & y,
                "or" => x | y,
                "xor" => x ^ y,
                "xnor" => !(x ^ y),
                "+" => x + y,
                "-" => x - y,
                "*" => x * y,
                _ => x.checked_div(y).ok_or(domain(at))?,
            };
            if !fits(x, self.r) {
                return Err(domain(at));
            }
        }
        Ok(x)
    }
}
