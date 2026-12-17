use num_rational::BigRational;
use serde::{Deserialize, Serialize};
mod arrays;
mod base;
pub use arrays::*;
mod catalog;
mod complex;
pub use base::*;
mod numerical;
mod scientific;
pub use catalog::*;
pub use numerical::*;
pub use scientific::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Token {
    Call(String),
    Literal(Value),
    Char(char),
    Ans,
    Root,
    Fraction,
    Power,
    Next,
    End,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Complex(Box<(Value, Value)>),
    Surd(Vec<(u32, BigRational)>),
    Rational(BigRational),
    Approx(f64),
    Pi(BigRational),
}
#[derive(Clone, Debug)]
pub struct Fault {
    pub at: usize,
    pub message: &'static str,
}
use Token::*;
use Value::*;
use num_traits::{One, ToPrimitive, Zero};
type R = BigRational;
type Answer = Result<Value, Fault>;
fn domain(at: usize) -> Fault {
    Fault {
        at,
        message: "Math ERROR",
    }
}
fn syntax(at: usize) -> Fault {
    Fault {
        at,
        message: "Syntax ERROR",
    }
}
impl Value {
    pub fn number(&self) -> f64 {
        match self {
            Complex(_) => f64::NAN,
            Surd(terms) => terms
                .iter()
                .map(|(n, k)| (*n as f64).sqrt() * k.to_f64().unwrap_or(f64::NAN))
                .sum(),
            Rational(x) => x.to_f64().unwrap_or(f64::NAN),
            Pi(x) => x.to_f64().unwrap_or(f64::NAN) * std::f64::consts::PI,
            Approx(x) => *x,
        }
    }
    pub fn display(&self) -> (String, String) {
        if matches!(self, Complex(_)) {
            return self.complex_lines(false, 0, 0, false);
        }
        let x = self.number();
        let decimal = if x != 0. && !(1e-7..1e12).contains(&x.abs()) {
            format!("{x:.10e}")
        } else {
            format!("{x:.12}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        };
        match self {
            Surd(terms) => (surd_text(terms), format!("≈ {decimal}")),
            Rational(n) if n.is_integer() => (n.to_string(), String::new()),
            Rational(n) => {
                let exact = decimal.split_once('.').is_some_and(|(_, f)| {
                    !decimal.contains('e')
                        && (n * R::from_integer(10u64.pow(f.len() as u32).into())).is_integer()
                });
                (
                    n.to_string(),
                    if exact {
                        decimal
                    } else {
                        format!("≈ {decimal}")
                    },
                )
            }
            Pi(n) => {
                let k = match n.to_string().as_str() {
                    "1" => String::new(),
                    "-1" => "-".into(),
                    v => v.into(),
                };
                (format!("{k}π"), format!("≈ {decimal}"))
            }
            Approx(_) => (format!("≈ {decimal}"), String::new()),
            Complex(_) => unreachable!(),
        }
    }
    pub fn checked(self, at: usize) -> Answer {
        if let Complex(pair) = self {
            let (a, b) = *pair;
            return complex::pair(a, b, at);
        }
        if let Surd(t) = &self
            && (t.is_empty()
                || t.len() > 2
                || t.iter().any(|(r, k)| {
                    *r == 0 || *r > 1000000 || k.numer().bits() + k.denom().bits() > 256
                }))
        {
            return Err(domain(at));
        }
        let v = self.number();
        if !v.is_finite() || v.abs() >= 1e100 || (v != 0. && v.abs() < 1e-99) {
            return Err(domain(at));
        }
        match self {
            Pi(n) if n.is_zero() => Ok(Rational(n)),
            Rational(ref n) | Pi(ref n) if n.numer().bits() + n.denom().bits() > 2048 => {
                Err(domain(at))
            }
            _ => Ok(self),
        }
    }
    pub fn combine(self, op: char, rhs: Value, at: usize) -> Answer {
        if matches!(self, Complex(_)) || matches!(rhs, Complex(_)) {
            return complex::combine(self, op, rhs, at);
        }
        let (x, y) = (self.number(), rhs.number());
        if (op == '÷' && y == 0.) || (op == '^' && x == 0. && y <= 0.) {
            return Err(domain(at));
        }
        if (matches!(self, Surd(_)) || matches!(rhs, Surd(_)))
            && let Some(v) = surd_op(&self, op, &rhs)
        {
            return v.checked(at);
        }
        match (self, op, rhs) {
            (a, 'P' | 'C', b) => return choices(a.number(), b.number(), op == 'C', at),
            (Rational(a), '^', Rational(b)) if b == ratio(1, 2) => return radical(a, at),
            (_, '^', Rational(b)) if x < 0. && !b.is_integer() && b.denom() % 2 == 1.into() => {
                Approx(if b.numer() % 2 == 0.into() { 1. } else { -1. } * (-x).powf(y))
            }
            (Rational(a), '+', Rational(b)) => Rational(a + b),
            (Rational(a), '-', Rational(b)) => Rational(a - b),
            (Rational(a), '*', Rational(b)) => Rational(a * b),
            (Rational(a), '÷', Rational(b)) | (Pi(a), '÷', Pi(b)) => Rational(a / b),
            (Pi(a), '+', Pi(b)) => Pi(a + b),
            (Pi(a), '-', Pi(b)) => Pi(a - b),
            (Pi(a), '*', Rational(b)) | (Rational(a), '*', Pi(b)) => Pi(a * b),
            (Pi(a), '÷', Rational(b)) => Pi(a / b),
            (Rational(a), '^', Rational(b))
                if b.is_integer()
                    && y.abs() <= 128.
                    && (a.numer().bits() + a.denom().bits()) * (y.abs() as u64) <= 4096 =>
            {
                Rational(a.pow(y as i32))
            }
            (_, op, _) => Approx(match op {
                '+' => x + y,
                '-' => x - y,
                '*' => x * y,
                '÷' => x / y,
                _ => x.powf(y),
            }),
        }
        .checked(at)
    }
}
struct Parser<'a> {
    tokens: &'a [Token],
    i: usize,
    ans: Option<&'a Value>,
    env: &'a Environment<'a>,
    xy: Option<(Value, Value)>,
}
impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.i)
    }
    fn expect(&mut self, t: Token) -> Result<(), Fault> {
        if self.peek() != Some(&t) {
            return Err(syntax(self.i));
        }
        self.i += 1;
        Ok(())
    }
    fn expr(&mut self, min: u8, depth: u8) -> Answer {
        if depth > 48 {
            return Err(syntax(self.i));
        }
        let start = self.i;
        let token = self.peek().cloned().ok_or(syntax(start))?;
        self.i += 1;
        let mut left = match token {
            Char('0'..='9' | '.') => {
                let mut digits = String::new();
                let mut point = None;
                self.i = start;
                while let Some(Char(c @ ('0'..='9' | '.'))) = self.peek() {
                    if *c == '.' {
                        if point.replace(digits.len()).is_some() {
                            return Err(syntax(self.i));
                        }
                    } else {
                        digits.push(*c)
                    }
                    self.i += 1;
                }
                let scale = digits.len() - point.unwrap_or(digits.len());
                let n = digits.parse().map_err(|_| syntax(start))?;
                Rational(R::new(
                    n,
                    R::from_integer(10.into()).pow(scale as i32).to_integer(),
                ))
                .checked(start)?
            }
            Literal(v) => v.checked(start)?,
            Char('i') if self.env.complex => complex::pair(int(0), int(1), start)?,
            Char('e') => Approx(std::f64::consts::E),
            Char(c) if REGISTERS.contains(c) => self
                .env
                .registers
                .get(REGISTERS.find(c).unwrap())
                .cloned()
                .unwrap_or(int(0)),
            Call(name) if numerical_name(&name) && self.env.complex => return Err(syntax(start)),
            Call(name) if numerical_name(&name) => self.numerical(&name)?,
            Call(name) => {
                let a = self.expr(0, depth + 1)?;
                let mut args = vec![a];
                while matches!(self.peek(), Some(Next | Char(','))) && args.len() < 3 {
                    self.i += 1;
                    args.push(self.expr(0, depth + 1)?);
                }
                self.expect(End)?;
                self.function(&name, args, start + 1)?
            }
            Char('⚄') if !self.env.preview => Rational(ratio(random(1000), 1000)),
            Char('π') => Pi(R::one()),
            Ans => self.ans.cloned().unwrap_or(Rational(R::zero())),
            Char('(') => {
                let x = self.expr(0, depth + 1)?;
                if !matches!(self.peek(), None | Some(Next | End)) {
                    self.expect(Char(')'))?;
                }
                x
            }
            Char('-') => Rational(-R::one()).combine('*', self.expr(4, depth + 1)?, start)?,
            Char('+') => self.expr(4, depth + 1)?,
            Root => {
                let a = self.expr(0, depth + 1)?;
                self.expect(End)?;
                if matches!(a, Complex(_)) {
                    return Err(domain(start + 1));
                }
                if a.number() < 0. {
                    return Err(domain(start + 1));
                }
                if let Rational(n) = a {
                    radical(n, start + 1)?
                } else {
                    Approx(a.number().sqrt())
                }
            }
            Fraction => {
                let a = self.expr(0, depth + 1)?;
                self.expect(Next)?;
                let at = self.i;
                let b = self.expr(0, depth + 1)?;
                self.expect(End)?;
                a.combine('÷', b, at)?
            }
            _ => return Err(syntax(start)),
        };
        if !self.env.complex && matches!(left, Complex(_)) {
            return Err(domain(start));
        }
        loop {
            if let Some(Char(c @ ('!' | '%' | '°' | 'ᵈ' | 'ʳ' | 'ᵍ'))) = self.peek().cloned()
            {
                let at = self.i;
                self.i += 1;
                left = match c {
                    '!' => choices(left.number(), left.number(), false, at)?,
                    '%' => left.combine('÷', int(100), at)?,
                    '°' => {
                        for scale in [60, 3600] {
                            if !matches!(self.peek(), Some(Char('0'..='9' | '.'))) {
                                break;
                            }
                            let mut end = self.i;
                            while matches!(self.tokens.get(end), Some(Char('0'..='9' | '.'))) {
                                end += 1
                            }
                            if self.tokens.get(end) != Some(&Char('°')) {
                                break;
                            }
                            let v = evaluate(&self.tokens[self.i..end], None)?;
                            self.i = end + 1;
                            left = left.combine('+', v.combine('÷', int(scale), at)?, at)?;
                        }
                        left
                    }
                    _ => angle_convert(left, c, self.env.angle, at)?,
                };
                continue;
            }
            let (op, priority, implicit) = match self.peek() {
                Some(Char(c @ ('+' | '-'))) => (*c, 1, false),
                Some(Char(c @ ('*' | '÷'))) => (*c, 2, false),
                Some(Char('ⓒ')) => ('C', 3, false),
                Some(Char('ⓟ')) => ('P', 3, false),
                Some(Char('∠')) if self.env.complex => ('∠', 4, false),
                Some(Char('i')) if self.env.complex => ('*', 5, true),
                Some(Power) => ('^', 6, false),
                Some(
                    Ans
                    | Root
                    | Fraction
                    | Literal(_)
                    | Call(_)
                    | Char('π' | '⚄' | 'A'..='F' | 'X' | 'Y' | 'M' | 'e' | '(' | '0'..='9' | '.'),
                ) => ('*', 5, true),
                _ => break,
            };
            if priority < min {
                break;
            }
            if !implicit {
                self.i += 1
            }
            let at = self.i;
            let right = if op == '^' {
                let v = self.expr(0, depth + 1)?;
                self.expect(End)?;
                v
            } else {
                self.expr(priority + 1, depth + 1)?
            };
            left = if op == '∠' {
                complex::polar(left, right, self.env.angle, at)?
            } else {
                left.combine(op, right, at)?
            };
        }
        Ok(left)
    }
}
pub fn evaluate(tokens: &[Token], ans: Option<&Value>) -> Answer {
    calculate(tokens, ans, &Environment::default()).map(|out| out.value)
}
pub fn calculate(
    tokens: &[Token],
    ans: Option<&Value>,
    env: &Environment,
) -> Result<Output, Fault> {
    if tokens.len() > 512 {
        return Err(syntax(512));
    }
    let mut p = Parser {
        tokens,
        i: 0,
        ans,
        env,
        xy: None,
    };
    let value = p.expr(0, 0)?;
    if p.peek().is_some() {
        Err(syntax(p.i))
    } else {
        Ok(Output {
            value: value.checked(0)?,
            xy: p.xy,
        })
    }
}
