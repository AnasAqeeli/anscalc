use session::{Action::*, *};
fn entry(text: &str) -> Session {
    let mut s = Session::default();
    s.prefs.angle = 1;
    for c in text.chars() {
        s.apply(Type(c))
    }
    s
}
fn check(s: &Session, x: f64) {
    assert!(s.committed, "{} {:?}", linear(&s.tokens), s.fault);
    let n = s.ans.as_ref().unwrap().number();
    assert!((n - x).abs() < 1e-9 * x.abs().max(1e-60), "{n} != {x}")
}
#[test]
fn visual_bounds() {
    let mut s = entry("sum");
    s.apply(Type('5'));
    assert!(s.jump_field(false));
    s.apply(Type('1'));
    assert!(s.jump_field(false));
    s.apply(Type('X'));
    assert_eq!(linear(&s.tokens), "sum(X,1,5)");
    s.apply(Execute);
    check(&s, 15.)
}
#[test]
fn named_constant() {
    let mut s = entry("speedoflight");
    assert_eq!(s.tokens, [Token::Literal(Value::Approx(299792458.))]);
    s.apply(Execute);
    check(&s, 299792458.)
}
#[test]
fn calculus() {
    for (text, x) in [
        ("int(cos(X),0,pi/2)", 1.),
        ("diff(3X²-5X+2,2)", 7.),
        ("sum(X+1,1,5)", 20.),
    ] {
        let mut s = entry(text);
        assert_eq!(s.lines().0, "");
        s.apply(Execute);
        check(&s, x)
    }
}
#[test]
fn catalog() {
    for (text, x) in [
        ("const(28)", 299792458.),
        ("conv(-31,38)", -23.8),
        ("conv(5,02)", 5. / 2.54),
    ] {
        let mut s = entry(text);
        s.apply(Execute);
        check(&s, x)
    }
}
#[test]
fn roots() {
    for seed in [-2, 2] {
        let mut s = entry("X^2=9");
        s.workflow(true, &[int(seed)], 0);
        check(&s, 3. * (seed as f64).signum())
    }
}
#[test]
fn substitute() {
    let mut s = entry("3A+B");
    s.workflow(false, &[int(5), int(10)], 0);
    check(&s, 25.);
    s.workflow(false, &[int(7), int(20)], 0);
    check(&s, 41.)
}

