use super::*;
type Real = Result<f64, Fault>;
pub fn numerical_name(s: &str) -> bool {
    matches!(s, "int" | "diff" | "sum")
}
pub fn forbidden(t: &Token) -> bool {
    matches!(t,Call(n) if numerical_name(n)||matches!(n.as_str(),"pol"|"rec"))
}
fn timeout(at: usize) -> Fault {
    Fault {
        at,
        message: "Time Out",
    }
}
fn poll(env: &Environment, at: usize) -> Result<(), Fault> {
    if env
        .cancel
        .is_some_and(|b| b.load(std::sync::atomic::Ordering::Relaxed))
    {
        Err(Fault {
            at,
            message: "Cancelled",
        })
    } else {
        Ok(())
    }
}
impl Parser<'_> {
    pub(super) fn numerical(&mut self, name: &str) -> Answer {
        let start = self.i;
        if self.env.preview {
            return Err(syntax(start));
        }
        let mut fields = vec![];
        let mut depth = 0;
        let mut first = start;
        loop {
            let t = self.peek().ok_or_else(|| syntax(self.i))?;
            if forbidden(t) {
                return Err(syntax(self.i));
            }
            match t {
                Call(_) | Root | Fraction | Power => depth += 1,
                End if depth > 0 => depth -= 1,
                Next | Char(',') | End if depth == 0 => {
                    if first == self.i {
                        return Err(syntax(first));
                    }
                    fields.push(first..self.i);
                    first = self.i + 1;
                    if *t == End {
                        self.i += 1;
                        break;
                    }
                }
                _ => (),
            }
            self.i += 1;
        }
        let count = if name == "diff" { 2 } else { 3 };
        if fields.len() != count && !(self.env.linear && name != "sum" && fields.len() == count + 1)
        {
            return Err(syntax(start));
        }
        let eval = |i: usize, env: &Environment| -> Answer {
            let r = fields[i].clone();
            calculate(&self.tokens[r.clone()], self.ans, env)
                .map(|o| o.value)
                .map_err(|mut e| {
                    e.at += r.start;
                    e
                })
        };
        let a = eval(1, self.env)?.number();
        let b = if count == 3 {
            eval(2, self.env)?.number()
        } else {
            0.
        };
        let tol = if fields.len() > count {
            let t = eval(count, self.env)?.number();
            if t < 1e-14 {
                return Err(domain(fields[count].start));
            }
            t
        } else if name == "int" {
            1e-5
        } else {
            1e-10
        };
        let mut regs = self.env.registers.to_vec();
        regs.resize(9, int(0));
        let mut budget = 2_000_000usize;
        let mut sample = |x: Value| {
            poll(self.env, start)?;
            budget = budget.checked_sub(1).ok_or_else(|| timeout(start))?;
            regs[6] = x;
            eval(
                0,
                &Environment {
                    registers: &regs,
                    ..*self.env
                },
            )
        };
        if name == "sum" {
            if a.fract() != 0. || b.fract() != 0. || a > b || a <= -1e10 || b >= 1e10 {
                return Err(Fault {
                    at: fields[1].start,
                    message: "Argument ERROR",
                });
            }
            let mut acc = int(0);
            let mut correction = 0.;
            for k in a as i64..=b as i64 {
                let term = sample(int(k))?;
                if matches!(acc, Approx(_)) || matches!(term, Approx(_)) {
                    let y = term.number() - correction;
                    let x = acc.number();
                    let next = x + y;
                    correction = (next - x) - y;
                    acc = Approx(next).checked(start)?
                } else {
                    acc = acc.combine('+', term, start)?
                }
            }
            return Ok(acc);
        }
        let mut f = |x| sample(Approx(x)).map(|v| v.number());
        let result = if name == "diff" {
            derivative(&mut f, a, tol, start)?
        } else {
            integrate(&mut f, a, b, tol, start)?
        };
        Approx(result).checked(start)
    }
}
fn derivative(f: &mut impl FnMut(f64) -> Real, x: f64, tol: f64, at: usize) -> Real {
    let mut h = x.abs().max(1.) / 64.;
    let mut last = f64::NAN;
    let mut estimate = f64::NAN;
    for _ in 0..24 {
        let central = (f(x + h)? - f(x - h)?) / (2. * h);
        let next = (4. * central - last) / 3.;
        if (next - estimate).abs() <= tol * next.abs().max(1.) {
            return Ok(next);
        }
        estimate = next;
        last = central;
        h *= 0.5
    }
    Err(timeout(at))
}
// Embedded Gauss 7 / Kronrod 15, bisect only panels exceeding their error budget.
fn integrate(f: &mut impl FnMut(f64) -> Real, a: f64, b: f64, tol: f64, at: usize) -> Real {
    if a == b {
        return Ok(0.);
    }
    let mut pending = vec![(a, b, tol, 0)];
    let mut answer = 0.;
    while let Some((l, r, t, d)) = pending.pop() {
        let m = (l + r) / 2.;
        let h = (r - l) / 2.;
        let center = f(m)?;
        let mut k = 0.20948214108472783 * center;
        let mut g = 0.4179591836734694 * center;
        for (x, w, v) in [
            (0.9914553711208126, 0.02293532201052922, 0.),
            (0.9491079123427585, 0.06309209262997855, 0.1294849661688697),
            (0.8648644233597691, 0.10479001032225018, 0.),
            (0.7415311855993945, 0.14065325971552592, 0.27970539148927667),
            (0.5860872354676911, 0.1690047266392679, 0.),
            (0.4058451513773972, 0.1903505780647854, 0.3818300505051189),
            (0.20778495500789848, 0.20443294007529889, 0.),
        ] {
            let y = f(m - h * x)? + f(m + h * x)?;
            k += w * y;
            g += v * y
        }
        if ((k - g) * h).abs() <= t.max(tol * (k * h).abs()) {
            answer += k * h
        } else if d >= 40 {
            return Err(timeout(at));
        } else {
            pending.extend([(l, m, t / 2., d + 1), (m, r, t / 2., d + 1)])
        }
    }
    Ok(answer)
}
pub enum Newton {
    Root(f64, f64),
    Continue(f64),
}
pub fn newton(
    tokens: &[Token],
    var: usize,
    env: &Environment,
    ans: Option<&Value>,
) -> Result<Newton, Fault> {
    let mut regs = env.registers.to_vec();
    let mut x = regs.get(var).ok_or_else(|| syntax(0))?.number();
    let eq = tokens.iter().position(|t| *t == Char('='));
    let failed = Fault {
        at: 0,
        message: "Can't Solve",
    };
    let mut f = |x: f64| -> Real {
        poll(env, 0)?;
        regs[var] = Approx(x).checked(0)?;
        let local = Environment {
            registers: &regs,
            ..*env
        };
        let left = calculate(&tokens[..eq.unwrap_or(tokens.len())], ans, &local)?
            .value
            .number();
        let right = if let Some(i) = eq {
            calculate(&tokens[i + 1..], ans, &local)
                .map_err(|mut e| {
                    e.at += i + 1;
                    e
                })?
                .value
                .number()
        } else {
            0.
        };
        Ok(left - right)
    };
    for _ in 0..24 {
        let y = f(x)?;
        if y == 0. {
            return Ok(Newton::Root(x, y));
        }
        let h = 6e-6 * x.abs().max(1.);
        let slope = (f(x + h)? - f(x - h)?) / (2. * h);
        if slope == 0. || !slope.is_finite() {
            return Err(failed);
        }
        let step = y / slope;
        if step.abs() <= 1e-12 * x.abs().max(1.) && y.abs() <= 1e-9 {
            return Ok(Newton::Root(x, y));
        }
        x -= step;
        if !x.is_finite() || x.abs() >= 1e100 {
            return Err(failed);
        }
    }
    Ok(Newton::Continue(x))
}
