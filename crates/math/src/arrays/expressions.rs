use super::*;

// Linear editor grammar. The coefficient basis is 1, X, X², X³, Y, Z.
#[derive(Clone)]
enum Term {
    Scalar(Value),
    Poly(Vec<Value>),
    Array(Table),
}
use Term::*;
impl Term {
    fn coefficients(self) -> Checked<Vec<Value>> {
        match self {
            Poly(v) => Ok(v),
            Scalar(x) => {
                let mut v = vec![int(0); 6];
                v[0] = x;
                Ok(v)
            }
            _ => Err(syntax(0)),
        }
    }
    fn binary(self, c: char, b: Self, vector: bool) -> Checked<Self> {
        match (self, b) {
            (Scalar(x), Scalar(y)) if c != '·' => Ok(Scalar(op(&x, c, &y)?)),
            (Array(a), Array(b)) if c == '*' && !vector => Ok(Array(product(&a, &b)?)),
            (Array(mut a), Array(b)) => {
                if a.len() != b.len() || a[0].len() != b[0].len() {
                    return Err(dim(0));
                }
                match c {
                    '·' if vector => Ok(Scalar(dot(&a[0], &b[0])?)),
                    '*' if vector => Ok(Array(cross(&a[0], &b[0])?)),
                    '+' | '-' => {
                        for (x, y) in a.iter_mut().flatten().zip(b.iter().flatten()) {
                            *x = op(x, c, y)?
                        }
                        Ok(Array(a))
                    }
                    _ => Err(dim(0)),
                }
            }
            (Array(a), Scalar(x)) | (Scalar(x), Array(a)) if c == '*' => {
                Ok(Array(map(&a, |v| op(v, '*', &x))?))
            }
            (Array(_), _) | (_, Array(_)) => Err(dim(0)),
            (a, Scalar(n)) if c == '^' && [1., 2., 3.].contains(&n.number()) => {
                let mut r = a.clone();
                for _ in 1..n.number() as usize {
                    r = r.binary('*', a.clone(), false)?
                }
                Ok(r)
            }
            (a, b) => {
                let (a, b) = (a.coefficients()?, b.coefficients()?);
                let mut v = vec![int(0); 6];
                match c {
                    '+' | '-' => {
                        for i in 0..6 {
                            v[i] = op(&a[i], c, &b[i])?
                        }
                    }
                    '÷' if b[1..].iter().all(|x| x.number() == 0.) => {
                        for i in 0..6 {
                            v[i] = op(&a[i], c, &b[0])?
                        }
                    }
                    '*' => {
                        for (i, x) in a.iter().enumerate() {
                            for (j, y) in b.iter().enumerate() {
                                if x.number() == 0. || y.number() == 0. {
                                    continue;
                                }
                                if i * j != 0 && i + j > 3 {
                                    return Err(syntax(0));
                                }
                                v[i + j] = op(&v[i + j], '+', &op(x, '*', y)?)?
                            }
                        }
                    }
                    _ => return Err(syntax(0)),
                }
                Ok(Poly(v))
            }
        }
    }
}
struct Reader<'a> {
    model: u8,
    s: Vec<char>,
    i: usize,
    mode: u8,
    data: &'a [Table],
    env: Environment<'a>,
    ans: Option<&'a Value>,
}
impl Reader<'_> {
    fn peek(&self) -> char {
        self.s.get(self.i).copied().unwrap_or('\0')
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == c {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn spaces(&mut self) {
        while self.peek() == ' ' {
            self.i += 1
        }
    }
    fn starts(&self, w: &str) -> bool {
        self.s[self.i..].iter().copied().take(w.len()).eq(w.chars())
    }
    fn expr(&mut self, min: u8, depth: u8) -> Checked<Term> {
        self.spaces();
        let at = self.i;
        if depth > 32 {
            return Err(syntax(at));
        }
        let mut a = match self.peek() {
            '+' | '-' => {
                let minus = self.peek() == '-';
                self.i += 1;
                let a = self.expr(4, depth + 1)?;
                if minus {
                    a.binary('*', Scalar(int(-1)), false)?
                } else {
                    a
                }
            }
            '(' => {
                self.i += 1;
                let a = self.expr(0, depth + 1)?;
                if !self.eat(')') && self.i != self.s.len() {
                    return Err(syntax(self.i));
                }
                a
            }
            '0'..='9' | '.' => {
                while matches!(self.peek(), '0'..='9' | '.') {
                    self.i += 1
                }
                let mut x = evaluate(
                    &self.s[at..self.i]
                        .iter()
                        .copied()
                        .map(Char)
                        .collect::<Vec<_>>(),
                    None,
                )
                .map_err(|mut e| {
                    e.at += at;
                    e
                })?;
                if self.peek() == 'e'
                    && self
                        .s
                        .get(self.i + 1)
                        .is_some_and(|c| matches!(c, '+' | '-' | '0'..='9'))
                {
                    self.i += 1;
                    let start = self.i;
                    if matches!(self.peek(), '+' | '-') {
                        self.i += 1
                    }
                    while self.peek().is_ascii_digit() {
                        self.i += 1
                    }
                    let n = self.s[start..self.i]
                        .iter()
                        .collect::<String>()
                        .parse::<i64>()
                        .map_err(|_| syntax(start))?;
                    x = op(&x, '*', &op(&int(10), '^', &int(n))?)?
                }
                Scalar(x)
            }
            'x' | 'y' | 'z' if self.mode == 5 => {
                let mut v = vec![int(0); 6];
                v[match self.peek() {
                    'x' => 1,
                    'y' => 4,
                    _ => 5,
                }] = int(1);
                self.i += 1;
                Poly(v)
            }
            'π' => {
                self.i += 1;
                Scalar(Pi(R::one()))
            }
            '√' => {
                self.i += 1;
                let Scalar(x) = self.expr(6, depth + 1)? else {
                    return Err(syntax(at));
                };
                Scalar(sqrt(&x)?)
            }
            _ => self.name(depth)?,
        };
        loop {
            self.spaces();
            let pos = self.i;
            if matches!(self.peek(), '²' | '³' | '⁻') {
                let n = match self.peek() {
                    '²' => 2,
                    '³' => 3,
                    _ => -1,
                };
                self.i += 1;
                if n < 0 && !self.eat('¹') {
                    return Err(syntax(pos));
                }
                a = match a {
                    Array(t) if self.mode == 6 => Array(match n {
                        -1 => inverse(t)?,
                        2 => product(&t, &t)?,
                        _ => product(&product(&t, &t)?, &t)?,
                    }),
                    x => x.binary('^', Scalar(int(n)), false)?,
                };
                continue;
            }
            let (c, p, len) = match self.peek() {
                c @ ('+' | '-') => (c, 1, 1),
                c @ ('*' | '÷' | '·') => (c, 2, 1),
                '^' => ('^', 6, 1),
                'd' if self.starts("dot") => ('·', 2, 3),
                'a'..='z' | 'π' | '√' | '(' => ('*', 5, 0),
                _ => break,
            };
            if p < min {
                break;
            }
            self.i += len;
            let b = self.expr(p + 1, depth + 1)?;
            a = a.binary(c, b, self.mode == 8).map_err(|mut e| {
                e.at = pos;
                e
            })?;
        }
        Ok(a)
    }
    fn name(&mut self, depth: u8) -> Checked<Term> {
        let at = self.i;
        if matches!(self.mode, 6 | 8) {
            let prefix = if self.mode == 6 { "mat" } else { "vct" };
            if self.starts(prefix) {
                self.i += 3;
                let i = if self.starts("ans") {
                    self.i += 3;
                    3
                } else {
                    let c = self.peek();
                    if !matches!(c, 'a'..='c') {
                        return Err(syntax(self.i));
                    }
                    self.i += 1;
                    (c as u8 - b'a') as usize
                };
                let t = self
                    .data
                    .get(i)
                    .filter(|t| {
                        !t.is_empty()
                            && t.len() <= 3
                            && (1..=3).contains(&t[0].len())
                            && t.iter().all(|r| r.len() == t[0].len())
                            && (self.mode != 8 || (t.len() == 1 && t[0].len() >= 2))
                    })
                    .ok_or(dim(at))?;
                return Ok(Array(t.clone()));
            }
        }
        while self.peek().is_ascii_alphabetic() {
            self.i += 1
        }
        if self.mode == 3
            && (self.s[at..self.i].starts_with(&['s', 'u', 'm'])
                || self.s[at..self.i] == ['x', 'h', 'a', 't'])
        {
            while self.peek().is_ascii_alphanumeric() {
                self.i += 1
            }
        }
        let word = self.s[at..self.i].iter().collect::<String>();
        if self.mode == 3 && stats::known(&word) {
            let arg = if self.eat('(') {
                let Scalar(x) = self.expr(0, depth + 1)? else {
                    return Err(syntax(at));
                };
                if !self.eat(')') && self.i != self.s.len() {
                    return Err(syntax(self.i));
                }
                Some(x.number())
            } else {
                None
            };
            return stats::compute(&self.data[0], self.model, &word, arg)
                .map(Scalar)
                .map_err(|mut e| {
                    e.at = at;
                    e
                });
        }
        let scalar = match word.as_str() {
            "pi" => Some(Pi(R::one())),
            "e" => Some(Approx(std::f64::consts::E)),
            "ans" => Some(self.ans.cloned().unwrap_or(int(0))),
            _ if word.len() == 1 => REGISTERS
                .find(&word.to_uppercase())
                .and_then(|i| self.env.registers.get(i))
                .cloned(),
            _ => None,
        };
        if let Some(x) = scalar {
            if !x.number().is_finite() {
                return Err(domain(at));
            }
            return Ok(Scalar(x));
        }
        if word.is_empty() || !self.eat('(') {
            return Err(syntax(at));
        }
        let x = self.expr(0, depth + 1)?;
        let y = if self.eat(',') {
            Some(self.expr(0, depth + 1)?)
        } else {
            None
        };
        if !self.eat(')') && self.i != self.s.len() {
            return Err(syntax(self.i));
        }
        let w = word.as_str();
        match (w, x, y) {
            ("det", Array(t), None) if self.mode == 6 && t.len() == t[0].len() => {
                Ok(Scalar(reduce(t, true)?.0))
            }
            ("trn" | "transpose", Array(t), None) if self.mode == 6 => Ok(Array(transpose(&t))),
            ("inv", Array(t), None) if self.mode == 6 => Ok(Array(inverse(t)?)),
            ("abs", Array(t), None) if self.mode == 8 => Ok(Scalar(sqrt(&dot(&t[0], &t[0])?)?)),
            ("abs", Array(t), None) => Ok(Array(map(&t, |x| {
                if x.number() < 0. {
                    neg(x)
                } else {
                    Ok(x.clone())
                }
            })?)),
            ("dot" | "cross", a, Some(b)) if self.mode == 8 => {
                a.binary(if w == "dot" { '·' } else { '*' }, b, true)
            }
            ("sqrt", Scalar(x), None) => Ok(Scalar(sqrt(&x)?)),
            (_, Scalar(x), None) if !numerical_name(w) && !matches!(w, "pol" | "rec" | "rand") => {
                Ok(Scalar(
                    calculate(&[Call(word), Literal(x), End], None, &self.env)?.value,
                ))
            }
            (_, Array(_), _) => Err(dim(at)),
            _ => Err(syntax(at)),
        }
    }
}
pub enum SheetResult {
    Coefficients(Table),
    Data(Table),
    Number(Value),
}
pub fn sheet_eval(
    text: &str,
    mode: u8,
    data: &[Table],
    env: Environment<'_>,
    ans: Option<&Value>,
) -> Checked<SheetResult> {
    eval_model(text, mode, data, env, ans, 1)
}
pub fn eval_model(
    text: &str,
    mode: u8,
    data: &[Table],
    env: Environment<'_>,
    ans: Option<&Value>,
    model: u8,
) -> Checked<SheetResult> {
    if mode == 3 && (data.is_empty() || !(1..=8).contains(&model)) {
        return Err(dim(0));
    }
    if text.len() > 2048 || text.chars().count() > 512 {
        return Err(syntax(512));
    }
    let mut r = Reader {
        model,
        s: text
            .chars()
            .map(|c| match c {
                '−' => '-',
                '×' => '*',
                '/' => '÷',
                '∙' | '•' => '·',
                '\n' => ';',
                _ => c.to_ascii_lowercase(),
            })
            .collect(),
        i: 0,
        mode,
        data,
        env,
        ans,
    };
    if mode != 5 {
        let a = r.expr(0, 0)?;
        if r.i != r.s.len() {
            return Err(syntax(r.i));
        }
        return match a {
            Scalar(x) => Ok(SheetResult::Number(x)),
            Array(t) => Ok(SheetResult::Data(t)),
            _ => Err(syntax(0)),
        };
    }
    let n = 1 + r.s.iter().filter(|&&c| c == ';').count();
    if n > 3 {
        return Err(dim(0));
    }
    let mut rows = vec![];
    for line in 0..n {
        let start = r.i;
        let mut a = r.expr(0, 0)?;
        if r.eat('=') {
            a = a.binary('-', r.expr(0, 0)?, false)?
        } else if n > 1 {
            return Err(syntax(r.i));
        }
        let v = a.coefficients()?;
        let mut row = vec![];
        if n == 1 {
            if v[4].number() != 0.
                || v[5].number() != 0.
                || v[2].number() == 0. && v[3].number() == 0.
            {
                return Err(syntax(start));
            }
            if v[3].number() != 0. {
                row.push(v[3].clone())
            }
            row.extend(v[..3].iter().rev().cloned())
        } else {
            if v[2].number() != 0. || v[3].number() != 0. || n == 2 && v[5].number() != 0. {
                return Err(syntax(start));
            }
            row.extend([v[1].clone(), v[4].clone()]);
            if n == 3 {
                row.push(v[5].clone())
            }
            row.push(neg(&v[0])?)
        }
        rows.push(row);
        if line + 1 < n && !r.eat(';') {
            return Err(syntax(r.i));
        }
    }
    if r.i != r.s.len() {
        return Err(syntax(r.i));
    }
    Ok(SheetResult::Coefficients(rows))
}
