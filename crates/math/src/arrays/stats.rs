use super::*;
pub(super) fn known(w: &str) -> bool {
    matches!(
        w,
        "n" | "mean"
            | "meanx"
            | "meany"
            | "sigmax"
            | "sigmay"
            | "sx"
            | "sy"
            | "minx"
            | "miny"
            | "maxx"
            | "maxy"
            | "sumx"
            | "sumx2"
            | "sumx3"
            | "sumx4"
            | "sumy"
            | "sumy2"
            | "sumxy"
            | "sumx2y"
            | "t"
            | "p"
            | "q"
            | "r"
            | "a"
            | "b"
            | "c"
            | "xhat"
            | "xhat1"
            | "xhat2"
            | "yhat"
    )
}
fn sum(it: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut correction) = (0., 0.);
    for x in it {
        let t = s + x;
        correction += if s.abs() >= x.abs() {
            (s - t) + x
        } else {
            (x - t) + s
        };
        s = t
    }
    s + correction
}
pub(super) fn compute(rows: &Table, k: u8, w: &str, arg: Option<f64>) -> Answer {
    let result = |x| Approx(x).checked(0);
    if k == 1 && matches!(w, "p" | "q" | "r") {
        let z = arg.ok_or(syntax(0))? / std::f64::consts::SQRT_2;
        return result(
            0.5 * match w {
                "p" => libm::erfc(-z),
                "q" => libm::erf(z),
                _ => libm::erfc(z),
            },
        );
    }
    let variables = if k == 1 { 1 } else { 2 };
    if arg.is_some() != matches!(w, "xhat" | "xhat1" | "xhat2" | "yhat" | "t")
        || k == 1 && w.contains('y')
    {
        return Err(syntax(0));
    }
    if rows.is_empty()
        || rows.len() > 80
        || rows
            .iter()
            .any(|r| !(variables..=variables + 1).contains(&r.len()))
    {
        return Err(domain(0));
    }
    let weight = |r: &Vec<Value>| r.get(variables).map_or(1., Value::number);
    let n = sum(rows.iter().map(weight));
    if n <= 0.
        || rows
            .iter()
            .any(|r| weight(r) <= 0. || weight(r).fract() != 0.)
    {
        return Err(domain(0));
    }
    if w == "n" && n <= 9_007_199_254_740_991. {
        return Ok(int(n as i64));
    }
    if w == "n" {
        return result(n);
    }
    if (w.starts_with("mean") || w.starts_with("sum"))
        && rows.iter().flatten().all(|v| matches!(v, Rational(_)))
    {
        let mut total = int(0);
        let mut count = int(0);
        for row in rows {
            let freq = row.get(variables).cloned().unwrap_or(int(1));
            count = op(&count, '+', &freq)?;
            let mut term = freq;
            for _ in 0..match w {
                "sumx4" => 4,
                "sumx3" => 3,
                "sumx2" | "sumx2y" => 2,
                "sumy" | "sumy2" | "meany" => 0,
                _ => 1,
            } {
                term = op(&term, '*', &row[0])?
            }
            if w.contains('y') {
                term = op(&term, '*', &row[1])?;
                if w == "sumy2" {
                    term = op(&term, '*', &row[1])?
                }
            }
            total = op(&total, '+', &term)?;
        }
        return if w.starts_with("mean") {
            op(&total, '÷', &count)
        } else {
            Ok(total)
        };
    }
    if w.starts_with("sum") {
        let (a, b) = match w {
            "sumx" => (1, 0),
            "sumx2" => (2, 0),
            "sumx3" => (3, 0),
            "sumx4" => (4, 0),
            "sumy" => (0, 1),
            "sumy2" => (0, 2),
            "sumxy" => (1, 1),
            _ => (2, 1),
        };
        return result(sum(rows.iter().map(|r| {
            weight(r) * r[0].number().powi(a) * if b == 0 { 1. } else { r[1].number().powi(b) }
        })));
    }
    let j = usize::from(w.ends_with('y'));
    let values = || rows.iter().map(|r| r[j].number());
    if w.starts_with("min") {
        return result(values().fold(f64::INFINITY, f64::min));
    }
    if w.starts_with("max") {
        return result(values().fold(f64::NEG_INFINITY, f64::max));
    }
    let mean = sum(rows.iter().map(|r| weight(r) * r[j].number())) / n;
    if w.starts_with("mean") {
        return result(mean);
    }
    let ss = sum(rows
        .iter()
        .map(|r| weight(r) * (r[j].number() - mean).powi(2)));
    match w {
        "sx" | "sy" => return result((ss / (n - 1.)).sqrt()),
        "sigmax" | "sigmay" => return result((ss / n).sqrt()),
        "t" if k == 1 => return result((arg.unwrap() - mean) / (ss / n).sqrt()),
        _ if k == 1 => return Err(domain(0)),
        _ => (),
    }
    let mut points = Vec::new();
    for row in rows {
        let (x, y) = (row[0].number(), row[1].number());
        let u = match k {
            4 | 7 => x.ln(),
            8 => 1. / x,
            _ => x,
        };
        let v = if matches!(k, 5..=7) { y.ln() } else { y };
        if !u.is_finite() || !v.is_finite() {
            return Err(domain(0));
        }
        points.push((u, v, weight(row)))
    }
    let mx = sum(points.iter().map(|&(x, _, f)| f * x)) / n;
    let my = sum(points.iter().map(|&(_, y, f)| f * y)) / n;
    let scale = points.iter().map(|p| (p.0 - mx).abs()).fold(0., f64::max);
    if scale == 0. {
        return Err(domain(0));
    }
    // Weighted Givens QR in centered, scaled coordinates. No row replication.
    let d = if k == 3 { 3 } else { 2 };
    let mut upper = [[0_f64; 4]; 3];
    for &(x, y, f) in &points {
        let u = (x - mx) / scale;
        let mut row = [1., u, u * u, y - my].map(|v| v * f.sqrt());
        for (i, r) in upper.iter_mut().enumerate().take(d) {
            let norm = r[i].hypot(row[i]);
            if norm == 0. {
                continue;
            }
            let (c, s) = (r[i] / norm, row[i] / norm);
            for j in i..4 {
                (r[j], row[j]) = (c * r[j] + s * row[j], c * row[j] - s * r[j])
            }
        }
    }
    let mut beta = [0.; 3];
    for i in (0..d).rev() {
        if upper[i][i].abs() < 1e-14 * n.sqrt() {
            return Err(domain(0));
        }
        beta[i] = (upper[i][3] - sum((i + 1..d).map(|j| upper[i][j] * beta[j]))) / upper[i][i]
    }
    let c = beta[2] / scale / scale;
    let slope = beta[1] / scale;
    let b = slope - 2. * mx * c;
    let a = my + beta[0] - mx * (slope - mx * c);
    let x = arg.unwrap_or_default();
    result(match w {
        "a" if matches!(k, 5..=7) => a.exp(),
        "a" => a,
        "b" if k == 6 => b.exp(),
        "b" => b,
        "c" if k == 3 => c,
        "r" if k != 3 => {
            let xx = sum(points
                .iter()
                .map(|&(u, _, f)| f * ((u - mx) / scale).powi(2)));
            let yy = sum(points.iter().map(|&(_, v, f)| f * (v - my).powi(2)));
            if yy == 0. {
                return Err(domain(0));
            }
            (beta[1] * xx.sqrt() / yy.sqrt()).clamp(-1., 1.)
        }
        "yhat" => match k {
            4 => a + b * x.ln(),
            5 | 6 => (a + b * x).exp(),
            7 => (a + b * x.ln()).exp(),
            8 => a + b / x,
            _ => a + x * (b + x * c),
        },
        "xhat" | "xhat1" | "xhat2" if k == 3 => {
            let root = (b * b - 4. * c * (a - x)).sqrt();
            (-b + if w == "xhat2" { -root } else { root }) / (2. * c)
        }
        "xhat" => match k {
            4 => ((x - a) / b).exp(),
            5 | 6 => (x.ln() - a) / b,
            7 => ((x.ln() - a) / b).exp(),
            8 => b / (x - a),
            _ => (x - a) / b,
        },
        _ => return Err(syntax(0)),
    })
}
