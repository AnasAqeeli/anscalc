use super::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
pub struct Storage {
    pub config: PathBuf,
    pub state: PathBuf,
}
#[derive(Serialize, Deserialize)]
struct State {
    ans: Option<Value>,
    registers: Registers,
    history: Vec<Record>,
}
fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    if fs::metadata(path).ok()?.len() > 8_000_000 {
        return None;
    }
    let (version, value): (u8, T) = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (version == 1).then_some(value)
}
fn write(path: &Path, data: impl Serialize) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(&serde_json::to_vec(&(1, data))?)?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn valid(row: &Record) -> bool {
    if row.mode > 8 || (row.mode == 4 && !matches!(row.radix, 2 | 8 | 10 | 16)) {
        return false;
    }
    if row.tokens.len() > 512 || row.value.clone().checked(0).is_err() {
        return false;
    }
    let mut depth = 0;
    for t in &row.tokens {
        match t {
            Token::Call(name) if !WORDS.contains(&name.as_str()) => return false,
            Token::Call(_) | Token::Fraction | Token::Power | Token::Root => depth += 1,
            Token::End => depth -= 1,
            Token::Next if depth == 0 => return false,
            Token::Literal(v) if v.clone().checked(0).is_err() => return false,
            _ => (),
        }
        if !(0..=48).contains(&depth) {
            return false;
        }
    }
    depth == 0
}
impl Storage {
    pub fn local() -> Option<Self> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let path = |var: &str, fallback: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(fallback))
                .join("anscalc")
        };
        Some(Self {
            config: path("XDG_CONFIG_HOME", ".config").join("preferences.json"),
            state: path("XDG_STATE_HOME", ".local/state").join("memory.json"),
        })
    }
    pub fn load(&self) -> Session {
        let mut s = Session::default();
        if let Some(p) = read::<Preferences>(&self.config)
            && p.angle < 3
            && p.style < 3
            && p.precision < 22
            && p.contrast < 4
            && p.bindings.len() < 512
            && p.bindings.values().all(|v| v.len() < 64)
        {
            s.prefs = p
        }
        if let Some(data) = read::<State>(&self.state)
            && data
                .registers
                .0
                .iter()
                .chain(data.ans.iter())
                .all(|v| v.clone().checked(0).is_ok())
        {
            s.ans = data.ans;
            s.registers = data.registers;
            if s.prefs.save_history {
                s.history = data.history.into_iter().take(200).filter(valid).collect()
            }
        }
        s
    }
    pub fn save(&self, s: &Session) -> io::Result<()> {
        let history = if s.prefs.save_history {
            s.history.clone()
        } else {
            vec![]
        };
        write(
            &self.state,
            State {
                history,
                ans: s.ans.clone(),
                registers: s.registers.clone(),
            },
        )?;
        write(&self.config, &s.prefs)
    }
}
