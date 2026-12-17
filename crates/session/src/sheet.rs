use super::*;
mod analysis;
#[derive(Clone, Default)]
pub struct Sheet {
    pub model: u8,
    pub data: [Table; 4],
    pub slot: usize,
    pub open: bool,
    pub cell: usize,
    pub edit: String,
    pub roots: Vec<Value>,
    pub index: usize,
    from_grid: bool,
    undo: Vec<(usize, Table)>,
    redo: Vec<(usize, Table)>,
}
fn error(message: &'static str) -> Fault {
    Fault { message, at: 0 }
}
impl Sheet {
    pub fn table(&self) -> &Table {
        &self.data[self.slot]
    }
    pub fn tsv(&self) -> String {
        self.table()
            .iter()
            .map(|r| r.iter().map(Value::reusable).collect::<Vec<_>>().join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn name(&self, mode: u8) -> String {
        if mode == 5 {
            return match self.table().len() {
                1 if self.table()[0].len() == 3 => "Quadratic",
                1 => "Cubic",
                2 => "System · X Y",
                _ => "System · X Y Z",
            }
            .into();
        }
        format!(
            "{}{}",
            if mode == 6 { "Mat" } else { "Vct" },
            ["A", "B", "C", "Ans"][self.slot]
        )
    }
    pub(super) fn close(&mut self) {
        self.open = false;
        self.edit.clear();
        self.roots.clear();
        self.index = 0;
    }
    fn show(&mut self, i: usize) {
        self.close();
        self.open = true;
        self.slot = i;
        self.cell = 0
    }
    fn replace(&mut self, i: usize, t: Table) {
        if self.model != 0 || !self.data[i].is_empty() {
            if self.undo.len() >= 40 {
                self.undo.remove(0);
            }
            self.undo.push((i, std::mem::take(&mut self.data[i])))
        }
        self.redo.clear();
        self.data[i] = t;
    }
}
fn text(a: Action) -> Option<String> {
    Some(match a {
        Type('\n') => ";".into(),
        Type(c) if !c.is_control() => c.to_string(),
        Word(w) => w.into(),
        Function(w) if !matches!(w, "pol" | "rec" | "diff" | "int" | "sum") => format!("{w}("),
        Root => "sqrt(".into(),
        Pi => "π".into(),
        Ans => "Ans".into(),
        Fraction => "÷".into(),
        Square => "²".into(),
        Cube => "³".into(),
        Inverse => "⁻¹".into(),
        Power => "^".into(),
        Exponent => "e".into(),
        TenPower => "10^".into(),
        _ => return None,
    })
}
impl Session {
    pub fn cell_text(&self, v: &Value) -> String {
        self.output(v.clone()).0
    }
    pub(super) fn root_lines(&self) -> (String, String) {
        let i = self.sheet.index;
        let name = if self.sheet.data[0].len() > 1 {
            ["X", "Y", "Z"][i]
        } else if self.sheet.roots.len() == 1 {
            "X"
        } else {
            ["X₁", "X₂", "X₃"][i]
        };
        let (a, b) = self.output(self.sheet.roots[i].clone());
        (format!("{name} = {a}"), b)
    }
    fn cell_value(&self, s: &str) -> Result<Value, Fault> {
        if s.len() > 256 || s.contains([':', '=']) {
            return Err(error("Invalid cell"));
        }
        let SheetResult::Number(v) =
            sheet_eval(s, 0, &[], self.environment(true), self.ans.as_ref())?
        else {
            return Err(error("Invalid cell"));
        };
        Ok(v)
    }
    fn commit_cell(&mut self) -> Result<(), Fault> {
        if self.sheet.edit.is_empty() {
            return Ok(());
        }
        let v = self.cell_value(&self.sheet.edit)?;
        let mut t = self.sheet.table().clone();
        let n = self.columns();
        let i = self.sheet.cell;
        if self.mode() == 3 {
            self.validate_freq(i, v.number())?;
            if i / n == t.len() {
                t.push(self.new_row())
            }
        }
        t[i / n][i % n] = v;
        self.sheet.replace(self.sheet.slot, t);
        self.sheet.edit.clear();
        Ok(())
    }
    fn block(&mut self, s: &str) -> Result<(), Fault> {
        let bad = error("Dimension ERROR");
        let rows: Vec<_> = s
            .lines()
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .collect();
        let h = rows.len();
        if h == 0 {
            return Err(bad);
        }
        let w = rows[0].len();
        let mut t = self.sheet.table().clone();
        let cols = self.columns();
        let start = if self.mode() != 3 && h == t.len() && w == cols {
            0
        } else {
            self.sheet.cell
        };
        if rows.iter().any(|r| r.len() != w)
            || start / cols + h > if self.mode() == 3 { 80 / cols } else { t.len() }
            || start % cols + w > cols
        {
            return Err(bad);
        }
        while t.len() < start / cols + h {
            t.push(self.new_row())
        }
        for (i, row) in rows.iter().enumerate() {
            for (j, x) in row.iter().enumerate() {
                let k = start + i * cols + j;
                match self.cell_value(x.trim()).and_then(|v| {
                    self.validate_freq(k, v.number())?;
                    Ok(v)
                }) {
                    Ok(v) => t[k / cols][k % cols] = v,
                    Err(_) => {
                        self.sheet.cell = k.min(self.grid_rows() * cols - 1);
                        self.sheet.edit.clear();
                        return Err(error("Invalid cell"));
                    }
                }
            }
        }
        self.sheet.replace(self.sheet.slot, t);
        self.sheet.edit.clear();
        self.sheet.cell = start;
        Ok(())
    }
    pub(super) fn sheet_paste(&mut self, s: &str) -> bool {
        if self.mode() == 7 && self.sheet.slot == 3 {
            return false;
        }
        if s.len() > 4096 || s.trim().is_empty() {
            return false;
        }
        self.fault = None;
        if self.sheet.open && self.sheet.slot != 3 {
            if let Err(e) = self.block(s) {
                self.fault = Some(e);
                return false;
            }
            return true;
        }
        let s = s.trim().replace("\r\n", "\n").replace('\n', ";");
        if s.chars().any(char::is_control)
            || s.chars().count() + if self.committed { 0 } else { self.tokens.len() } > 512
        {
            return false;
        }
        self.write_sheet(&s).is_ok()
    }
    fn grid(&mut self, k: u8) -> Result<(), Fault> {
        let mode = self.mode();
        let bad = error("Mode ERROR");
        if k == 0 {
            if self.sheet.open && self.sheet.slot != 3 {
                self.commit_cell()?
            }
            self.sheet.close();
            self.committed = false;
            return Ok(());
        }
        if mode == 5 {
            let (h, w) = match k {
                1 => (2, 3),
                2 => (3, 4),
                3 => (1, 3),
                4 => (1, 4),
                5 if !self.sheet.data[0].is_empty() => {
                    self.sheet.show(0);
                    self.committed = false;
                    return Ok(());
                }
                _ => return Err(bad),
            };
            self.sheet.replace(0, vec![vec![int(0); w]; h]);
            self.sheet.show(0)
        } else {
            if self.sheet.open && self.sheet.slot != 3 && !self.sheet.edit.is_empty() {
                if matches!(k, 20..=22) {
                    return Err(bad);
                }
                self.commit_cell()?
            }
            match k {
                10..=12 => {
                    let i = (k - 10) as usize;
                    if self.sheet.data[i].is_empty() {
                        self.sheet.data[i] = vec![vec![int(0); 2]; if mode == 6 { 2 } else { 1 }]
                    }
                    self.sheet.show(i)
                }
                20..=22 if self.sheet.open => {
                    let i = (k - 20) as usize;
                    self.sheet.replace(i, self.sheet.table().clone());
                    self.sheet.show(i)
                }
                31..=39 if mode == 6 => {
                    let n = (k - 31) as usize;
                    let i = self.sheet.slot.min(2);
                    self.sheet
                        .replace(i, vec![vec![int(0); 1 + n % 3]; 1 + n / 3]);
                    self.sheet.show(i)
                }
                42 | 43 if mode == 8 => {
                    let i = self.sheet.slot.min(2);
                    self.sheet.replace(i, vec![vec![int(0); (k - 40) as usize]]);
                    self.sheet.show(i)
                }
                _ => return Err(bad),
            }
        }
        self.committed = false;
        Ok(())
    }
    fn grid_key(&mut self, a: Action) -> Result<(), Fault> {
        let n = self.columns();
        let count = n * self.grid_rows();
        let pos = self.sheet.cell;
        let read = self.sheet.slot == 3;
        match a {
            Clear if !self.sheet.edit.is_empty() => self.sheet.edit.clear(),
            Clear if self.mode() == 5 => {
                self.sheet.replace(0, vec![vec![int(0); n]; count / n]);
                self.tokens.clear();
                self.cursor = 0;
                self.anchor = None;
                self.sheet.cell = 0
            }
            Clear => {
                self.sheet.close();
                self.committed = false;
                self.tokens.clear();
                self.cursor = 0;
                self.anchor = None
            }
            Back | Delete if !read => {
                self.sheet.edit.pop();
            }
            Undo | Redo if !read => {
                let g = &mut self.sheet;
                let (src, dst) = if a == Undo {
                    (&mut g.undo, &mut g.redo)
                } else {
                    (&mut g.redo, &mut g.undo)
                };
                if let Some((i, t)) = src.pop() {
                    dst.push((i, std::mem::replace(&mut g.data[i], t)));
                    g.show(i)
                }
            }
            Execute if self.mode() == 5 && self.sheet.edit.is_empty() => {
                let t = self.sheet.table().clone();
                self.solve_grid(t, true)?
            }
            Execute if read => {
                self.sheet.close();
                self.committed = false;
                self.tokens.clear();
                self.cursor = 0
            }
            Cell(_) | Left | Right | Home | End | Up | Down | Execute => {
                self.commit_cell()?;
                let count = n * self.grid_rows();
                self.sheet.cell = match a {
                    Execute if self.mode() == 3 => (pos + n) % count,
                    Cell(i) => i.min(count - 1),
                    Home => 0,
                    End => count - 1,
                    Left => (pos + count - 1) % count,
                    Up => (pos + count - n) % count,
                    Down => (pos + n) % count,
                    _ => (pos + 1) % count,
                };
            }
            Store(i) if i < 3 && matches!(self.mode(), 6 | 8) => self.grid(20 + i as u8)?,
            _ if read => return self.write_sheet(&text(a).ok_or(error("Mode ERROR"))?),
            _ => {
                let t = text(a).ok_or(error("Unavailable in cell"))?;
                if t.contains([':', '=', ';']) || self.sheet.edit.len() + t.len() > 256 {
                    return Err(error("Invalid cell"));
                }
                self.sheet.edit.push_str(&t)
            }
        }
        Ok(())
    }
    fn solve_grid(&mut self, t: Table, from_grid: bool) -> Result<(), Fault> {
        let roots = solve_table(&t)?;
        if from_grid {
            let mut formula = String::new();
            for (i, r) in t.iter().enumerate() {
                if i > 0 {
                    formula.push(';')
                }
                let vars = match (t.len(), r.len()) {
                    (1, 3) => ["x²", "x", "", ""],
                    (1, _) => ["x³", "x²", "x", ""],
                    _ => ["x", "y", "z", ""],
                };
                for (j, v) in r.iter().enumerate() {
                    let rhs = t.len() > 1 && j + 1 == r.len();
                    let value = v.reusable();
                    if rhs {
                        formula.push('=')
                    } else if j > 0 && !value.starts_with('-') {
                        formula.push('+')
                    }
                    if matches!(v, Value::Surd(_)) {
                        formula.push_str(&format!("({value})"))
                    } else {
                        formula.push_str(&value)
                    }
                    if !rhs && !vars[j].is_empty() {
                        if value.contains('÷') {
                            formula.push('*')
                        }
                        formula.push_str(vars[j])
                    }
                }
                if t.len() == 1 {
                    formula.push_str("=0")
                }
            }
            self.tokens = formula.chars().take(513).map(Char).collect();
            if self.tokens.len() > 512 {
                self.tokens.clear()
            }
            self.cursor = self.tokens.len();
            self.anchor = None;
        }
        if !self.tokens.is_empty() {
            for root in roots.iter().rev() {
                self.remember(self.tokens.clone(), root.clone())
            }
        }
        self.sheet.close();
        self.sheet.data[0] = t;
        self.sheet.from_grid = from_grid;
        self.sheet.roots = roots;
        self.result = Some(self.sheet.roots[0].clone());
        self.committed = true;
        self.swapped = false;
        Ok(())
    }
    fn write_sheet(&mut self, s: &str) -> Result<(), Fault> {
        let chain = self.committed
            && self.mode() != 5
            && s.starts_with(['+', '-', '*', '×', '÷', '/', '·', '²', '³', '⁻']);
        let prefix = if !chain {
            ""
        } else if !self.sheet.open {
            "Ans"
        } else if self.mode() == 6 {
            "MatAns"
        } else {
            "VctAns"
        };
        if s.chars().count()
            + if self.committed {
                prefix.len()
            } else {
                self.tokens.len() - self.selection().len()
            }
            > 512
        {
            return Err(error("Insufficient MEM"));
        }
        self.checkpoint();
        if self.committed {
            self.sheet.close();
            self.tokens = prefix.chars().map(Char).collect();
            self.cursor = self.tokens.len();
            self.committed = false;
            self.anchor = None
        }
        let range = self.selection();
        if !range.is_empty() {
            self.cursor = range.start;
            self.tokens.drain(range);
        }
        self.anchor = None;
        let items: Vec<_> = s.chars().map(Char).collect();
        self.insert(&items, items.len());
        Ok(())
    }
    pub(super) fn sheet_action(&mut self, a: Action) -> Result<(), Fault> {
        self.fault = None;
        let shift = std::mem::take(&mut self.shifted);
        if self.mode() == 7 {
            return self.table_action(a);
        }
        if self.mode() == 3 && self.stat_action(a)? {
            return Ok(());
        }
        if let Grid(k) = a {
            return self.grid(k);
        }
        if a == Swap {
            self.swapped = !self.swapped;
            return Ok(());
        }
        if self.sheet.open {
            return self.grid_key(a);
        }
        if !self.sheet.roots.is_empty() {
            let i = self.sheet.index;
            let n = self.sheet.roots.len();
            match a {
                Clear | Back | Left | Execute if a != Execute || i + 1 == n => {
                    self.sheet.close();
                    self.sheet.open = self.sheet.from_grid;
                    self.committed = false;
                    return Ok(());
                }
                Execute | Up | Down | Right => {
                    self.sheet.index = if a == Up {
                        (i + n - 1) % n
                    } else {
                        (i + 1) % n
                    };
                    self.result = Some(self.sheet.roots[self.sheet.index].clone());
                    return Ok(());
                }
                Engineering(_) => return Ok(()),
                _ => (),
            }
        }
        if let Some(s) = text(a) {
            return self.write_sheet(&s);
        }
        if a == Execute {
            if self.committed {
                return Ok(());
            }
            let s = linear(&self.tokens);
            match eval_model(
                &s,
                self.mode(),
                &self.sheet.data,
                self.environment(true),
                self.ans.as_ref(),
                self.sheet.model,
            )? {
                SheetResult::Coefficients(t) => self.solve_grid(t, false)?,
                SheetResult::Data(t) => {
                    self.sheet.data[3] = t;
                    self.sheet.show(3);
                    self.committed = true;
                    self.swapped = shift
                }
                SheetResult::Number(value) => self.publish(Ok(Output { value, xy: None }), shift),
            }
            return Ok(());
        }
        self.sheet.close();
        if self.committed && matches!(a, Back | Left) {
            self.committed = false;
            return Ok(());
        }
        self.committed = false;
        match a {
            Clear => {
                self.checkpoint();
                self.tokens.clear();
                self.anchor = None;
                self.cursor = 0
            }
            Left => self.cursor = self.cursor.saturating_sub(1),
            Right => self.cursor = (self.cursor + 1).min(self.tokens.len()),
            Home => self.cursor = 0,
            End => self.cursor = self.tokens.len(),
            Back | Delete => {
                self.checkpoint();
                let range = self.selection();
                if !range.is_empty() {
                    self.cursor = range.start;
                    self.tokens.drain(range);
                } else if a == Back && self.cursor > 0 {
                    self.cursor -= 1;
                    self.tokens.remove(self.cursor);
                } else if a == Delete && self.cursor < self.tokens.len() {
                    self.tokens.remove(self.cursor);
                }
            }
            SelectAll => {
                self.anchor = Some(0);
                self.cursor = self.tokens.len();
                return Ok(());
            }
            ExtendLeft | ExtendRight => {
                self.anchor.get_or_insert(self.cursor);
                if a == ExtendLeft {
                    self.cursor = self.cursor.saturating_sub(1)
                } else {
                    self.cursor = (self.cursor + 1).min(self.tokens.len())
                }
                return Ok(());
            }
            Undo | Redo => {
                self.special(a);
            }
            Up | Down => self.browse(a == Up),
            _ => return Err(error("Mode ERROR")),
        }
        self.anchor = None;
        Ok(())
    }
}