#[test]
fn line_io_and_domains() {
    for (text, want) in [
        ("diff(3X²-5X+2,2,1e-12)", 7.),
        ("int(X²,0,3,1e-12)", 9.),
        ("int(X²,3,0)", -9.),
        ("sum(X²,-2,2)", 10.),
        ("int(sqrt(X),0,1)", 2. / 3.),
    ] {
        let mut s = Session::default();
        s.prefs.style = 2;
        for c in text.chars() {
            s.apply(Type(c))
        }
        s.apply(Execute);
        check(&s, want)
    }
    for text in [
        "sum(X,1.1,3)",
        "sum(X,1,10000000000)",
        "sum(X,3,2)",
        "int(sum(X,0,1),0,1)",
        "diff(X,pol(3,4))",
        "int(X,0,1,0.1)",
        "sum(X,,5)",
        "const(41)",
        "conv(5,0)",
    ] {
        let mut s = entry(text);
        s.ans = Some(int(7));
        s.apply(Execute);
        assert!(s.fault.is_some(), "{text}");
        assert!(s.history.is_empty());
        assert_eq!(s.ans, Some(int(7)));
        assert_eq!(s.registers.0[6], int(0))
    }
}
#[test]
fn parameters_and_recovery() {
    let mut s = entry("Y=X+5,Y");
    assert_eq!(s.prompts(true).unwrap(), ['X', 'Y']);
    s.workflow(true, &[int(4), int(1)], 0);
    check(&s, 9.);
    assert_eq!(s.lines().0, "Y = 9");
    assert!(s.solution.unwrap().1.abs() < 1e-9);
    let mut s = entry("X²-9");
    s.workflow(true, &[int(-1)], 0);
    check(&s, -3.);
    let mut s = entry("Y=AX²+B");
    assert_eq!(s.prompts(true).unwrap(), ['Y', 'A', 'B', 'X']);
    s.workflow(true, &[int(0), int(1), int(-2), int(1)], 0);
    check(&s, 2f64.sqrt());
    for t in [
        "int(X,0,1)",
        "diff(X,0)",
        "sum(X,1,5)",
        "pol(X,1)",
        "rec(X,1)",
        "(X+2",
        "Y=3",
    ] {
        assert!(entry(t).prompts(true).is_err(), "{t}")
    }
    let mut s = entry("X²+1=0");
    s.ans = Some(int(7));
    s.workflow(true, &[int(0)], 0);
    assert_eq!(s.fault.unwrap().message, "Can't Solve");
    assert_eq!(s.ans, Some(int(7)));
    let mut s = entry("X³-2X+2");
    s.workflow(true, &[int(0)], 0);
    assert!(s.resume.is_some());
    assert!(s.history.is_empty());
    s.workflow(true, &[int(0)], 7);
    assert!(s.fault.is_some());
    let mut s = entry("A=B+C");
    s.workflow(false, &[int(2), int(3)], 0);
    check(&s, 5.);
    assert_eq!(s.registers.0[0], int(5));
    let mut s = entry("X+Y:X(X+Y)");
    s.workflow(false, &[int(2), int(3)], 0);
    check(&s, 5.);
    assert!(s.disp);
    s.apply(Execute);
    check(&s, 10.);
    assert_eq!(s.history.len(), 2);
}
#[test]
fn all_codes() {
    // 10 significant digits, CODATA 2014. Code 26 uses 273.15 K / 100 kPa.
    let values = [
        1.672621898e-27,
        1.674927471e-27,
        9.10938356e-31,
        1.883531594e-28,
        5.291772107e-11,
        6.62607004e-34,
        5.050783699e-27,
        9.274009994e-24,
        1.0545718e-34,
        0.007297352566,
        2.817940323e-15,
        2.426310237e-12,
        267522190.,
        1.321409854e-15,
        1.319590905e-15,
        10973731.57,
        1.66053904e-27,
        1.410606787e-26,
        -9.28476462e-24,
        -9.662365e-27,
        -4.49044826e-26,
        96485.33289,
        1.602176621e-19,
        6.022140857e23,
        1.38064852e-23,
        0.022710947,
        8.3144598,
        299792458.,
        3.74177179e-16,
        0.0143877736,
        5.670367e-8,
        8.854187818e-12,
        1.256637061e-6,
        2.067833831e-15,
        9.80665,
        0.00007748091731,
        376.7303135,
        273.15,
        6.67408e-11,
        101325.,
    ];
    for (i, v) in values.into_iter().enumerate() {
        let mut s = entry("");
        s.apply(Catalog(false, i + 1));
        s.apply(Execute);
        check(&s, v);
        assert_eq!(s.tokens, entry(CONSTANT_NAMES[i]).tokens);
        let mut by_code = entry(&format!("const({:02})", i + 1));
        by_code.apply(Execute);
        check(&by_code, v)
    }
    let pairs = [
        ("12", "30.48"),
        ("10", "3.048"),
        ("100", "91.44"),
        ("5", "8.04672"),
        ("2", "3704"),
        ("1", "4046.8564224"),
        ("2", "7.570823568"),
        ("10", "45.4609"),
        ("1", "30856775814914.0"),
        ("90", "25"),
        ("16", "453.59237"),
        ("100", "45.359237"),
        ("2", "202650"),
        ("10", "1333.22387415"),
        ("100", "74.569987158"),
        ("2", "196133"),
        ("10", "98.0665"),
        ("10", "68.94757293"),
        ("212", "100"),
        ("418.58", "100"),
    ];
    for (i, (a, b)) in pairs.into_iter().enumerate() {
        for (code, from, to) in [(2 * i + 1, a, b), (2 * i + 2, b, a)] {
            let mut s = entry(from);
            s.apply(Catalog(true, code));
            s.apply(Execute);
            check(&s, to.parse().unwrap());
            assert_eq!(s.tokens, entry(&format!("conv({from},{code:02})")).tokens)
        }
    }
}
