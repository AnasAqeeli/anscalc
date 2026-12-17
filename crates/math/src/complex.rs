use super::*;

// Retain exact components, and collapse real results to the scalar representation.
pub(super) fn pair(a: Value, b: Value, at: usize) -> Answer {
    if matches!(a, Complex(_)) || matches!(b, Complex(_)) {
        return Err(domain(at));
    }
    let a = a.checked(at)?;
    let b = b.checked(at)?;
    Ok(if b.number() == 0. {
        a
    } else {
        Complex(Box::new((a, b)))
    })
}
fn parts(v: Value) -> (Value, Value) {
    match v {
        Complex(z) => *z,
        _ => (v, int(0)),
    }
}
fn norm(a: &Value, b: &Value, at: usize) -> Answer {
    a.clone()
        .combine('*', a.clone(), at)?
        .combine('+', b.clone().combine('*', b.clone(), at)?, at)
}
pub(super) fn combine(x: Value, op: char, y: Value, at: usize) -> Answer {
    if op == '^' {
        return match y.number() {
            -1. => int(1).combine('÷', x, at),
            2. => x.clone().combine('*', x, at),
            3. => x.clone().combine('*', x.clone(), at)?.combine('*', x, at),
            _ => Err(domain(at)),
        };
    }
    let (a, b) = parts(x);
    let (c, d) = parts(y);
    let mul = |x: &Value, y: &Value| x.clone().combine('*', y.clone(), at);
    match op {
        '+' | '-' => pair(a.combine(op, c, at)?, b.combine(op, d, at)?, at),
        '*' => pair(
            mul(&a, &c)?.combine('-', mul(&b, &d)?, at)?,
            mul(&a, &d)?.combine('+', mul(&b, &c)?, at)?,
            at,
        ),
        '÷' => {
            let n = norm(&c, &d, at)?;
            pair(
                mul(&a, &c)?
                    .combine('+', mul(&b, &d)?, at)?
                    .combine('÷', n.clone(), at)?,
                mul(&b, &c)?
                    .combine('-', mul(&a, &d)?, at)?
                    .combine('÷', n, at)?,
                at,
            )
        }
        _ => Err(domain(at)),
    }
}
pub(super) fn polar(r: Value, t: Value, angle: u8, at: usize) -> Answer {
    if !r.number().is_finite() || !t.number().is_finite() {
        return Err(domain(at));
    }
    pair(
        r.clone().combine('*', trig("cos", &t, angle, at)?, at)?,
        r.combine('*', trig("sin", &t, angle, at)?, at)?,
        at,
    )
}
pub(super) fn function(name: &str, v: &Value, angle: u8, at: usize) -> Answer {
    let (a, b) = parts(v.clone());
    let (x, y) = (a.number(), b.number());
    match name {
        "abs" => norm(&a, &b, at)
            .and_then(|n| n.combine('^', Rational(ratio(1, 2)), at))
            .or_else(|_| Approx(x.hypot(y)).checked(at)),
        "conjg" => pair(a, b.combine('*', int(-1), at)?, at),
        _ if x == 0. && y == 0. => Err(domain(at)),
        _ => {
            let t = if y == 0. && x < 0. {
                std::f64::consts::PI
            } else {
                y.atan2(x)
            };
            let turns = t / std::f64::consts::PI;
            let k = turns * 12.;
            if k.fract() == 0. && !matches!(a, Approx(_)) && !matches!(b, Approx(_)) {
                let f = ratio(k as i64, 12);
                Ok(match angle {
                    1 => Pi(f),
                    2 => Rational(f * ratio(200, 1)),
                    _ => Rational(f * ratio(180, 1)),
                })
            } else {
                Approx(match angle {
                    1 => t,
                    2 => turns * 200.,
                    _ => turns * 180.,
                })
                .checked(at)
            }
        }
    }
}
impl Value {
    pub fn complex_lines(&self, polar: bool, angle: u8, p: u8, line: bool) -> (String, String) {
        let (a, b) = if polar {
            (
                function("abs", self, angle, 0).unwrap_or(int(0)),
                function("arg", self, angle, 0).unwrap_or(int(0)),
            )
        } else {
            parts(self.clone())
        };
        let join = |decimal_form: bool| {
            let fmt = |v: &Value| {
                let (x, y) = v.formatted(p, false);
                if decimal_form && !y.is_empty() { y } else { x }
            };
            let mut x = fmt(&a);
            let mut y = fmt(&b);
            let approx = x.starts_with('≈') || y.starts_with('≈');
            x = x.trim_start_matches("≈ ").into();
            y = y.trim_start_matches("≈ ").into();
            if polar {
                y.insert(0, '∠')
            } else {
                if a.number() == 0. && b.number() != 0. {
                    x.clear()
                }
                y = match y.as_str() {
                    "1" => "i".into(),
                    "-1" => "-i".into(),
                    "0" if !line => String::new(),
                    _ => format!("{y}i"),
                };
                if !line && !x.is_empty() && !y.is_empty() && !y.starts_with('-') {
                    y.insert(0, '+')
                }
            }
            if approx {
                x.insert_str(0, "≈ ")
            }
            if line {
                if x.is_empty() {
                    x.push('0')
                }
                (x, y)
            } else {
                (x + &y, String::new())
            }
        };
        if line {
            return join(true);
        }
        let x = join(false).0;
        let y = join(true).0;
        let same = x == y;
        (x, if same { String::new() } else { y })
    }
}
