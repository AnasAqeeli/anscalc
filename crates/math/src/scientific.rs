use super::*;
use num_traits::Signed;
use std::f64::consts::PI;
pub const REGISTERS: &str = "ABCDEFXYM";
#[derive(Default, Copy, Clone)]
pub struct Environment<'a> {
    pub complex: bool,
    pub cancel: Option<&'a std::sync::atomic::AtomicBool>,
    pub linear: bool,
    pub angle: u8,
    pub precision: u8,
    pub registers: &'a [Value],
    pub preview: bool,
}
pub struct Output {
    pub value: Value,
    pub xy: Option<(Value, Value)>,
}
pub fn int(n: i64) -> Value {
    Rational(R::from_integer(n.into()))
}
pub(super) fn ratio(n: i64, d: i64) -> R {
    R::new(n.into(), d.into())
}
pub(super) fn random(count: i64) -> i64 {
    use std::hash::{BuildHasher, RandomState};
    (RandomState::new().hash_one(count) % count as u64) as i64
}
pub(super) fn choices(n: f64, r: f64, comb: bool, at: usize) -> Answer {
    if n.fract() != 0. || r.fract() != 0. || n < r || r < 0. || r > 1000. || n >= 1e10 {
        return Err(domain(at));
    }
    let mut k = R::one();
    for i in 0..r as i64 {
        k *= ratio(n as i64 - i, if comb { i + 1 } else { 1 });
        if k.numer().bits() > 333 {
            return Err(domain(at));
        }
    }
    Rational(k).checked(at)
}
pub(super) fn surd_text(t: &[(u32, R)]) -> String {
    let mut text = String::new();
    for (r, k) in t {
        if !text.is_empty() && k.is_positive() {
            text.push('+')
        }
        if *r == 1 {
            text.push_str(&k.to_string());
            continue;
        }
        if k.numer().abs() != 1.into() {
            text.push_str(&k.numer().to_string())
        } else if k.is_negative() {
            text.push('-')
        }
        text.push_str(&format!("√{r}"));
        if !k.is_integer() {
            text.push_str(&format!("/{}", k.denom()))
        }
    }
    text
}
fn simplify(mut n: u32, mut k: R) -> (u32, R) {
    let mut d = 2;
    while n > 0 && d * d <= n {
        if n.is_multiple_of(d * d) {
            n /= d * d;
            k *= R::from_integer(d.into())
        } else {
            d += 1
        }
    }
    (n, k)
}
pub(super) fn radical(n: R, at: usize) -> Answer {
    if n.is_negative() {
        return Err(domain(at));
    }
    let root = R::new(n.numer().sqrt(), n.denom().sqrt());
    if &root * &root == n {
        return Ok(Rational(root));
    }
    if let Some(m) = (n.numer() * n.denom()).to_u32().filter(|v| *v <= 1_000_000) {
        return Ok(Surd(vec![simplify(m, R::new(1.into(), n.denom().clone()))]));
    }
    Approx(Rational(n).number().sqrt()).checked(at)
}
pub(super) fn surd_op(a: &Value, op: char, b: &Value) -> Option<Value> {
    let terms = |v: &Value| match v {
        Rational(n) => Some(vec![(1, n.clone())]),
        Surd(t) => Some(t.clone()),
        _ => None,
    };
    if op == '^' && *b == int(2) {
        return surd_op(a, '*', a);
    }
    let (mut t, u) = (terms(a)?, terms(b)?);
    match op {
        '+' | '-' => {
            for (n, k) in u {
                t.push((n, if op == '-' { -k } else { k }))
            }
        }
        '*' | '÷' if op == '*' || u.len() == 1 => {
            let old = std::mem::take(&mut t);
            for (n, k) in old {
                for (m, j) in &u {
                    let product = n.checked_mul(*m)?;
                    if product > 1_000_000 {
                        return None;
                    }
                    t.push(simplify(
                        product,
                        if op == '*' {
                            &k * j
                        } else {
                            &k / j / ratio(*m as i64, 1)
                        },
                    ))
                }
            }
        }
        _ => return None,
    }
    let mut map = std::collections::BTreeMap::new();
    for (r, k) in t {
        *map.entry(r).or_insert_with(R::zero) += k
    }
    let t: Vec<_> = map.into_iter().filter(|(_, k)| !k.is_zero()).collect();
    match &t[..] {
        [] => Some(int(0)),
        [(1, k)] => Some(Rational(k.clone())),
        _ if t.len() <= 2 => Some(Surd(t)),
        _ => None,
    }
}
fn half_turn(angle: u8) -> Value {
    match angle {
        1 => Pi(R::one()),
        2 => int(200),
        _ => int(180),
    }
}
pub(super) fn angle_convert(v: Value, c: char, to: u8, at: usize) -> Answer {
    v.combine(
        '÷',
        half_turn(match c {
            'ʳ' => 1,
            'ᵍ' => 2,
            _ => 0,
        }),
        at,
    )?
    .combine('*', half_turn(to), at)
}
// Precision codes: Norm 1/2, Fix 0..9, Sci 0..9.
pub fn decimal(x: f64, p: u8) -> String {
    if (2..12).contains(&p) {
        return format!("{:.*}", (p - 2) as usize, x);
    }
    let sci = p >= 12;
    let digits = if p > 12 { (p - 12).min(9) as usize } else { 10 };
    let scientific = format!("{:.*e}", digits - 1, x);
    let Some((mantissa, exp)) = scientific.split_once('e') else {
        return scientific;
    };
    let exp = exp.parse::<i32>().unwrap_or_default();
    if sci {
        return scientific;
    }
    if !(if p == 1 { -9 } else { -2 }..10).contains(&exp) {
        return format!(
            "{}e{exp}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        );
    }
    let digits = (9 - exp) as usize;
    if digits == 0 {
        return format!("{x:.0}");
    }
    format!("{x:.digits$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}
impl Value {
    pub fn formatted(&self, p: u8, mixed: bool) -> (String, String) {
        if matches!(self, Complex(_)) {
            return self.complex_lines(false, 0, p, false);
        }
        let dec = decimal(self.number(), p);
        let mut exact = self.display().0;
        let mut rounded = true;
        match self {
            Rational(k) => {
                if k.is_integer() && p < 2 && !dec.contains('e') {
                    return (exact, String::new());
                }
                let places = dec.split_once('.').map_or(0, |(_, d)| d.len());
                rounded = dec.contains('e') || !(k * ratio(10, 1).pow(places as i32)).is_integer();
                if mixed && !k.is_integer() && k.abs() > R::one() {
                    exact = format!(
                        "{} {}/{}",
                        k.to_integer(),
                        k.numer().abs() % k.denom(),
                        k.denom()
                    )
                }
                if k.is_integer() || exact.trim_start_matches('-').len() > 10 {
                    exact.clear()
                }
            }
            Approx(_) => exact.clear(),
            Pi(_) if exact.len() > 12 => exact.clear(),
            _ => (),
        }
        let d = if rounded { format!("≈ {dec}") } else { dec };
        if exact.is_empty() {
            (d, String::new())
        } else {
            (exact, d)
        }
    }
    pub fn reusable(&self) -> String {
        match self {
            Complex(z) => format!("(({})+({})i)", z.0.reusable(), z.1.reusable()),
            Rational(k) => k.to_string().replace('/', "÷"),
            Pi(k) => format!("({}÷{})π", k.numer(), k.denom()),
            Approx(x) => x.to_string(),
            Surd(t) => t
                .iter()
                .map(|(n, k)| format!("({}÷{})sqrt({n})", k.numer(), k.denom()))
                .collect::<Vec<_>>()
                .join("+"),
        }
    }
}
pub(super) fn trig(name: &str, a: &Value, angle: u8, at: usize) -> Answer {
    let half = half_turn(angle);
    let x = a.number() / half.number();
    if x.abs() >= 1e10 / 180. {
        return Err(domain(at));
    }
    let units = x * 12.;
    if (units - units.round()).abs() < 1e-12 && units.round() as i64 % 2 == 0
        || (units - units.round()).abs() < 1e-12 && units.round() as i64 % 3 == 0
    {
        let sine = |i: i64| {
            let i = i.rem_euclid(24);
            let sign = if i > 12 { -1 } else { 1 };
            match (i % 12).min(12 - i % 12) {
                0 => int(0),
                2 => Rational(ratio(sign, 2)),
                3 => Surd(vec![(2, ratio(sign, 2))]),
                4 => Surd(vec![(3, ratio(sign, 2))]),
                _ => int(sign),
            }
        };
        let i = units.round() as i64;
        return match name {
            "sin" => Ok(sine(i)),
            "cos" => Ok(sine(i + 6)),
            _ => sine(i).combine('÷', sine(i + 6), at),
        };
    }
    let r = x * PI;
    Approx(match name {
        "sin" => r.sin(),
        "cos" => r.cos(),
        _ => r.tan(),
    })
    .checked(at)
}
impl Parser<'_> {
    pub(super) fn function(&mut self, name: &str, args: Vec<Value>, at: usize) -> Answer {
        if self.env.complex && args.len() == 1 && matches!(name, "arg" | "conjg" | "abs") {
            return complex::function(name, &args[0], self.env.angle, at);
        }
        if args.iter().any(|a| matches!(a, Complex(_))) {
            return Err(domain(at));
        }
        if matches!(name, "const" | "conv") {
            return catalog::lookup(name, &args, at);
        }
        let a = &args[0];
        let x = a.number();
        let angle = self.env.angle;
        let bad = || Fault {
            at,
            message: "Argument ERROR",
        };
        if args.len() > 1 {
            let b = &args[1];
            let y = b.number();
            if args.len() == 3 {
                return if name == "mixed" {
                    let part = b.clone().combine('÷', args[2].clone(), at)?;
                    a.clone().combine(if x < 0. { '-' } else { '+' }, part, at)
                } else {
                    Err(bad())
                };
            }
            return match name {
                "log" if x > 0. && x != 1. && y > 0. => {
                    let z = y.log(x);
                    if z.abs() <= 128.
                        && a.clone()
                            .combine('^', int(z.round() as i64), at)
                            .as_ref()
                            .ok()
                            == Some(b)
                    {
                        Ok(int(z.round() as i64))
                    } else {
                        Approx(z).checked(at)
                    }
                }
                "log" => Err(domain(at)),
                "root" => {
                    if x == 0. || y < 0. && x.abs() % 2. != 1. {
                        return Err(domain(at));
                    }
                    let z = y.signum() * y.abs().powf(1. / x);
                    if z.abs() < 1e15
                        && int(z.round() as i64)
                            .combine('^', a.clone(), at)
                            .as_ref()
                            .ok()
                            == Some(b)
                    {
                        Ok(int(z.round() as i64))
                    } else {
                        b.clone()
                            .combine('^', int(1).combine('÷', a.clone(), at)?, at)
                    }
                }
                "ranint"
                    if !self.env.preview
                        && x.fract() == 0.
                        && y.fract() == 0.
                        && x <= y
                        && x.abs() < 1e10
                        && y.abs() < 1e10
                        && y - x < 1e10 =>
                {
                    Ok(int(x as i64 + random((y - x) as i64 + 1)))
                }
                "pol" | "rec" if !self.env.preview && self.xy.is_none() => {
                    let (first, second) = if name == "pol" {
                        if x == 0. && y == 0. {
                            return Err(domain(at));
                        }
                        let sq = a.clone().combine('*', a.clone(), at)?.combine(
                            '+',
                            b.clone().combine('*', b.clone(), at)?,
                            at,
                        )?;
                        (
                            sq.combine('^', Rational(ratio(1, 2)), at)?,
                            Approx(y.atan2(x) / PI * half_turn(angle).number()).checked(at)?,
                        )
                    } else {
                        (
                            a.clone().combine('*', trig("cos", b, angle, at)?, at)?,
                            a.clone().combine('*', trig("sin", b, angle, at)?, at)?,
                        )
                    };
                    self.xy = Some((first.clone(), second));
                    Ok(first)
                }
                _ => Err(bad()),
            };
        }
        let z = match name {
            "sin" | "cos" | "tan" => return trig(name, a, angle, at),
            "asin" | "acos" | "atan" => {
                let z = match name {
                    "asin" => x.asin(),
                    "acos" => x.acos(),
                    _ => x.atan(),
                } / PI;
                let k = (z * 12.).round();
                if (z * 12. - k).abs() < 1e-13 {
                    return half_turn(angle).combine('*', Rational(ratio(k as i64, 12)), at);
                }
                z * half_turn(angle).number()
            }
            "sinh" | "tanh" | "asinh" | "atanh" if x == 0. => return Ok(int(0)),
            "sinh" => x.sinh(),
            "cosh" => x.cosh(),
            "tanh" => x.tanh(),
            "asinh" => x.asinh(),
            "acosh" => x.acosh(),
            "atanh" => x.atanh(),
            "log" => return self.function("log", vec![int(10), a.clone()], at),
            "ln" if x == 1. => return Ok(int(0)),
            "ln" if x == std::f64::consts::E => return Ok(int(1)),
            "ln" => x.ln(),
            "exp" => x.exp(),
            "abs" => return a.clone().combine('*', int(if x < 0. { -1 } else { 1 }), at),
            "cbrt" => return self.function("root", vec![int(3), a.clone()], at),
            "rnd" => decimal(x, self.env.precision)
                .parse()
                .map_err(|_| domain(at))?,
            _ => return Err(bad()),
        };
        Approx(z).checked(at)
    }
}
