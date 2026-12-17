use session::{Action::*, *};
#[test]
fn angles_and_calc() {
    let mut s = Session::default();
    s.apply(Mode(2));
    s.prefs.angle = 1;
    assert_eq!(run(&mut s, "arg(i)"), "1/2π");
    s.prefs.angle = 2;
    assert_eq!(run(&mut s, "arg(-i)"), "-100");
    s.prefs.angle = 0;
    s.prefs.style = 2;
    assert_eq!(run(&mut s, "3-2i"), "3");
    assert_eq!(s.lines().1, "-2i");
    let z = s.ans.clone().unwrap();
    s.apply(Clear);
    input(&mut s, "A+i");
    s.workflow(false, &[z], 0);
    assert_eq!(s.lines(), ("3".into(), "-i".into()));
    assert!(s.prompts(true).is_err());
    s.prefs.style = 0;
    assert_eq!(run(&mut s, "arg(0)"), "Math ERROR");
    assert_eq!(run(&mut s, "ans+2i"), "3+i");
}
#[test]
fn replay_and_ranges() {
    let mut s = Session::default();
    s.apply(Mode(4));
    assert_eq!(run(&mut s, "-1"), "-1");
    s.apply(Radix(8));
    assert_eq!(s.lines().0, "37777777777");
    assert_eq!(run(&mut s, "7+1"), "00000000010");
    s.apply(Radix(16));
    assert_eq!(run(&mut s, "7FFFFFFF+1"), "Math ERROR");
    assert_eq!(s.ans, Some(int(8)));
    s.apply(Up);
    assert_eq!(s.radix(), 8);
    s.apply(Execute);
    assert_eq!(s.lines().0, "00000000010");
    s.apply(Radix(2));
    assert_eq!(run(&mut s, "1000000000000000"), "1000000000000000");
    s.apply(Radix(10));
    assert_eq!(s.lines().0, "-32768");
    s.apply(Mode(1));
    s.restore(0, false);
    assert_eq!(s.mode(), 4);
    assert_eq!(s.radix(), 2);
    assert_eq!(run(&mut s, "10/0"), "Math ERROR");
    assert_eq!(s.cursor, 3);
}
fn input(s: &mut Session, t: &str) {
    for c in t.chars() {
        s.apply(Type(c))
    }
}
fn run(s: &mut Session, t: &str) -> String {
    s.apply(Clear);
    input(s, t);
    s.apply(Execute);
    s.lines().0
}
#[test]
fn complex() {
    let mut s = Session::default();
    s.apply(Mode(2));
    for (t, r) in [
        ("(2+6i)/(2i)", "3-i"),
        ("2∠45", "√2+√2i"),
        ("arg(-1)", "180"),
        ("conjg(2+3i)", "2-3i"),
        ("abs(1+i)", "√2"),
        ("(1-i)⁻¹", "1/2+1/2i"),
        ("(1+i)²+(1-i)²", "0"),
        ("i³", "-i"),
        ("1/0i", "Math ERROR"),
    ] {
        assert_eq!(run(&mut s, t), r, "{t}")
    }
}
#[test]
fn formats() {
    let mut s = Session::default();
    s.apply(Mode(2));
    input(&mut s, "1+i");
    s.apply(Format(true));
    s.apply(Execute);
    assert_eq!(s.lines().0, "√2∠45");
    assert_eq!(run(&mut s, "1+i"), "1+i");
    s.prefs.polar = true;
    s.apply(Format(false));
    assert_eq!(s.lines().0, "1+i");
    assert_eq!(run(&mut s, "2∠405"), "2∠45");
}
#[test]
fn bases() {
    let mut s = Session::default();
    s.apply(Mode(4));
    assert_eq!(run(&mut s, "15*37"), "555");
    for (n, r) in [
        (16, "0000022B"),
        (2, "0000001000101011"),
        (8, "00000001053"),
        (10, "555"),
    ] {
        s.apply(Radix(n));
        assert_eq!(s.lines().0, r)
    }
    for (t, r) in [
        ("d10+h10+b10+o10", "36"),
        ("-7/2", "-3"),
        ("2147483648", "Math ERROR"),
        ("-2147483648", "-2147483648"),
        ("hFFFFFFFF", "-1"),
        ("1.5", "Syntax ERROR"),
        ("2^3", "Syntax ERROR"),
    ] {
        assert_eq!(run(&mut s, t), r, "{t}")
    }
}
#[test]
fn logic() {
    let mut s = Session::default();
    s.apply(Mode(4));
    s.apply(Radix(2));
    for (t, r) in [
        ("1010and1100", "0000000000001000"),
        ("1011or11010", "0000000000011011"),
        ("1010xor1100", "0000000000000110"),
        ("1111xnor101", "1111111111110101"),
        ("Not(1010)", "1111111111110101"),
        ("Neg(101101)", "1111111111010011"),
        ("2", "Syntax ERROR"),
        ("0111111111111111+1", "Math ERROR"),
    ] {
        assert_eq!(run(&mut s, t), r, "{t}")
    }
}
#[test]
fn resume() {
    let mut s = Session::default();
    input(&mut s, "12/");
    let d = (s.tokens.clone(), s.cursor);
    s.apply(Mode(2));
    run(&mut s, "2+i");
    s.apply(Mode(4));
    run(&mut s, "555");
    s.apply(Mode(2));
    assert_eq!(s.lines().0, "2+i");
    assert_eq!(s.ans, Some(int(555)));
    s.apply(Mode(1));
    assert_eq!((s.tokens.clone(), s.cursor), d);
    input(&mut s, "3");
    s.apply(Execute);
    assert_eq!(s.lines().0, "4")
}
