use super::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Workflow(bool),
    Edit(Action),
    Page(&'static str),
    Setting(&'static str),
    Alpha,
    Copy,
    Paste,
    Off,
    Decimal,
    Mix,
}
use Command::*;
pub struct Entry {
    pub id: String,
    pub name: String,
    pub chord: String,
    pub face: Option<usize>,
    pub path: String,
    pub cmd: Command,
}
impl Entry {
    pub fn key<'a>(&'a self, s: &'a Session) -> &'a str {
        s.prefs.bindings.get(&self.id).unwrap_or(&self.chord)
    }
    pub fn hint(&self, s: &Session) -> String {
        let alt = s
            .prefs
            .bindings
            .get(&format!("alt:{}", self.id))
            .map_or("", String::as_str);
        [self.key(s), alt, &self.path]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("    ·    ")
    }
}
pub fn registry() -> Vec<Entry> {
    let mut list = vec![];
    let mut add = |id: &str, name: &str, key: &str, index: usize, cmd| {
        let face = (index < 150).then_some(index);
        let path = face
            .map(|n| {
                format!(
                    "{}{}",
                    ["", "SHIFT → ", "ALPHA → "][n / 50],
                    LABELS.split_whitespace().nth(n % 50).unwrap()
                )
            })
            .unwrap_or_default();
        list.push(Entry {
            id: id.into(),
            name: name.into(),
            chord: key.into(),
            face,
            path,
            cmd,
        });
    };
    for (id, label, key, i, cmd) in [
        (
            "calc",
            "CALC · Substitute variables",
            "F5",
            4,
            Workflow(false),
        ),
        ("solve", "SOLVE · Newton root", "F6", 54, Workflow(true)),
        (
            "constants",
            "Scientific constants · CONST",
            "",
            80,
            Page("CONST"),
        ),
        (
            "conversions",
            "Metric conversions · CONV",
            "",
            81,
            Page("CONV"),
        ),
        ("history", "History", "Ctrl+H", 200, Page("History")),
        ("settings", "Settings", "Ctrl+,", 200, Page("Settings")),
        ("shortcuts", "Shortcuts", "", 200, Page("Shortcuts")),
        (
            "palette",
            "Command palette",
            "Ctrl+K",
            200,
            Page("Commands"),
        ),
        ("guide", "Key guide", "F1", 200, Page("Key guide")),
        ("panel", "Panel menu", "F8", 200, Page("Menu")),
        ("mode", "Mode", "F4", 2, Page("Mode")),
        (
            "comp",
            "COMP · General calculation",
            "Alt+1",
            200,
            Edit(Mode(1)),
        ),
        (
            "cmplx",
            "CMPLX · Complex numbers",
            "Alt+2",
            200,
            Edit(Mode(2)),
        ),
        (
            "baseN",
            "BASE-N · Integer bases",
            "Alt+4",
            200,
            Edit(Mode(4)),
        ),
        ("complexMenu", "CMPLX operations", "", 91, Page("CMPLX")),
        ("stat", "STAT · Statistics", "Alt+3", 200, Edit(Mode(3))),
        (
            "table",
            "TABLE · Function values",
            "Alt+7",
            200,
            Edit(Mode(7)),
        ),
        ("statMenu", "STAT operations", "", 90, Page("Statistics")),
        (
            "freq",
            "STAT · Frequency column FREQ",
            "",
            200,
            Setting("freq"),
        ),
        ("baseMenu", "BASE-N operations", "", 92, Page("BASE")),
        ("eqn", "EQN · Equations", "Alt+5", 200, Edit(Mode(5))),
        ("matrix", "MATRIX · Matrices", "Alt+6", 200, Edit(Mode(6))),
        ("vector", "VECTOR · Vectors", "Alt+8", 200, Edit(Mode(8))),
        ("eqMenu", "EQN · Coefficients", "", 200, Page("Equations")),
        ("matMenu", "MATRIX operations", "", 85, Page("Matrix")),
        ("vecMenu", "VECTOR operations", "", 86, Page("Vector")),
        (
            "dim",
            "Dim · Set size and clear",
            "",
            200,
            Page("Dimensions"),
        ),
        ("data", "Data · Edit A, B or C", "", 200, Page("Data")),
        (
            "arrayCopy",
            "STO · Copy array to…",
            "",
            200,
            Page("Copy array"),
        ),
        (
            "newLine",
            "EQN · Next equation ;",
            "Shift+Enter",
            200,
            Edit(Word(";")),
        ),
        ("imaginary", "CMPLX · Imaginary i", "", 200, Edit(Type('i'))),
        ("phase", "CMPLX · Polar angle ∠", "@", 68, Edit(Type('∠'))),
        (
            "arg",
            "CMPLX · Argument arg",
            "",
            200,
            Edit(Function("arg")),
        ),
        (
            "conjg",
            "CMPLX · Conjugate Conjg",
            "",
            200,
            Edit(Function("conjg")),
        ),
        (
            "toPolar",
            "CMPLX · Show r∠θ once",
            "",
            200,
            Edit(Format(true)),
        ),
        (
            "toRect",
            "CMPLX · Show a+bi once",
            "",
            200,
            Edit(Format(false)),
        ),
        ("dec", "DEC · Decimal base", "Alt+D", 200, Edit(Radix(10))),
        (
            "hex",
            "HEX · Hexadecimal base",
            "Alt+H",
            200,
            Edit(Radix(16)),
        ),
        ("bin", "BIN · Binary base", "Alt+B", 200, Edit(Radix(2))),
        ("oct", "OCT · Octal base", "Alt+O", 200, Edit(Radix(8))),
        ("setup", "Calculator setup", "", 52, Page("Setup")),
        ("clearMenu", "CLR · Reset", "", 82, Page("Reset")),
        ("hyp", "Hyperbolic functions", "", 20, Page("Hyperbolic")),
        ("angles", "DRG · Angle suffix", "", 98, Page("Angle suffix")),
        ("alpha", "Alpha", "F3", 1, Alpha),
        ("rcl", "Recall register", "", 24, Page("Recall")),
        ("sto", "Store register", "", 74, Page("Store")),
        ("decimal", "Execute decimal first", "", 99, Decimal),
        ("mix", "Mixed ⇔ improper result", "", 78, Mix),
        ("off", "Power off", "", 84, Off),
        ("copy", "Copy answer", "Ctrl+C", 200, Copy),
        ("paste", "Paste expression", "Ctrl+V", 200, Paste),
    ] {
        add(id, label, key, i, cmd)
    }
    for (id, label, key, i, action) in [
        (
            "int",
            "∫ Definite integral · int",
            "Ctrl+I",
            5,
            Function("int"),
        ),
        (
            "diff",
            "d/dx Derivative · diff",
            "Ctrl+D",
            55,
            Function("diff"),
        ),
        (
            "sum",
            "Σ Summation · sum",
            "Ctrl+Shift+S",
            57,
            Function("sum"),
        ),
        ("sqrt", "√  Square root · sqrt", "Ctrl+R", 13, Root),
        ("root", "Indexed root", "Ctrl+Shift+R", 65, Function("root")),
        ("cbrt", "Cube root · cbrt", "", 63, Function("cbrt")),
        ("pi", "π  Pi", "Ctrl+P", 97, Pi),
        ("ans", "Ans · Last answer", "", 48, Ans),
        ("divide", "Inline division ÷", "Ctrl+/", 39, Type('÷')),
        ("logbase", "Log with base", "Ctrl+L", 7, Function("logbase")),
        ("shift", "Shift", "F2", 0, Shift),
        ("swap", "S⇔D · Exact / decimal", "F7", 28, Swap),
        ("on", "ON · Clear replay", "", 3, On),
        ("execute", "Execute", "Enter", 49, Execute),
        ("ac", "Clear entry", "Esc", 34, Clear),
        ("back", "Backspace", "Backspace", 33, Back),
        ("delete", "Delete forward", "Delete", 200, Delete),
        ("undo", "Undo", "Ctrl+Z", 200, Undo),
        ("redo", "Redo", "Ctrl+Shift+Z", 200, Redo),
        ("ins", "Insert / wrap", "", 83, Insert),
        ("up", "Replay previous", "Up", 8, Up),
        ("down", "Replay next", "Down", 11, Down),
        ("left", "Move left", "Left", 9, Left),
        ("right", "Move right", "Right", 10, Right),
        ("home", "Start of entry", "Home", 200, Home),
        ("end", "End of entry", "End", 200, End),
        ("squared", "Square x²", "", 14, Square),
        ("cube", "Cube x³", "", 64, Cube),
        ("inverse", "Reciprocal", "", 6, Inverse),
        ("power", "Power ^", "^", 15, Power),
        ("fraction", "Fraction /", "/", 12, Fraction),
        ("mixed", "Mixed fraction", "", 62, Mixed),
        ("eng", "Engineering notation", "", 25, Engineering(-1)),
        (
            "reverse",
            "Reverse engineering shift",
            "",
            75,
            Engineering(1),
        ),
        ("degrees", "Degrees minutes seconds", "°", 19, Dms),
        ("mplus", "M+ Add to memory", "", 29, Memory(false)),
        ("mminus", "M− Subtract from memory", "", 79, Memory(true)),
        ("exp10", "10 to power", "", 66, TenPower),
        ("exponent", "Scientific notation ×10ˣ", "", 47, Exponent),
        ("euler", "Euler's number e", "", 147, Type('e')),
        ("negative", "Unary negative", "", 18, Type('-')),
        ("factorial", "Factorial !", "!", 56, Type('!')),
        ("percent", "Percent %", "%", 76, Type('%')),
        ("npr", "Permutations nPr", "", 88, Type('ⓟ')),
        ("ncr", "Combinations nCr", "", 89, Type('ⓒ')),
        ("random", "Ran# Random decimal", "", 96, Type('⚄')),
        ("comma", "Argument separator", "\u{2c}", 77, Type(',')),
        ("equals", "Equality =", "=", 104, Type('=')),
        ("next", "Next statement :", ":", 105, Type(':')),
    ] {
        add(id, label, key, i, Edit(action))
    }
    for (name, desc, i) in [
        ("sin", "Sine", 21),
        ("cos", "Cosine", 22),
        ("tan", "Tangent", 23),
        ("asin", "Inverse sine", 71),
        ("acos", "Inverse cosine", 72),
        ("atan", "Inverse tangent", 73),
        ("log", "Common logarithm", 16),
        ("ln", "Natural logarithm", 17),
        ("exp", "Exponential", 67),
        ("abs", "Absolute value", 70),
        ("pol", "Polar coordinates", 93),
        ("rec", "Rectangular coordinates", 94),
        ("rnd", "Round value", 95),
        ("ranint", "Random integer", 146),
        ("sinh", "Hyperbolic sine", 200),
        ("cosh", "Hyperbolic cosine", 200),
        ("tanh", "Hyperbolic tangent", 200),
        ("asinh", "Inverse hyperbolic sine", 200),
        ("acosh", "Inverse hyperbolic cosine", 200),
        ("atanh", "Inverse hyperbolic tangent", 200),
    ] {
        add(
            name,
            &format!("{desc} · {name}"),
            "",
            i,
            Edit(Function(name)),
        )
    }
    for i in [
        26, 27, 30, 31, 32, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46,
    ] {
        let c = match LABELS.split_whitespace().nth(i).unwrap() {
            "×" => '*',
            "−" => '-',
            s => s.chars().next().unwrap(),
        };
        add(
            &format!("input{c}"),
            &format!("Enter {c}"),
            &c.to_string(),
            i,
            Edit(Type(c)),
        )
    }
    for (j, c) in session::REGISTERS.chars().enumerate() {
        add(
            &format!("ref{c}"),
            &format!("Variable {c}"),
            "",
            [118, 119, 120, 121, 122, 123, 127, 128, 129][j],
            Edit(Type(c)),
        );
        add(
            &format!("store{c}"),
            &format!("Store {c}"),
            "",
            200,
            Edit(Store(j)),
        );
        add(
            &format!("recall{c}"),
            &format!("Recall {c}"),
            "",
            200,
            Edit(Recall(j)),
        )
    }
    for (id, name, c) in [
        ("deg", "Degrees", 'ᵈ'),
        ("rad", "Radians", 'ʳ'),
        ("gra", "Gradians", 'ᵍ'),
    ] {
        add(id, name, "", 200, Edit(Type(c)))
    }
    for (id, name) in [
        ("angle", "Angle unit"),
        ("precision", "Number format"),
        ("fractionStyle", "Fraction format"),
        ("style", "Input & output"),
        ("separator", "Decimal separator"),
        ("contrast", "Display contrast"),
        ("suggestions", "Suggestions"),
        ("persistence", "Save history across launches"),
    ] {
        add(id, name, "", 200, Setting(id))
    }
    add(
        "selectAll",
        "Select expression",
        "Ctrl+A",
        200,
        Edit(SelectAll),
    );
    add(
        "extendLeft",
        "Select left",
        "Shift+Left",
        200,
        Edit(ExtendLeft),
    );
    add(
        "extendRight",
        "Select right",
        "Shift+Right",
        200,
        Edit(ExtendRight),
    );
    add(
        "polarDefault",
        "Complex format · a+bi / r∠θ",
        "",
        200,
        Setting("polarDefault"),
    );
    for (id, w) in [
        ("and", "and"),
        ("or", "or"),
        ("xor", "xor"),
        ("xnor", "xnor"),
        ("not", "Not("),
        ("neg", "Neg("),
        ("prefixD", "d"),
        ("prefixH", "h"),
        ("prefixB", "b"),
        ("prefixO", "o"),
    ] {
        add(id, &format!("BASE-N · {w}"), "", 200, Edit(BaseWord(w)))
    }
    for code in 1..=40 {
        let (a, b, _) = session::PAIRS[(code - 1) / 2];
        let (from, to) = if code % 2 == 1 { (a, b) } else { (b, a) };
        for (conv, kind, name) in [
            (false, "CONST", session::CONSTANTS[code - 1].0.to_string()),
            (true, "CONV", format!("{from} → {to}")),
        ] {
            add(
                &format!("{kind}{code:02}"),
                &format!("{kind} {code:02}   {name}"),
                "",
                200,
                Edit(Catalog(conv, code)),
            )
        }
    }
    for (id, label, k) in [
        ("formula", "Return to expression", 0),
        ("sys2", "System · 2 unknowns", 1),
        ("sys3", "System · 3 unknowns", 2),
        ("quad", "Quadratic · ax² + bx + c", 3),
        ("cubic", "Cubic · ax³ + bx² + cx + d", 4),
        ("coeff", "Edit current coefficients", 5),
        ("dataA", "Edit A", 10),
        ("dataB", "Edit B", 11),
        ("dataC", "Edit C", 12),
        ("copyA", "Copy to A", 20),
        ("copyB", "Copy to B", 21),
        ("copyC", "Copy to C", 22),
        ("v2", "2 components", 42),
        ("v3", "3 components", 43),
    ] {
        add(id, label, "", 200, Edit(Grid(k)))
    }
    for j in 0..9 {
        add(
            &format!("size{j}"),
            &format!("{} × {} matrix", 1 + j / 3, 1 + j % 3),
            "",
            200,
            Edit(Grid(31 + j)),
        )
    }
    for (id, label, w) in [
        ("MatA", "MatA", "MatA"),
        ("MatB", "MatB", "MatB"),
        ("MatC", "MatC", "MatC"),
        ("MatAns", "MatAns", "MatAns"),
        ("VctA", "VctA", "VctA"),
        ("VctB", "VctB", "VctB"),
        ("VctC", "VctC", "VctC"),
        ("VctAns", "VctAns", "VctAns"),
        ("det", "det · Determinant", "det("),
        ("trn", "Trn · Transpose", "Trn("),
        ("dot", "Dot · Scalar product", "·"),
    ] {
        add(id, label, "", 200, Edit(Word(w)))
    }
    for (id, title) in [
        ("stType", "Type"),
        ("stEdit", "Edit"),
        ("stSum", "Sum"),
        ("stVar", "Var"),
        ("stMin", "MinMax"),
        ("stReg", "Regression"),
        ("stDist", "Distribution"),
    ] {
        add(id, &format!("STAT · {title}"), "", 200, Page(title))
    }
    for (i, name) in [
        "1-VAR",
        "A + BX",
        "A + BX + CX²",
        "A + B ln X",
        "Ae^(BX)",
        "AB^X",
        "AX^B",
        "A + B/X",
    ]
    .iter()
    .enumerate()
    {
        add(
            &format!("fit{i}"),
            &format!("STAT · {name}"),
            "",
            200,
            Edit(Grid(51 + i as u8)),
        )
    }
    for (id, label, k) in [
        ("stData", "STAT · Data", 60),
        ("stIns", "STAT · Insert row", 61),
        ("stDel", "STAT · Delete row", 62),
        ("stClear", "STAT · Delete all rows", 63),
        ("range", "TABLE · Start / End / Step", 70),
        ("returnFn", "TABLE · Return to f(X)", 71),
    ] {
        add(id, label, "", 200, Edit(Grid(k)))
    }
    for (w, label) in [
        ("sumx2", "Σx²"),
        ("sumx", "Σx"),
        ("sumy2", "Σy²"),
        ("sumy", "Σy"),
        ("sumxy", "Σxy"),
        ("sumx3", "Σx³"),
        ("sumx2y", "Σx²y"),
        ("sumx4", "Σx⁴"),
        ("n", "Sample count"),
        ("mean", "Mean X"),
        ("sigmax", "σx · Population"),
        ("sx", "sx · Sample"),
        ("meany", "Mean Y"),
        ("sigmay", "σy · Population"),
        ("sy", "sy · Sample"),
        ("minx", "Minimum X"),
        ("miny", "Minimum Y"),
        ("maxx", "Maximum X"),
        ("maxy", "Maximum Y"),
        ("a", "Coefficient A"),
        ("b", "Coefficient B"),
        ("c", "Coefficient C"),
        ("r", "Correlation r"),
        ("xhat(", "Estimate X"),
        ("xhat1(", "Estimate X₁"),
        ("xhat2(", "Estimate X₂"),
        ("yhat(", "Estimate Y"),
        ("p(", "P · Left tail"),
        ("q(", "Q · From zero"),
        ("r(", "R · Right tail"),
        ("t(", "→t · Normalize"),
    ] {
        add(
            &format!("stat:{w}"),
            &format!("STAT · {label}   {w}"),
            "",
            200,
            Edit(Word(w)),
        )
    }
    for e in &mut list {
        match e.cmd {
            Edit(Mode(n)) => e.path = format!("MODE → {n}"),
            Edit(Grid(1..=5)) => e.path = "EQN → F8".into(),
            Edit(Grid(_)) => e.path = "F8 · Grid".into(),
            Edit(Word(w)) if w != ";" => {
                e.path = if e.id.starts_with("stat:") {
                    "SHIFT → 1"
                } else if w.starts_with("Vct") || w == "·" {
                    "SHIFT → 5"
                } else {
                    "SHIFT → 4"
                }
                .into()
            }
            Edit(Type('i')) => e.path = "ENG".into(),
            Edit(Radix(n)) => {
                e.path = match n {
                    10 => "x²",
                    16 => "xʸ",
                    2 => "log",
                    _ => "ln",
                }
                .into()
            }
            Edit(BaseWord(_)) => e.path = "SHIFT → 3".into(),
            Edit(Format(_) | Function("arg" | "conjg")) => e.path = "SHIFT → 2".into(),
            _ => (),
        }
        if let Edit(Catalog(conv, code)) = e.cmd {
            e.path = format!("SHIFT → {} → {code:02}", if conv { 8 } else { 7 })
        }
    }
    let alternates = list
        .iter()
        .map(|e| Entry {
            id: format!("alt:{}", e.id),
            name: format!("{} · alternate", e.name),
            chord: if e.id == "solve" {
                "Ctrl+Enter".into()
            } else {
                String::new()
            },
            face: e.face,
            path: e.path.clone(),
            cmd: e.cmd,
        })
        .collect::<Vec<_>>();
    list.extend(alternates);
    list
}
pub fn chord(c: char, ctrl: bool, shift: bool, alt: bool) -> String {
    if [Key::Control, Key::Shift, Key::Alt]
        .into_iter()
        .any(|k| c == char::from(k))
    {
        return String::new();
    }
    let special = [
        (Key::Return, "Enter"),
        (Key::Escape, "Esc"),
        (Key::Backspace, "Backspace"),
        (Key::Delete, "Delete"),
        (Key::LeftArrow, "Left"),
        (Key::RightArrow, "Right"),
        (Key::UpArrow, "Up"),
        (Key::DownArrow, "Down"),
        (Key::Home, "Home"),
        (Key::End, "End"),
        (Key::Tab, "Tab"),
        (Key::F1, "F1"),
        (Key::F2, "F2"),
        (Key::F3, "F3"),
        (Key::F4, "F4"),
        (Key::F5, "F5"),
        (Key::F6, "F6"),
        (Key::F7, "F7"),
        (Key::F8, "F8"),
        (Key::F9, "F9"),
        (Key::F10, "F10"),
        (Key::F11, "F11"),
        (Key::F12, "F12"),
    ];
    let mut key = special
        .iter()
        .find(|(k, _)| char::from(*k) == c)
        .map(|(_, s)| s.to_string())
        .unwrap_or_else(|| match c {
            '\r' | '\n' => "Enter".into(),
            ' ' => "Space".into(),
            '\u{e000}'..='\u{f8ff}' => String::new(),
            _ => c.to_ascii_uppercase().to_string(),
        });
    if key.is_empty() {
        return key;
    }
    if shift && (ctrl || alt || key.len() > 1) {
        key.insert_str(0, "Shift+")
    }
    if alt {
        key.insert_str(0, "Alt+")
    }
    if ctrl {
        key.insert_str(0, "Ctrl+")
    }
    key
}
