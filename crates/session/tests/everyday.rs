use session::{Action::*, Session};
#[test]
fn selection() {
    let mut s = calc("2+sqrt(9)");
    s.apply(ExtendLeft);
    assert_eq!(linear(&s.tokens[s.selection()]), "sqrt(9)");
    s.apply(Type('5'));
    assert_eq!(s.lines().0, "7");
    s.apply(Undo);
    assert_eq!(s.lines().0, "5");
    s.apply(SelectAll);
    assert!(s.paste("3*4"));
    assert_eq!(s.lines().0, "12");
}
use session::{Storage, int, linear};
#[test]
fn memory() {
    let mut s = calc("7");
    s.apply(Store(0));
    s.apply(Memory(false));
    input(&mut s, "2A");
    s.apply(Execute);
    assert_eq!(s.ans, Some(int(14)));
    s.apply(Up);
    s.apply(Up);
    assert_eq!(linear(&s.tokens), "7");
    s.apply(Down);
    assert_eq!(linear(&s.tokens), "2A");
    s.apply(On);
    s.apply(Up);
    assert!(s.tokens.is_empty());
    s.apply(Recall(8));
    assert_eq!(s.lines().0, "7");
    s.apply(Memory(true));
    assert_eq!(s.registers.0[8], int(0));
    s.apply(Reset(1));
    assert_eq!(s.registers.0[0], int(7));
    s.apply(Reset(2));
    assert_eq!(s.registers.0[0], int(0));
    assert!(s.ans.is_none());
}
#[test]
fn coordinates() {
    let mut s = Session::default();
    input(&mut s, "pol(3,4)");
    assert_eq!(s.lines().0, "");
    assert_eq!(s.registers.0[6], int(0));
    s.apply(Execute);
    assert_eq!(s.registers.0[6], int(5));
    assert!((s.registers.0[7].number() - 53.130102354).abs() < 1e-9);
    input(&mut s, "rec(2,90)");
    s.apply(Execute);
    assert_eq!(s.registers.0[6], int(0));
    assert_eq!(s.registers.0[7], int(2));
    input(&mut s, "pol(0,0)");
    s.apply(Execute);
    assert!(s.fault.is_some());
    assert_eq!(s.registers.0[7], int(2));
}
#[test]
fn editing() {
    let mut s = Session::default();
    input(&mut s, "sq");
    assert!(s.complete());
    assert_eq!(linear(&s.tokens), "sqrt()");
    s.apply(Undo);
    assert_eq!(linear(&s.tokens), "sq");
    s.apply(Redo);
    input(&mut s, "16");
    s.apply(Execute);
    assert_eq!(s.lines().0, "4");
    s.apply(Clear);
    input(&mut s, "1:ans+2");
    assert_eq!(s.lines().0, "");
    s.apply(Execute);
    assert!(s.disp);
    assert_eq!(s.lines().0, "1");
    s.apply(Execute);
    assert_eq!(s.lines().0, "3");
    s.apply(Execute);
    assert_eq!(s.history.len(), 3);
    s.apply(Clear);
    input(&mut s, "25+2");
    s.apply(Home);
    s.apply(Insert);
    s.apply(Root);
    assert_eq!(s.lines().0, "7");
    let old = s.tokens.clone();
    assert!(!s.paste("2;broken"));
    assert_eq!(s.tokens, old);
    s.apply(Clear);
    assert!(s.paste("sin(30) + sqrt(9)"));
    assert_eq!(s.lines().0, "7/2");
}
#[test]
fn formats() {
    let mut s = calc("1÷3");
    s.prefs.precision = 4;
    assert_eq!(s.lines().1, "≈ 0.33");
    s.apply(Swap);
    assert_eq!(s.lines().0, "≈ 0.33");
    input(&mut s, "*3");
    s.apply(Execute);
    assert_eq!(s.ans, Some(int(1)));
    let mut s = calc("7/2");
    s.apply(Shift);
    s.apply(Swap);
    assert_eq!(s.lines().0, "3 1/2");
    let mut s = calc("1°30°0°");
    assert_eq!(s.lines().0, "1°30′0″");
    s.apply(Dms);
    assert_eq!(s.lines().0, "3/2");
    let mut s = calc("12345");
    s.apply(Engineering(-1));
    assert_eq!(s.lines().0, "12.345 ×10^3");
    s.apply(Engineering(1));
    assert_eq!(s.lines().0, "0.012345 ×10^6");
}
#[test]
fn restart() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("anscalc-test-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let store = Storage {
        config: root.join("config"),
        state: root.join("state"),
    };
    let mut s = calc("1/3");
    s.apply(Store(0));
    s.prefs.bindings.insert("sqrt".into(), "Ctrl+J".into());
    s.history[0].pinned = true;
    store.save(&s).unwrap();
    let a = store.load();
    assert_eq!(a.ans, s.ans);
    assert_eq!(a.registers.0[0], s.ans.clone().unwrap());
    assert_eq!(a.prefs.bindings["sqrt"], "Ctrl+J");
    assert!(a.tokens.is_empty() && a.history.is_empty());
    assert_eq!(
        std::fs::metadata(&store.state)
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    s.prefs.save_history = true;
    store.save(&s).unwrap();
    let mut a = store.load();
    assert!(a.history[0].pinned);
    a.restore(0, true);
    input(&mut a, "*3");
    a.apply(Execute);
    assert_eq!(a.ans, Some(int(1)));
    a.prefs.save_history = false;
    store.save(&a).unwrap();
    assert!(store.load().history.is_empty());
    std::fs::write(&store.state, "not JSON").unwrap();
    assert!(store.load().ans.is_none());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn after_result() {
    for (key, want) in [
        (Type('3'), "3"),
        (Type('+'), "Ans+"),
        (Type('*'), "Ans*"),
        (Up, "5+5"),
        (Left, "5+5"),
        (Back, "5+5"),
        (Clear, ""),
    ] {
        let mut s = calc("5+5");
        s.apply(key);
        assert_eq!(linear(&s.tokens), want);
        assert_eq!(s.ans, Some(int(10)));
    }
}
#[test]
fn more_science() {
    for (expr, want) in [
        ("tan45", 1.),
        ("cos60", 0.5),
        ("atan1", 45.),
        ("acos0", 90.),
        ("root(3,27)", 3.),
        ("mixed(2,1,4)", 2.25),
        ("abs(-3)", 3.),
        ("exp(1)", std::f64::consts::E),
        ("cosh0", 1.),
        ("tanh0", 0.),
        ("asinh0", 0.),
        ("acosh1", 0.),
        ("atanh0", 0.),
        ("ranint(3,3)", 3.),
        ("sqrt(2)*sqrt(8)", 4.),
        ("sin(90ᵈ)", 1.),
    ] {
        let s = calc(expr);
        assert!(s.committed, "{expr}");
        assert!((s.ans.unwrap().number() - want).abs() < 1e-12, "{expr}")
    }
    let mut s = Session::default();
    s.prefs.angle = 1;
    input(&mut s, "sin(pi÷2)");
    assert_eq!(s.lines().0, "1");
    s.apply(Clear);
    s.prefs.angle = 2;
    input(&mut s, "sin100");
    assert_eq!(s.lines().0, "1");
    s.apply(Clear);
    s.apply(Type('⚄'));
    assert!(s.lines().0.is_empty());
    s.apply(Execute);
    assert!((0.0..1.).contains(&s.ans.unwrap().number()));
}
fn input(s: &mut Session, text: &str) {
    for c in text.chars() {
        s.apply(Type(c))
    }
}
fn calc(text: &str) -> Session {
    let mut s = Session::default();
    input(&mut s, text);
    s.apply(Execute);
    s
}
#[test]
fn everyday() {
    for (expr, want) in [
        ("sin(30)+sqrt(9)", "7/2"),
        ("asin(0.5)", "30"),
        ("log(2,8)", "3"),
        ("5nCr2", "10"),
        ("5!", "120"),
        ("sqrt12", "2√3"),
        ("6÷2(1+2)", "1"),
        ("2sin(30)", "1"),
        ("ln(e)", "1"),
        ("sinh(0)", "0"),
        ("200*15%", "30"),
        ("cbrt(-8)", "-2"),
        ("2e-3", "1/500"),
        ("5nPr2", "20"),
    ] {
        assert_eq!(calc(expr).lines().0, want, "{expr}");
    }
    assert_eq!(calc("sin(30)+sqrt(9)").lines().1, "3.5");
}
#[test]
fn domains() {
    for expr in ["tan90", "ln0", "70!", "asin2", "5nCr6", "atanh1"] {
        let s = calc(expr);
        assert_eq!(s.lines().0, "Math ERROR", "{expr}");
        assert!(s.ans.is_none())
    }
}
