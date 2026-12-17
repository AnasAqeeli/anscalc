use super::*;
impl Session {
    pub fn raw_mode(&self) -> bool {
        matches!(self.mode(), 3 | 5 | 6 | 8)
    }
    pub fn columns(&self) -> usize {
        if self.mode() == 3 {
            1 + usize::from(self.sheet.model > 1) + usize::from(self.prefs.freq)
        } else {
            self.sheet.table()[0].len()
        }
    }
    pub fn grid_rows(&self) -> usize {
        let len = self.sheet.table().len();
        if self.mode() == 3 {
            (len + 1).min(80 / self.columns())
        } else {
            len
        }
    }
    pub(super) fn new_row(&self) -> Vec<Value> {
        let mut row = vec![int(0); self.columns()];
        if self.prefs.freq {
            *row.last_mut().unwrap() = int(1)
        }
        row
    }
    pub(super) fn validate_freq(&self, i: usize, v: f64) -> Result<(), Fault> {
        if self.mode() == 3
            && self.prefs.freq
            && (i + 1).is_multiple_of(self.columns())
            && (v.fract() != 0. || !(1.0..=9_007_199_254_740_991.).contains(&v))
        {
            return Err(error("Invalid FREQ"));
        }
        Ok(())
    }
    pub fn has_stat_data(&self) -> bool {
        std::iter::once(self)
            .chain(&self.parked)
            .any(|s| s.mode() == 3 && (!s.sheet.table().is_empty() || !s.sheet.edit.is_empty()))
    }
    pub fn toggle_frequency(&mut self) {
        self.prefs.freq = !self.prefs.freq;
        self.dirty = true;
        let active = self.mode() == 3;
        let stat = if active {
            Some(self)
        } else {
            self.parked.iter_mut().find(|s| s.mode() == 3)
        };
        if let Some(s) = stat {
            s.sheet = Sheet {
                model: s.sheet.model,
                open: true,
                ..Default::default()
            };
            s.committed = false;
            s.fault = None;
        }
    }
    pub(super) fn stat_action(&mut self, a: Action) -> Result<bool, Fault> {
        if self.committed && matches!(a, Grid(51..=63)) {
            self.tokens.clear();
            self.cursor = 0;
            self.anchor = None;
            self.committed = false;
        }
        match a {
            Grid(k @ 51..=58) => {
                if (k == 51) != (self.sheet.model == 1) {
                    self.sheet = Sheet::default()
                } else if self.sheet.open {
                    self.commit_cell()?
                }
                self.sheet.model = k - 50;
                self.sheet.show(0);
                self.committed = false
            }
            Grid(59) => self.toggle_frequency(),
            Grid(60) => {
                self.sheet.open = true;
                self.committed = false
            }
            Grid(61..=63) | Delete | Back if self.sheet.open => {
                if matches!(a, Delete | Back) && !self.sheet.edit.is_empty() {
                    return Ok(false);
                }
                let n = self.columns();
                let i = self.sheet.cell / n;
                let mut t = self.sheet.table().clone();
                match a {
                    Grid(61) if t.len() >= 80 / n => return Err(error("Insufficient MEM")),
                    Grid(61) => t.insert(i, self.new_row()),
                    Grid(63) => t.clear(),
                    _ if i < t.len() => {
                        t.remove(i);
                    }
                    _ => return Ok(true),
                }
                self.sheet.replace(0, t);
                self.sheet.edit.clear();
                self.sheet.cell = i.min(self.grid_rows() - 1) * n;
            }
            Grid(0) => return Ok(false),
            Grid(_) => return Err(error("Mode ERROR")),
            Word(w)
                if matches!(w, "xhat(" | "xhat1(" | "xhat2(" | "yhat(" | "t(")
                    && !self.sheet.open
                    && !self.tokens.is_empty() =>
            {
                let x = if self.committed {
                    "Ans".into()
                } else {
                    linear(&self.tokens)
                };
                if x.chars().count() + w.len() + 1 > 512 {
                    return Err(error("Insufficient MEM"));
                }
                self.checkpoint();
                self.tokens = format!("{w}{x})").chars().map(Char).collect();
                self.cursor = self.tokens.len();
                self.anchor = None;
                self.committed = false;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn table_action(&mut self, a: Action) -> Result<(), Fault> {
        if !self.sheet.open {
            if !matches!(a, Execute | Grid(70)) {
                return Err(error("Mode ERROR"));
            }
            if !self.tokens.iter().any(|t| matches!(t, Char('X' | 'x'))) {
                return Err(error("Variable ERROR"));
            }
            let forbidden = |t: &Token| match t {
                Token::Call(name) => matches!(
                    name.as_str(),
                    "pol" | "rec" | "int" | "diff" | "sum" | "conv"
                ),
                Char(':' | '=') => true,
                _ => false,
            };
            if let Some(at) = self.tokens.iter().position(forbidden) {
                return Err(Fault {
                    message: "Syntax ERROR",
                    at,
                });
            }
            if self.sheet.data[1].is_empty() {
                self.sheet.data[1] = vec![vec![int(1), int(5), int(1)]]
            }
            self.sheet.show(1);
            return Ok(());
        }
        if a == Grid(71)
            || a == Clear && self.sheet.edit.is_empty()
            || self.sheet.slot == 3 && matches!(a, Grid(0) | Execute)
        {
            self.sheet.close();
            return Ok(());
        }
        if self.sheet.slot == 3 && !matches!(a, Cell(_) | Left | Right | Up | Down | Home | End) {
            return Err(error("Read only"));
        }
        if a == Grid(0) || a == Execute && self.sheet.cell == 2 {
            self.commit_cell()?;
            let v = &self.sheet.data[1][0];
            let (start, end, step) = (v[0].number(), v[1].number(), v[2].number());
            if end <= start {
                self.sheet.cell = 1;
                return Err(error("Range ERROR"));
            }
            self.sheet.cell = 2;
            if step <= 0. {
                return Err(error("Range ERROR"));
            }
            let span = (end - start) / step;
            if span >= 30. - 1e-13 {
                return Err(error("Insufficient MEM"));
            }
            let mut regs = self.registers.clone();
            let mut rows = vec![];
            for i in 0..=(span + 1e-13).floor() as i64 {
                regs.0[6] = v[0]
                    .clone()
                    .combine('+', v[2].clone().combine('*', int(i), 0)?, 0)?;
                let env = Environment {
                    registers: &regs.0,
                    ..self.environment(false)
                };
                let out = match calculate(&self.tokens, self.ans.as_ref(), &env) {
                    Ok(o) if o.xy.is_none() && o.value.number().is_finite() => o.value,
                    Err(e) => {
                        self.sheet.close();
                        return Err(e);
                    }
                    _ => return Err(error("Math ERROR")),
                };
                rows.push(vec![regs.0[6].clone(), out]);
            }
            self.registers.0[6] = regs.0[6].clone();
            self.dirty = true;
            self.record_replay();
            self.browsing = 0;
            self.remember(self.tokens.clone(), rows.last().unwrap()[1].clone());
            self.sheet.data[3] = rows;
            self.sheet.show(3);
            return Ok(());
        }
        self.grid_key(a)
    }
}
