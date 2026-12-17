use session::{Action::*, *};
#[test]
fn more_roots() {
    let mut s = mode(5);
    run(&mut s, "x²+x+3/4=0");
    for (i, r) in s.sheet.roots.iter().enumerate() {
        let Value::Complex(pair) = r else { panic!() };
        assert_eq!(pair.0.number(), -0.5);
        assert!((pair.1.number() - [1., -1.][i] * 0.5_f64.sqrt()).abs() < 1e-10)
    }
    run(&mut s, "x²-2√2x+2");
    assert_eq!(answers(&s), ["√2"]);
    run(&mut s, "(x-1)³");
    assert_eq!(answers(&s), ["1"]);
    run(&mut s, "x³+1");
    assert_eq!(s.sheet.roots.len(), 3);
    run(&mut s, "x³-2");
    assert!((s.sheet.roots[0].number() - 2f64.cbrt()).abs() < 1e-10);
    run(&mut s, "x³-6x²+11x-6");
    assert_eq!(answers(&s), ["1", "3", "2"])
}
#[test]
fn rectangular() {
    let mut s = mode(6);
    s.apply(Grid(12));
    s.apply(Grid(36));
    assert!(s.paste("1\t0\t1\r\n0\t1\t-1\r\n"));
    s.apply(Grid(0));
    run(&mut s, "Trn(MatC)");
    assert_eq!(s.sheet.tsv(), "1\t0\n0\t1\n1\t-1");
    let last = s.sheet.data[3].clone();
    assert!(s.paste("MatC*MatC"));
    s.apply(Execute);
    assert_eq!(s.fault.as_ref().unwrap().message, "Dimension ERROR");
    assert_eq!(s.cursor, 4);
    assert_eq!(last, s.sheet.data[3]);
    s.apply(Clear);
    run(&mut s, "MatC*MatAns");
    assert_eq!(s.sheet.tsv(), "2\t-1\n-1\t2");
    run(&mut s, "abs(MatAns)");
    assert_eq!(s.sheet.tsv(), "2\t1\n1\t2")
}
#[test]
fn array_memory() {
    let mut s = mode(6);
    assert!(s.paste("2\t1\n1\t1"));
    s.apply(Grid(0));
    run(&mut s, "MatA³");
    assert_eq!(s.sheet.tsv(), "13\t8\n8\t5");
    s.apply(Grid(21));
    assert_eq!(s.sheet.slot, 1);
    assert_eq!(s.sheet.tsv(), "13\t8\n8\t5");
    s.apply(Clear);
    run(&mut s, "MatA²");
    assert_eq!(s.sheet.tsv(), "5\t3\n3\t2");
    run(&mut s, "+MatA");
    assert_eq!(s.sheet.tsv(), "7\t4\n4\t3");
    run(&mut s, "3*MatA-MatB");
    assert_eq!(s.sheet.tsv(), "-7\t-5\n-5\t-2");
    let last = s.sheet.data[3].clone();
    s.apply(Grid(10));
    assert!(s.paste("1\t2\n2\t4"));
    s.apply(Clear);
    assert!(s.paste("inv(MatA)"));
    s.apply(Execute);
    assert_eq!(s.fault.as_ref().unwrap().message, "Math ERROR");
    assert_eq!(s.sheet.data[3], last)
}
#[test]
fn vector_geometry() {
    let mut s = mode(8);
    assert!(s.paste("1\t2"));
    s.apply(Grid(11));
    assert!(s.paste("3\t4"));
    s.apply(Grid(12));
    s.apply(Grid(43));
    assert!(s.paste("2\t-1\t2"));
    s.apply(Clear);
    run(&mut s, "Abs(VctC)");
    assert_eq!(s.lines().0, "3");
    run(&mut s, "acos((VctA·VctB)/(abs(VctA)*abs(VctB)))");
    assert!((s.ans.as_ref().unwrap().number() - 10.305).abs() < 0.0005);
    run(&mut s, "3*VctA");
    run(&mut s, "-VctB");
    assert_eq!(s.sheet.tsv(), "0\t2");
    run(&mut s, "VctA+VctB");
    assert_eq!(s.sheet.tsv(), "4\t6");
    s.apply(Store(2));
    s.apply(Grid(43));
    assert!(s.paste("1\t2\t3"));
    s.apply(Clear);
    run(&mut s, "VctC*VctC");
    assert_eq!(s.sheet.tsv(), "0\t0\t0")
}
#[test]
fn grid_limits() {
    let mut s = mode(5);
    s.apply(Grid(1));
    for a in [
        Memory(true),
        Memory(false),
        Function("pol"),
        Function("rec"),
        Store(0),
        Type(':'),
    ] {
        s.apply(a);
        assert!(s.fault.is_some());
        assert_eq!(s.sheet.tsv(), "0\t0\t0\n0\t0\t0")
    }
    assert!(!s.paste("1\t2\t3\n4\t5"));
    assert!(!s.paste("1\t2\t3\t4"));
    assert!(s.paste("1\t2\t3\n2\t3\t4"));
    s.apply(Undo);
    assert_eq!(s.sheet.tsv(), "0\t0\t0\n0\t0\t0");
    s.apply(Redo);
    run(&mut s, "");
    assert_eq!(answers(&s), ["-1", "2"]);
    s.apply(Down);
    assert_eq!(s.lines().0, "Y = 2");
    s.apply(Execute);
    assert!(s.sheet.open);
    s.apply(Clear);
    assert_eq!(s.sheet.tsv(), "0\t0\t0\n0\t0\t0");
    s.apply(Grid(0));
    assert!(s.paste("x+y=1\n2x+2y=2"));
    s.apply(Execute);
    assert_eq!(s.fault.as_ref().unwrap().message, "Math ERROR");
    s.apply(Clear);
    assert!(s.paste("x^4=1"));
    s.apply(Execute);
    assert_eq!(s.cursor, 1)
}
fn mode(n: u8) -> Session {
    let mut s = Session::default();
    s.apply(Mode(n));
    s
}
fn run(s: &mut Session, t: &str) {
    for c in t.chars() {
        s.apply(Type(c))
    }
    s.apply(Execute);
    assert!(s.fault.is_none(), "{t}: {:?}", s.fault)
}
fn answers(s: &Session) -> Vec<String> {
    s.sheet.roots.iter().map(|v| v.display().0).collect()
}
#[test]
fn roots() {
    let mut s = mode(5);
    run(&mut s, "2x²+5x−3=0");
    assert_eq!(answers(&s), ["1/2", "-3"]);
    s.apply(Grid(3));
    assert!(s.paste("2\t5\t-3"));
    run(&mut s, "");
    assert_eq!(answers(&s), ["1/2", "-3"]);
    run(&mut s, "x³-2x²-x+2");
    assert_eq!(answers(&s), ["-1", "2", "1"]);
    run(&mut s, "x^2+1=0");
    assert_eq!(answers(&s), ["i", "-i"]);
    run(&mut s, "(x-2)^2");
    assert_eq!(answers(&s), ["2"])
}
#[test]
fn systems() {
    let mut s = mode(5);
    run(&mut s, "x+2y=3;2x+3y=4");
    assert_eq!(answers(&s), ["-1", "2"]);
    run(&mut s, "x-y+z=2\nx+y-z=0\n-x+y+z=4");
    assert_eq!(answers(&s), ["1", "2", "3"])
}
#[test]
fn matrices() {
    let mut s = mode(6);
    assert!(s.paste("2\t1\n1\t1"));
    s.apply(Clear);
    run(&mut s, "det(MatA)");
    assert_eq!(s.lines().0, "1");
    run(&mut s, "MatA*MatA⁻¹");
    assert_eq!(s.sheet.tsv(), "1\t0\n0\t1")
}
#[test]
fn vectors() {
    let mut s = mode(8);
    assert!(s.paste("1\t2"));
    s.apply(Grid(11));
    assert!(s.paste("3\t4"));
    s.apply(Clear);
    run(&mut s, "VctA·VctB");
    assert_eq!(s.lines().0, "11");
    run(&mut s, "VctA*VctB");
    assert_eq!(s.sheet.tsv(), "0\t0\t-2")
}
#[test]
fn sheets() {
    let mut s = mode(6);
    assert!(s.paste("1\t0\n0\t1"));
    assert!(!s.paste("2\t3\n4\tbad"));
    assert_eq!(s.sheet.tsv(), "1\t0\n0\t1");
    assert_eq!(s.sheet.cell, 3);
    s.apply(Type('7'));
    s.apply(Mode(1));
    s.apply(Mode(6));
    assert_eq!(s.sheet.cell, 3);
    assert_eq!(s.sheet.edit, "7")
}
