use super::*;
mod expressions;
mod stats;
pub use expressions::*;
pub type Table = Vec<Vec<Value>>;
type Checked<T> = Result<T, Fault>;
fn dim(at: usize) -> Fault {
    Fault {
        at,
        message: "Dimension ERROR",
    }
}
fn op(a: &Value, c: char, b: &Value) -> Answer {
    a.clone().combine(c, b.clone(), 0)
}
fn neg(a: &Value) -> Answer {
    op(a, '*', &int(-1))
}
fn sqrt(a: &Value) -> Answer {
    op(a, '^', &Rational(ratio(1, 2)))
}
fn dot(a: &[Value], b: &[Value]) -> Answer {
    a.iter()
        .zip(b)
        .try_fold(int(0), |v, (x, y)| op(&v, '+', &op(x, '*', y)?))
}
fn cross(a: &[Value], b: &[Value]) -> Checked<Table> {
    let zero = int(0);
    let product = |i, j| op(a.get(i).unwrap_or(&zero), '*', b.get(j).unwrap_or(&zero));
    let mut row = vec![];
    for (i, j) in [(1, 2), (2, 0), (0, 1)] {
        row.push(op(&product(i, j)?, '-', &product(j, i)?)?)
    }
    Ok(vec![row])
}
fn transpose(a: &Table) -> Table {
    (0..a[0].len())
        .map(|j| a.iter().map(|r| r[j].clone()).collect())
        .collect()
}
fn product(a: &Table, b: &Table) -> Checked<Table> {
    if a[0].len() != b.len() {
        return Err(dim(0));
    }
    let t = transpose(b);
    a.iter()
        .map(|r| t.iter().map(|c| dot(r, c)).collect())
        .collect()
}
fn map(a: &Table, f: impl Fn(&Value) -> Answer) -> Checked<Table> {
    a.iter().map(|r| r.iter().map(&f).collect()).collect()
}

// Gauss-Jordan with partial pivoting; augment with either I or the RHS.
fn reduce(mut a: Table, det_only: bool) -> Checked<(Value, Table)> {
    let n = a.len();
    let mut det = int(1);
    for i in 0..n {
        let p = (i..n)
            .max_by(|&j, &k| a[j][i].number().abs().total_cmp(&a[k][i].number().abs()))
            .unwrap();
        if p != i {
            a.swap(p, i);
            det = neg(&det)?
        }
        let pivot = a[i][i].clone();
        if pivot.number() == 0. {
            if det_only {
                return Ok((int(0), vec![]));
            }
            return Err(domain(i));
        }
        det = op(&det, '*', &pivot)?;
        for v in &mut a[i][i..] {
            *v = op(v, '÷', &pivot)?
        }
        let row = a[i].clone();
        for (j, r) in a.iter_mut().enumerate() {
            if j == i {
                continue;
            }
            let k = r[i].clone();
            for (v, x) in r[i..].iter_mut().zip(&row[i..]) {
                *v = op(v, '-', &op(&k, '*', x)?)?
            }
        }
    }
    Ok((det, a.into_iter().map(|mut r| r.split_off(n)).collect()))
}
fn inverse(mut a: Table) -> Checked<Table> {
    let n = a.len();
    if n != a[0].len() {
        return Err(dim(0));
    }
    for (i, r) in a.iter_mut().enumerate() {
        r.extend((0..n).map(|j| int((i == j) as i64)))
    }
    Ok(reduce(a, false)?.1)
}

pub fn solve_table(a: &Table) -> Checked<Vec<Value>> {
    if matches!(a.len(), 2 | 3) && a.iter().all(|r| r.len() == a.len() + 1) {
        return Ok(reduce(a.clone(), false)?.1.into_iter().flatten().collect());
    }
    if a.len() != 1 {
        return Err(dim(0));
    }
    match a[0].as_slice() {
        [a, b, c] => quadratic(a, b, c),
        [a, b, c, d] => cubic(a, b, c, d),
        _ => Err(dim(0)),
    }
}
fn quadratic(a: &Value, b: &Value, c: &Value) -> Checked<Vec<Value>> {
    let den = op(a, '*', &int(2))?;
    let center = op(&neg(b)?, '÷', &den)?;
    let disc = op(&op(b, '*', b)?, '-', &op(&op(a, '*', c)?, '*', &int(4))?)?;
    if disc.number() == 0. {
        return Ok(vec![center]);
    }
    if disc.number() < 0. {
        let im = op(&sqrt(&neg(&disc)?)?, '÷', &den)?;
        return Ok(vec![
            complex::pair(center.clone(), im.clone(), 0)?,
            complex::pair(center, neg(&im)?, 0)?,
        ]);
    }
    let delta = op(&sqrt(&disc)?, '÷', &den)?;
    let mut x = op(&center, '+', &delta)?;
    let mut y = op(&center, '-', &delta)?;
    // Recover the smaller root from the product when subtraction loses precision.
    if matches!(x, Approx(_)) || matches!(y, Approx(_)) {
        if x.number().abs() < y.number().abs() {
            x = op(c, '÷', &op(a, '*', &y)?)?
        } else if x.number() != 0. {
            y = op(c, '÷', &op(a, '*', &x)?)?
        }
    }
    Ok(vec![x, y])
}
fn cubic(a: &Value, b: &Value, c: &Value, d: &Value) -> Checked<Vec<Value>> {
    if a.number() == 0. {
        return Err(domain(0));
    }
    let [u, v, w] = [b, c, d].map(|k| k.number() / a.number());
    let h = u / 3.;
    let p = v / 3. - h * h;
    let q = h * h * h - h * v / 2. + w / 2.;
    let disc = q * q + p * p * p;
    let mut x = if disc < 0. {
        let t = (-p).sqrt();
        2. * t * ((-q / (t * t * t)).clamp(-1., 1.).acos() / 3. + std::f64::consts::TAU / 3.).cos()
            - h
    } else {
        let t = (-q - disc.sqrt().copysign(q)).cbrt();
        if t == 0. { -h } else { t - p / t - h }
    };
    for _ in 0..6 {
        let slope = (3. * x + 2. * u) * x + v;
        if slope == 0. {
            break;
        }
        let dx = (((x + u) * x + v) * x + w) / slope;
        if !dx.is_finite() {
            break;
        }
        x -= dx;
    }
    let residual = (((x + u) * x + v) * x + w).abs();
    if residual > 1e-10 * (((x.abs() + u.abs()) * x.abs() + v.abs()) * x.abs() + w.abs()) {
        return Err(domain(0));
    }
    let mut root = Approx(x).checked(0)?;
    // Only promote a candidate after an exact Horner check.
    for den in 1..=128 {
        let n = x * den as f64;
        if n.abs() > 9e15 || (n.round() - n).abs() > 1e-7 {
            continue;
        }
        let r = Rational(ratio(n.round() as i64, den));
        let test = [b, c, d]
            .into_iter()
            .try_fold(a.clone(), |acc, k| op(&op(&acc, '*', &r)?, '+', k))?;
        if matches!(test,Rational(ref t) if t.is_zero()) {
            root = r;
            break;
        }
    }
    let e = op(b, '+', &op(a, '*', &root)?)?;
    let f = op(c, '+', &op(&e, '*', &root)?)?;
    let mut out = vec![root];
    for r in quadratic(a, &e, &f)? {
        if !out.contains(&r) {
            out.push(r)
        }
    }
    Ok(out)
}
