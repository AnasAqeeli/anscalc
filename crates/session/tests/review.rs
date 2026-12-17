use session::{Action::*, Session};
fn enter(s: &mut Session, text: &str) {
    for c in text.chars() {
        s.apply(Type(c))
    }
    s.apply(Execute)
}
#[test]
fn basic() {
    for (text, want) in [
        ("2+3*4", "14"),
        ("12/3+4", "12/7"),
        ("12/3 +4", "8"),
        ("2^3", "8"),
        ("2pi", "2π"),
        ("-2^2", "-4"),
        ("3(4+5)", "27"),
        ("1/2/3", "3/2"),
        ("0.1+0.2", "3/10"),
        ("sqrt(9)+2", "5"),
    ] {
        let mut s = Session::default();
        enter(&mut s, text);
        assert_eq!(s.lines().0, want, "{text}");
    }
}
#[test]
fn mixed() {
    let mut a = Session::default();
    a.apply(Root);
    enter(&mut a, "9");
    let mut b = Session::default();
    enter(&mut b, "sqrt9");
    assert_eq!(a.tokens, b.tokens);
    assert_eq!(a.lines().0, "3");
}
#[test]
fn recovery() {
    let mut s = Session::default();
    enter(&mut s, "7");
    enter(&mut s, "1÷0");
    assert_eq!(s.cursor, 2);
    assert!(s.fault.is_some());
    s.apply(Delete);
    enter(&mut s, "2");
    assert_eq!(s.lines().0, "1/2");
    enter(&mut s, "sqrt-1");
    assert!(s.fault.is_some());
    s.apply(Clear);
    s.apply(Ans);
    s.apply(Execute);
    assert_eq!(s.lines().0, "1/2");
}
#[test]
fn preview() {
    let mut s = Session::default();
    for c in "1/2".chars() {
        s.apply(Type(c))
    }
    assert_eq!(s.lines().0, "1/2");
    assert!(s.ans.is_none());
    s.apply(Execute);
    s.apply(Swap);
    assert_eq!(s.lines().0, "0.5");
    enter(&mut s, "*2");
    assert_eq!(s.lines().0, "1");
}
