use super::{Glyph, Session, Token};
use Token::*;
#[derive(Default)]
struct Row {
    items: Vec<Glyph>,
    width: f32,
}
impl Row {
    fn text(&mut self, label: &str, size: f32) {
        let w = label.chars().count() as f32 * size * 0.49;
        self.put(label, self.width, 0., w, size, false);
        self.width += w;
    }
    fn append(&mut self, other: Row, y: f32) {
        let w = other.width;
        self.attach(other, self.width, y);
        self.width += w;
    }
    fn put(&mut self, label: &str, x: f32, y: f32, w: f32, h: f32, caret: bool) {
        self.items.push(Glyph {
            label: label.into(),
            left: x,
            top: y - h / 2.,
            w,
            h,
            caret,
            selected: false,
            slot: -1,
        })
    }
    fn attach(&mut self, other: Self, x: f32, y: f32) {
        for mut g in other.items {
            g.left += x;
            g.top += y;
            self.items.push(g)
        }
    }
    fn bounds(&self) -> (f32, f32) {
        self.items
            .iter()
            .fold((0., 0.), |(a, b), g| (a.min(g.top), b.max(g.top + g.h)))
    }
}
fn row(s: &Session, pos: &mut usize, size: f32) -> Row {
    let mut r = Row::default();
    let start = *pos;
    let selection = s.selection();
    loop {
        if *pos == s.cursor && !s.committed {
            r.put("", r.width, 0., 2., size * 0.85, true);
            r.width += 3.;
        }
        let Some(t) = s.tokens.get(*pos) else { break };
        let selected = selection.contains(pos);
        let first = r.items.len();
        *pos += 1;
        if s.prefs.style == 2 && !matches!(t, Char(_) | Ans | Literal(_)) {
            match t {
                Call(n) => r.text(&format!("{n}("), size),
                Root => r.text("√(", size),
                Fraction => r.text("(", size),
                Power => r.text("^(", size),
                Next | End => {
                    if *pos == start + 1 {
                        r.text("□", size);
                        r.items.last_mut().unwrap().slot = start as i32;
                    }
                    break;
                }
                _ => (),
            }
            loop {
                r.append(row(s, pos, size), 0.);
                if s.tokens.get(*pos - 1) != Some(&Next) {
                    break;
                }
                r.text(if *t == Fraction { ")÷(" } else { "," }, size)
            }
            r.text(")", size);
            if selected {
                for g in &mut r.items[first..] {
                    g.selected = true
                }
            }
            continue;
        }
        match t {
            Next | End => {
                if *pos == start + 1 {
                    r.put("□", r.width, 0., size * 0.75, size, false);
                    r.items.last_mut().unwrap().slot = start as i32;
                    r.width += size * 0.75;
                }
                break;
            }
            Call(n) if session::numerical_name(n) => {
                let body = row(s, pos, size);
                let small = size * 0.62;
                let lower = row(s, pos, small);
                if n == "diff" {
                    r.text("d/dX (", size);
                    r.append(body, 0.);
                    r.text(")│", size);
                    let mut at = Row::default();
                    at.text("X=", small);
                    at.append(lower, 0.);
                    r.append(at, size * 0.5);
                } else {
                    let upper = row(s, pos, small);
                    let mut base = Row::default();
                    if n == "sum" {
                        base.text("X=", small)
                    }
                    base.append(lower, 0.);
                    let width = base.width.max(upper.width).max(size * 1.1);
                    let x = r.width;
                    r.put(
                        if n == "sum" { "Σ" } else { "∫" },
                        x,
                        0.,
                        width,
                        size * 1.35,
                        false,
                    );
                    let top = upper.bounds().1;
                    let bottom = base.bounds().0;
                    let ux = x + (width - upper.width) / 2.;
                    let bx = x + (width - base.width) / 2.;
                    r.attach(upper, ux, -size * 0.58 - top);
                    r.attach(base, bx, size * 0.58 - bottom);
                    r.width += width + 2.;
                    r.text("(", size);
                    r.append(body, 0.);
                    r.text(if n == "sum" { ")" } else { ") dX" }, size);
                }
            }
            Call(n) if n == "mixed" => {
                r.append(row(s, pos, size), 0.);
                fraction(&mut r, s, pos, size);
            }
            Call(n) if n == "root" || n == "cbrt" => {
                if n == "root" {
                    r.append(row(s, pos, size * 0.6), -size * 0.35)
                } else {
                    r.text("³", size)
                }
                radical(&mut r, s, pos, size);
            }
            Call(n) => {
                r.text(n, size);
                let mut a = row(s, pos, size);
                if n == "log" && s.tokens.get(*pos - 1) == Some(&Next) {
                    for g in &mut a.items {
                        g.left *= 0.65;
                        g.top *= 0.65;
                        g.w *= 0.65;
                        g.h *= 0.65
                    }
                    a.width *= 0.65;
                    r.append(a, size * 0.3);
                    a = row(s, pos, size)
                }
                r.text("(", size);
                r.append(a, 0.);
                while s.tokens.get(*pos - 1) == Some(&Next) {
                    r.text(",", size);
                    r.append(row(s, pos, size), 0.)
                }
                r.text(")", size);
            }
            Literal(session::Value::Approx(x)) => {
                r.text(&format!("({})", session::decimal(*x, 0)), size)
            }
            Literal(v) => r.text(&format!("({})", v.formatted(0, false).0), size),
            Char('ⓒ') => r.text("nCr", size),
            Char('ⓟ') => r.text("nPr", size),
            Fraction => fraction(&mut r, s, pos, size),
            Root => radical(&mut r, s, pos, size),
            Power => {
                let inner = row(s, pos, size * 0.68);
                r.append(inner, -size * 0.45);
            }
            Char(_) | Ans => {
                let label = match t {
                    Char('*') => "×".into(),
                    Char('-') => "−".into(),
                    Char(c) => c.to_string(),
                    _ => "Ans".into(),
                };
                let w = size
                    * match label.as_str() {
                        "Ans" => 1.55,
                        "." => 0.28,
                        "(" | ")" => 0.37,
                        "+" | "−" | "×" | "÷" | "=" => 0.76,
                        _ => 0.53,
                    };
                r.put(&label, r.width, 0., w, size, false);
                r.width += w;
            }
        }
        if selected {
            for g in &mut r.items[first..] {
                g.selected = true
            }
        }
    }
    r
}
fn fraction(r: &mut Row, s: &Session, pos: &mut usize, size: f32) {
    let a = row(s, pos, size * 0.82);
    let b = row(s, pos, size * 0.82);
    let w = a.width.max(b.width) + 8.;
    let hi = -a.bounds().1 - 2.;
    let lo = 2. - b.bounds().0;
    let ax = r.width + (w - a.width) / 2.;
    let bx = r.width + (w - b.width) / 2.;
    r.attach(a, ax, hi);
    r.attach(b, bx, lo);
    r.put("", r.width, 0., w, 1.5, false);
    r.width += w + 2.;
}
fn radical(r: &mut Row, s: &Session, pos: &mut usize, size: f32) {
    let inner = row(s, pos, size);
    let (top, bottom) = inner.bounds();
    let width = inner.width + 3.;
    let stem = size * 0.66;
    r.put("√", r.width, 0., stem, size, false);
    r.width += stem - 2.;
    r.put("", r.width, top - 1., width, 1.5, false);
    if bottom - top > size + 2. {
        r.put("", r.width, (top + bottom) / 2., 1.5, bottom - top, false)
    }
    r.attach(inner, r.width + 2., 0.);
    r.width += width + 2.;
}
pub fn formula(s: &Session) -> Vec<Glyph> {
    let r = row(s, &mut 0, 32.);
    let (top, bottom) = r.bounds();
    let k = (68. / (bottom - top)).min(1.);
    let cursor = r.items.iter().find(|g| g.caret).map_or(r.width, |g| g.left);
    let dx = (cursor * k - 326.).max(0.);
    r.items
        .into_iter()
        .map(|mut g| {
            g.top = 35. + (g.top - (top + bottom) / 2.) * k;
            g.left = g.left * k - dx;
            g.w *= k;
            g.h *= k;
            g
        })
        .collect()
}
