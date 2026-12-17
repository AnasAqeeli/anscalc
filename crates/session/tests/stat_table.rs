use session::{Action::*, *};
#[test]
fn models() {
    for k in 2..=8 {
        let f = |x: f64| match k {
            2 => 1. + 2. * x,
            3 => x * x + 1.,
            4 => 1. + 2. * x.ln(),
            5 => 2. * (0.5 * x).exp(),
            6 => 2. * 3f64.powf(x),
            7 => 2. * x.powi(3),
            _ => 1. + 2. / x,
        };
        let data = (1..=4)
            .map(|i| format!("{i}\t{}\t{i}", f(i as f64)))
            .collect::<Vec<_>>()
            .join("\n");
        let mut s = stat(k, true, &data);
        check(&mut s, "yhat(5)", f(5.), 1e-9);
        check(&mut s, &format!("xhat({})", f(5.)), 5., 1e-9);
        if k == 3 {
            check(&mut s, "xhat2(26)", -5., 1e-9);
            check(&mut s, "c", 1., 1e-9)
        }
        if k == 6 {
            check(&mut s, "b", 3., 1e-9)
        }
    }
}
#[test]
fn limits() {
    for (k, f, n, row) in [
        (1, false, 80, "1"),
        (1, true, 40, "2\t1"),
        (2, false, 40, "1\t2"),
        (2, true, 26, "1\t2\t3"),
    ] {
        let mut s = stat(k, f, &vec![row; n].join("\n"));
        s.apply(Grid(60));
        assert_eq!(s.sheet.table().len(), n);
        assert!(!s.paste(&vec![row; n + 1].join("\n")));
        let old = s.sheet.tsv();
        assert!(!s.paste("5\nbad"));
        assert_eq!(s.sheet.tsv(), old);
        s.apply(Grid(62));
        assert_eq!(s.sheet.table().len(), n - 1);
        s.apply(Grid(61));
        assert_eq!(s.sheet.table().len(), n);
        s.apply(Grid(63));
        assert!(s.sheet.table().is_empty());
        s.apply(Undo);
        assert_eq!(s.sheet.table().len(), n)
    }
}
#[test]
fn resume_all() {
    let mut s = stat(1, false, "1\n3");
    check(&mut s, "mean", 2., 1e-10);
    s.apply(Grid(60));
    s.apply(Down);
    s.apply(Type('9'));
    for n in 1..=8 {
        if n != 3 {
            s.apply(Mode(n));
            assert_eq!(s.mode(), n);
            s.apply(Type('5'))
        }
    }
    s.apply(Mode(3));
    assert_eq!(s.sheet.cell, 1);
    assert_eq!(s.sheet.edit, "9");
    s.apply(Mode(1));
    s.restore(0, false);
    assert_eq!(s.mode(), 3);
    assert_eq!(linear(&s.tokens), "mean");
    s.apply(Execute);
    assert_eq!(s.lines().0, "2");
    s.apply(Mode(7));
    assert_eq!(linear(&s.tokens), "5")
}
#[test]
fn domains() {
    for (k, d) in [
        (2, "1\t2\n1\t3"),
        (4, "0\t2\n1\t3"),
        (5, "1\t0\n2\t3"),
        (7, "1\t-1\n2\t3"),
        (8, "0\t1\n1\t3"),
    ] {
        let mut s = stat(k, false, d);
        s.apply(Type('a'));
        s.apply(Execute);
        assert_eq!(s.fault.unwrap().message, "Math ERROR");
        assert!(s.ans.is_none())
    }
}
#[test]
fn paired() {
    let mut s = stat(2, false, "1\t2\n2\t4");
    for (e, v) in [
        ("sumy", 6.),
        ("sumy2", 20.),
        ("sumx3", 9.),
        ("sumx4", 17.),
        ("sumxy", 10.),
        ("sumx2y", 18.),
        ("meany", 3.),
        ("sigmay", 1.),
        ("sy", 2f64.sqrt()),
        ("miny", 2.),
        ("maxy", 4.),
    ] {
        check(&mut s, e, v, 1e-10)
    }
}
fn mode(n: u8) -> Session {
    let mut s = Session::default();
    s.apply(Mode(n));
    assert_eq!(s.mode(), n);
    s
}
fn stat(k: u8, freq: bool, data: &str) -> Session {
    let mut s = mode(3);
    if freq {
        s.apply(Grid(59))
    }
    s.apply(Grid(50 + k));
    assert!(s.paste(data));
    s.apply(Grid(0));
    s
}
fn check(s: &mut Session, e: &str, x: f64, tol: f64) {
    s.apply(Clear);
    assert!(s.paste(e));
    s.apply(Execute);
    assert!(s.fault.is_none(), "{e}: {:?}", s.fault);
    let a = s.displayed().unwrap().number();
    assert!((a - x).abs() < tol, "{e}: {a} vs {x}")
}
#[test]
fn weighted() {
    let mut s = stat(1, true, "1\t1\n2\t2\n3\t3\n4\t2\n5\t1");
    for (e, x) in [
        ("mean", 3.),
        ("n", 9.),
        ("sumx", 27.),
        ("sumx2", 93.),
        ("sigmax", 1.154700538),
        ("sx", 1.5f64.sqrt()),
        ("minx", 1.),
        ("maxx", 5.),
    ] {
        check(&mut s, e, x, 5e-10)
    }
}
#[test]
fn fits() {
    let mut s = stat(2, false, "20\t3150\n110\t7310\n200\t8800\n290\t9310");
    check(&mut s, "r", 0.923, 0.0005);
    s.apply(Grid(54));
    s.apply(Grid(0));
    for (e, v) in [
        ("r", 0.998),
        ("a", -3857.984),
        ("b", 2357.532),
        ("xhat(-130)", 4.861),
    ] {
        check(&mut s, e, v, 0.0005)
    }
}
#[test]
fn normal() {
    let mut s = stat(
        1,
        true,
        "0\t1\n1\t2\n2\t1\n3\t2\n4\t2\n5\t2\n6\t3\n7\t4\n9\t2\n10\t1",
    );
    check(&mut s, "t(3)", -0.762, 0.0005);
    check(&mut s, "p(t(3))", 0.223, 0.0005);
    check(&mut s, "q(1)", 0.34134474606854, 1e-12);
    check(&mut s, "r(1)", 0.15865525393146, 1e-12)
}
fn range(s: &mut Session, v: &str) {
    s.apply(Execute);
    assert!(s.paste(v));
    s.apply(Grid(0))
}
#[test]
fn tabulate() {
    let mut s = mode(7);
    s.apply(Type('X'));
    s.apply(Square);
    s.apply(Type('+'));
    s.apply(Type('1'));
    s.apply(Fraction);
    s.apply(Type('2'));
    range(&mut s, "-1\t1\t0.5");
    assert_eq!(
        s.sheet
            .table()
            .iter()
            .map(|r| r[1].number())
            .collect::<Vec<_>>(),
        [1.5, 0.75, 0.5, 0.75, 1.5]
    );
    assert_eq!(s.registers.0[6], int(1));
    assert!(!s.paste("2"));
    s.apply(Clear);
    assert!(!s.tokens.is_empty())
}
#[test]
fn capacity() {
    let mut s = mode(7);
    s.apply(Type('X'));
    range(&mut s, "1\t30\t1");
    assert_eq!(s.sheet.table().len(), 30);
    s.apply(Clear);
    range(&mut s, "1\t31\t1");
    assert_eq!(s.fault.unwrap().message, "Insufficient MEM");
    assert_eq!(s.registers.0[6], int(30))
}
