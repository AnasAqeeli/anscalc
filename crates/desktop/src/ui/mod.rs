use crate::{Calculator, Cap, Glyph};
use session::{Action, Action::*, Session, Token};
use slint::{ComponentHandle, Timer, TimerMode, platform::Key, winit_030::WinitWindowAccessor};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};
mod layout;
mod panel;
mod registry;
mod sky;
const LABELS: &str = "SHIFT ALPHA MODE ON CALC ∫ x⁻¹ logₐ ↑ ← → ↓ □⁄□ √ x² xʸ log ln (−) °′″ hyp sin cos tan RCL ENG ( ) S⇔D M+ 7 8 9 DEL AC 4 5 6 × ÷ 1 2 3 + − 0 . ×10ˣ Ans =";
const HINTS: &str = "_ _ SETUP _ SOLVE d/dx x! Σ _ _ _ _ mixed ∛ x³ ʸ√ 10ˣ eˣ ∠ ← Abs asin acos atan STO ← % , mix⇔imp M− CONST CONV CLR INS OFF MATRIX VECTOR _ nPr nCr STAT CMPLX BASE Pol Rec Rnd Ran# π DRG▶ ≈";
fn caps(mode: u8) -> Vec<Cap> {
    LABELS
        .split_whitespace()
        .zip(HINTS.split_whitespace())
        .enumerate()
        .map(|(i, (label, h))| {
            let (left, top, w, height) = match i {
                0..=7 => (
                    [15., 77., 258., 320.][i % 4],
                    257. + 54. * (i / 4) as f32,
                    57.,
                    32.,
                ),
                8..=11 => (
                    [178., 143., 213., 178.][i - 8],
                    [243., 277., 277., 310.][i - 8],
                    36.,
                    32.,
                ),
                12..=29 => (
                    15. + 61.2 * ((i - 12) % 6) as f32,
                    365. + 53. * ((i - 12) / 6) as f32,
                    56.,
                    32.,
                ),
                _ => (
                    15. + 73.4 * ((i - 30) % 5) as f32,
                    520. + 52. * ((i - 30) / 5) as f32,
                    68.4,
                    35.,
                ),
            };
            let alpha = match i {
                4 => "=",
                5 => ":",
                18..=23 => ["A", "B", "C", "D", "E", "F"][i - 18],
                27 => "X",
                28 => "Y",
                29 => "M",
                46 => "RanInt#",
                47 => "e",
                _ => "",
            };
            let label = match (mode, i) {
                (2, 25) => "i",
                (4, 14..=17) => ["DEC", "HEX", "BIN", "OCT"][i - 14],
                (4, 18..=23) => alpha,
                _ => label,
            };
            let (h, alpha) = if mode == 4 && (14..=23).contains(&i) {
                ("_", "")
            } else {
                (h, alpha)
            };
            Cap {
                label: label.into(),
                hint: if h == "_" { "" } else { h }.into(),
                alpha: alpha.into(),
                left,
                top,
                w,
                h: height,
                active: true,
            }
        })
        .collect()
}
fn grid_offset(s: &Session) -> usize {
    if !s.sheet.open {
        return 0;
    }
    let n = s.columns();
    (s.sheet.cell / n)
        .saturating_sub(1)
        .min(s.grid_rows().saturating_sub(3))
        * n
}
fn update(app: &Calculator, s: &Session) {
    let g = &s.sheet;
    if g.open {
        let t = g.table();
        let n = s.columns();
        let start = grid_offset(s);
        let k = g.cell;
        let labels = match (s.mode(), t.len(), n) {
            (3, _, _) if g.model == 1 => "X FREQ",
            (3, _, _) => "X Y FREQ",
            (7, _, 3) => "Start End Step",
            (7, _, _) => "X f(X)",
            (5, 1, 3) => "x² x constant",
            (5, 1, _) => "x³ x² x constant",
            (5, 2, _) => "X Y =",
            (5, 3, _) => "X Y Z =",
            (8, _, _) => "X Y Z",
            _ => "A B C",
        };
        let heads: Vec<slint::SharedString> =
            labels.split_whitespace().take(n).map(Into::into).collect();
        let display = |i: usize| {
            t.get(i / n)
                .map_or_else(|| "—".to_owned(), |r| s.cell_text(&r[i % n]))
        };
        let cells: Vec<slint::SharedString> = (start..start + s.grid_rows().min(3) * n)
            .map(|i| {
                if i == k && !g.edit.is_empty() {
                    format!("{}│", g.edit).into()
                } else {
                    display(i).into()
                }
            })
            .collect();
        let value = if let Some(e) = &s.fault {
            e.message.to_owned()
        } else if g.edit.is_empty() {
            display(k)
        } else {
            let tail = g
                .edit
                .chars()
                .skip(g.edit.chars().count().saturating_sub(21))
                .collect::<String>();
            format!("{tail}│")
        };
        app.set_headings(heads.as_slice().into());
        app.set_cells(cells.as_slice().into());
        app.set_active_cell((k - start) as i32);
        app.set_sheet_title(
            match s.mode() {
                3 => format!(
                    "{}   {}/{}",
                    [
                        "",
                        "1-VAR",
                        "A+BX",
                        "Quadratic",
                        "ln X",
                        "Ae^BX",
                        "AB^X",
                        "AX^B",
                        "A+B/X"
                    ][g.model as usize],
                    t.len(),
                    80 / n
                ),
                7 if g.slot == 3 => format!("Row {} / {}", k / n + 1, t.len()),
                7 => "Range".to_owned(),
                _ => format!("{}   {}×{}", g.name(s.mode()), t.len(), n),
            }
            .into(),
        );
        app.set_sheet_action(
            if s.mode() == 7 {
                if g.slot == 3 { "Back" } else { "Run" }
            } else if s.mode() == 5 {
                if g.edit.is_empty() { "Solve" } else { "Next" }
            } else {
                "Done"
            }
            .into(),
        );
        app.set_cell_detail(
            format!(
                "{}{}   ·   {value}",
                (b'A' + (k % n) as u8) as char,
                k / n + 1
            )
            .into(),
        );
    } else {
        app.set_cells(Default::default())
    }
    let (a, b) = s.lines();
    app.set_output_size((516. / a.chars().count().max(1) as f32).clamp(13., 29.));
    app.set_answer(a.into());
    app.set_detail(b.into());
    app.set_committed(s.committed);
    app.set_shifted(s.shifted);
    app.set_error(s.fault.is_some());
    app.set_expression(session::linear(&s.tokens).into());
    app.set_formula(layout::formula(s).as_slice().into());
}
// A fixed aspect keeps tiling compositors from adding empty rows or columns.
// Fit the whole casing on smaller monitors, including after a monitor change.
fn fit_window(app: &Calculator) {
    let window = app.window();
    if let Some(Some(monitor)) = window.with_winit_window(|w| w.current_monitor()) {
        let size = monitor
            .size()
            .to_logical::<f32>(window.scale_factor().into());
        let available = ((size.width - 32.) / 609.).min((size.height - 64.) / 1149.);
        let fit = if app.get_expanded() {
            available
        } else {
            available.min(1.)
        };
        if fit > 0. && app.get_fit() != fit {
            app.set_fit(fit);
        }
    }
}
fn manage(app: &Calculator, i: i32) {
    let w = app.window();
    match i {
        0 => w.set_minimized(true),
        1 => {
            app.set_expanded(!app.get_expanded());
            fit_window(app);
        }
        2 => {
            let _ = app.hide();
        }
        _ => (),
    }
}
pub fn run() -> Result<(), slint::PlatformError> {
    use slint::winit_030::{
        EventResult,
        winit::event::{ElementState, MouseButton, WindowEvent},
    };
    let app = Calculator::new()?;
    // The compositor may consume the release. Intercept the initiating press
    // before Slint records a pressed button or grabs the pointer for a TouchArea.
    let weak = app.as_weak();
    let mut cursor = None;
    let benchmark = std::env::args().nth(1).as_deref() == Some("--benchmark");
    let mut drawn = false;
    let mut focused = false;
    let mut pending = benchmark;
    app.window().on_winit_window_event(move |window, event| {
        if pending {
            match event {
                WindowEvent::RedrawRequested => drawn = true,
                WindowEvent::Focused(f) => focused = *f,
                _ => (),
            }
            if drawn && focused {
                pending = false;
                let weak = weak.clone();
                Timer::single_shot(Duration::ZERO, move || probe(&weak.unwrap()));
            }
        }
        match event {
            WindowEvent::CursorMoved { position, .. } => cursor = Some(*position),
            WindowEvent::CursorLeft { .. } => cursor = None,
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                if let (Some(pos), Some(app)) = (cursor, weak.upgrade()) {
                    let p = pos.to_logical::<f32>(window.scale_factor() as f64);
                    if app.invoke_drag_hit(p.x, p.y) {
                        window.with_winit_window(|w| {
                            let _ = w.drag_window();
                        });
                        return EventResult::PreventDefault;
                    }
                }
            }
            _ => (),
        }
        EventResult::Propagate
    });
    app.set_caps(caps(1).as_slice().into());
    let state = Rc::new(RefCell::new(panel::Desktop::new(
        benchmark || std::env::args().nth(1).as_deref() == Some("--smoke-test"),
    )));
    state.borrow_mut().render(&app);
    let weak = app.as_weak();
    app.on_manage(move |i| manage(&weak.unwrap(), i));
    let click = state.clone();
    let fields = state.clone();
    let weak = app.as_weak();
    app.on_focus_slot(move |slot| {
        let app = weak.unwrap();
        app.set_control(-1);
        let mut d = fields.borrow_mut();
        d.focus_slot(slot as usize);
        d.render(&app)
    });
    let weak = app.as_weak();
    app.on_press(move |i| {
        let app = weak.unwrap();
        let mut d = click.borrow_mut();
        d.press(&app, i as usize);
        d.render(&app);
    });
    let select = state.clone();
    let weak = app.as_weak();
    app.on_select_row(move |i, k| {
        let app = weak.unwrap();
        let mut d = select.borrow_mut();
        d.select(&app, i, k);
        d.render(&app)
    });
    let weak = app.as_weak();
    let jobs = state.clone();
    let poll = Timer::default();
    let window = app.as_weak();
    poll.start(TimerMode::Repeated, Duration::from_millis(8), move || {
        let mut d = jobs.borrow_mut();
        if d.poll()
            && let Some(app) = window.upgrade()
        {
            d.render(&app)
        }
    });
    let input_state = state.clone();
    app.on_input(move |text, ctrl, shift, alt, repeat| {
        let app = weak.unwrap();
        let mut d = input_state.borrow_mut();
        for c in text.chars() {
            d.input(&app, c, ctrl, shift, alt, repeat);
        }
        d.render(&app);
    });
    let start = Instant::now();
    let mut sky = sky::Sky::new();
    app.set_panorama(sky.frame(0., app.window().size().width));
    let clock = Timer::default();
    let weak = app.as_weak();
    clock.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        if let Some(app) = weak.upgrade() {
            app.set_panorama(sky.frame(start.elapsed().as_secs_f64(), app.window().size().width))
        }
    });
    let monitor_timer = Timer::default();
    let weak = app.as_weak();
    monitor_timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        if let Some(app) = weak.upgrade() {
            fit_window(&app);
        }
    });
    if std::env::args().nth(1).as_deref() == Some("--smoke-test") {
        let weak = app.as_weak();
        Timer::single_shot(Duration::from_millis(400), move || {
            if std::env::var_os("ANSCALC_SKY_CHECK").is_some() {
                check_sky(&weak.unwrap());
            } else {
                smoke(&weak.unwrap(), &state)
            }
        });
    }
    app.run()
}
// Compare the sky alone, excluding the logo, hover controls and display.
fn check_sky(app: &Calculator) {
    use slint::platform::WindowEvent as E;
    let other = Calculator::new().unwrap();
    let previous = std::rc::Rc::new(std::cell::RefCell::new(Vec::<u8>::new()));
    for step in 0..=10 {
        let previous = previous.clone();
        let app = app.clone_strong();
        let other = other.clone_strong();
        Timer::single_shot(Duration::from_millis(step * 500), move || {
            let w = app.window();
            let focused = w.with_winit_window(|win| win.has_focus()).unwrap();
            assert_eq!(focused, step <= 6);
            if let Some(&c) = ['2', '+', '2', Key::Return.into()].get(step as usize) {
                let text = slint::SharedString::from(c.to_string());
                w.dispatch_event(E::KeyPressed { text: text.clone() });
                w.dispatch_event(E::KeyReleased { text });
            }
            let shot = w.take_snapshot().unwrap();
            let width = shot.width() as usize;
            let sky: Vec<_> = shot
                .as_slice()
                .chunks_exact(width)
                .take(width / 12)
                .flat_map(|row| &row[width / 3..width * 2 / 3])
                .map(|p| p.r)
                .collect();
            let mut last = previous.borrow_mut();
            if step > 0 {
                assert_eq!(sky.len(), last.len());
                let changed = sky
                    .iter()
                    .zip(last.iter())
                    .filter(|(a, b)| a.abs_diff(**b) > 12)
                    .count();
                println!("step={step} focused={focused} changed={changed}");
                assert!(changed > 10);
            }
            *last = sky;
            if step == 6 {
                other.show().unwrap();
            } else if step == 10 {
                assert_eq!(app.get_answer(), "4");
                println!("PASS sky");
                slint::quit_event_loop().unwrap();
            }
        });
    }
}
fn probe(app: &Calculator) {
    use slint::platform::WindowEvent as E;
    use std::io::Write;
    let w = app.window();
    let key = |c: char| {
        let text = slint::SharedString::from(c.to_string());
        w.dispatch_event(E::KeyPressed { text: text.clone() });
        w.dispatch_event(E::KeyReleased { text });
    };
    println!("READY {}", w.scale_factor());
    std::io::stdout().flush().unwrap();
    for c in ['2', '+', '2', Key::Return.into()] {
        let start = Instant::now();
        key(c);
        let dispatch = start.elapsed();
        w.take_snapshot().unwrap();
        println!(
            "KEY {} {}",
            dispatch.as_micros(),
            start.elapsed().as_micros()
        );
    }
    assert_eq!(app.get_answer(), "4");
    "sum(X,1,9999999999)".chars().for_each(key);
    key(Key::Return.into());
    assert!(app.get_suggestion().contains("cancel"));
    let start = Instant::now();
    key(Key::Escape.into());
    w.take_snapshot().unwrap();
    assert!(!app.get_suggestion().contains("cancel"));
    println!("CANCEL {}", start.elapsed().as_micros());
    app.hide().unwrap();
}
fn smoke(app: &Calculator, state: &RefCell<panel::Desktop>) {
    use slint::platform::{PointerEventButton, WindowEvent as E};
    let w = app.window();
    let actual = w.size().to_logical(w.scale_factor());
    println!("Window: {actual:?}");
    assert!((actual.width - 609. * app.get_fit()).abs() < 2.);
    assert!((actual.height - 1149. * app.get_fit()).abs() < 2.);
    let key = |c: char| {
        let text = slint::SharedString::from(c.to_string());
        w.dispatch_event(E::KeyPressed { text: text.clone() });
        w.dispatch_event(E::KeyReleased { text });
    };
    let click = |x: f32, y: f32| {
        let size = w.size().to_logical(w.scale_factor());
        let u = (size.width / 382.).min(size.height / 720.);
        let position = slint::LogicalPosition::new(
            size.width / 2. + (x - 196.) * u,
            size.height / 2. + (y - 360.) * u,
        );
        let button = PointerEventButton::Left;
        w.dispatch_event(E::PointerMoved { position });
        w.dispatch_event(E::PointerPressed { position, button });
        w.dispatch_event(E::PointerReleased { position, button });
    };
    let check = |want: &str| {
        assert_eq!(app.get_answer().as_str(), want);
        assert!(app.get_committed());
        println!("PASS {want}")
    };
    let ctrl = |c: char| {
        let text = slint::SharedString::from(char::from(Key::Control).to_string());
        w.dispatch_event(E::KeyPressed { text: text.clone() });
        key(c);
        w.dispatch_event(E::KeyReleased { text });
    };
    if let Ok(phase) = std::env::var("ANSCALC_RESTART_CHECK") {
        use slint::Model;
        assert!(app.get_answer().is_empty());
        assert!(app.get_status().contains('R'));
        ctrl('h');
        if phase == "default" {
            assert_eq!(app.get_rows().row_count(), 0);
            key(Key::Escape.into());
            "ans".chars().for_each(key);
            key(Key::Return.into());
            check("7");
            ctrl('j');
            key('9');
            key(Key::Return.into());
            check("3");
            ctrl(',');
            "save history".chars().for_each(key);
            key(Key::Return.into());
            key(Key::Escape.into());
            ctrl('h');
            ctrl('p');
        } else {
            assert_eq!(app.get_rows().row_count(), 2);
            assert!(app.get_rows().row_data(0).unwrap().title.starts_with('★'));
            key(Key::Return.into());
            assert_eq!(app.get_answer(), "3");
        }
        println!("PASS restart: {phase}");
        app.hide().unwrap();
        return;
    }
    for (input, expected) in [
        ("2+3*4", "14"),
        ("12/3+4", "12/7"),
        ("12/3 +4", "8"),
        ("2^3", "8"),
        ("sqrt9", "3"),
        ("pi", "π"),
    ] {
        input.chars().for_each(key);
        key(Key::Return.into());
        check(expected)
    }
    // Model a compositor taking the release during an interactive move.
    let position = slint::LogicalPosition::new(actual.width / 3., actual.height / 24.);
    assert!(app.invoke_drag_hit(position.x, position.y));
    assert!(!app.invoke_drag_hit(actual.width * 0.93, position.y));
    assert!(!app.invoke_drag_hit(position.x, actual.height / 2.));
    w.dispatch_event(E::PointerMoved { position });
    w.dispatch_event(E::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    for (x, y) in [
        (121., 641.),
        (266., 641.),
        (196., 641.),
        (266., 589.),
        (48., 589.),
        (344., 693.),
    ] {
        click(x, y)
    }
    check("14");
    println!("PASS first keypad click after header press without release");
    click(102., 380.);
    key('9');
    key(Key::Return.into());
    check("3");
    click(40., 270.);
    click(196., 693.);
    click(344., 693.);
    check("π");
    key(Key::Tab.into());
    assert_eq!(app.get_control(), 0);
    key(Key::Escape.into());
    assert_eq!(app.get_control(), -1);
    key('1');
    click(344., 602.);
    key('0');
    key(Key::Return.into());
    assert!(app.get_error());
    key(Key::Delete.into());
    key('2');
    key(Key::Return.into());
    check("1/2");
    "12/3+4".chars().for_each(key);
    key(Key::Return.into());
    check("12/7");
    let shot_at = |index| {
        if let Some(path) = std::env::args().nth(index) {
            let shot = w.take_snapshot().unwrap();
            image::save_buffer(
                path,
                shot.as_bytes(),
                shot.width(),
                shot.height(),
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    };
    "sin(30)+sqrt(9)".chars().for_each(key);
    assert_eq!(app.get_answer(), "7/2");
    assert!(!app.get_committed());
    key(Key::Return.into());
    check("7/2");
    assert_eq!(app.get_detail(), "3.5");
    shot_at(2);
    key(Key::F7.into());
    check("3.5");
    key(Key::F7.into());
    ctrl('h');
    assert_eq!(app.get_panel(), "History");
    ctrl('p');
    shot_at(3);
    key(Key::Return.into());
    assert!(!app.get_committed());
    assert_eq!(app.get_answer(), "7/2");
    ctrl('k');
    assert_eq!(app.get_panel(), "Commands");
    key(Key::Escape.into());
    assert_eq!(app.get_answer(), "7/2");
    key(Key::Escape.into());
    ctrl(',');
    assert_eq!(app.get_panel(), "Settings");
    shot_at(4);
    key(Key::Return.into());
    assert_eq!(app.get_panel(), "Shortcuts");
    "sqrt".chars().for_each(key);
    key(Key::Return.into());
    ctrl('p');
    assert!(app.get_footer().contains("Conflict"));
    ctrl('j');
    assert!(app.get_footer().contains("saved"));
    key(Key::Escape.into());
    ctrl('j');
    key('9');
    key(Key::Return.into());
    check("3");
    "sq".chars().for_each(key);
    key(Key::Tab.into());
    key('4');
    key(Key::Return.into());
    check("2");
    click(226., 434.);
    "30".chars().for_each(key);
    key(Key::RightArrow.into());
    key('+');
    click(102., 380.);
    key('9');
    key(Key::Return.into());
    check("7/2");
    click(40., 270.);
    click(43., 484.);
    assert_eq!(app.get_panel(), "Store");
    key('a');
    key(Key::F3.into());
    click(44., 434.);
    key('*');
    key('2');
    key(Key::Return.into());
    check("7");
    key(Key::F2.into());
    key(Key::F4.into());
    assert_eq!(app.get_panel(), "Setup");
    key('1');
    key('2');
    assert!(app.get_status().contains('R'));
    println!("PASS M2 panels, shortcuts, memory and mixed input");
    let enter = || key(Key::Return.into());
    let esc = || key(Key::Escape.into());
    let wait = |want: f64| {
        let start = Instant::now();
        while !state.borrow_mut().poll() {
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "timeout {} {}",
                app.get_answer(),
                app.get_status()
            );
            std::thread::yield_now()
        }
        let mut d = state.borrow_mut();
        d.render(app);
        assert!(
            d.s.committed,
            "{:?} {}",
            d.s.fault,
            session::linear(&d.s.tokens)
        );
        assert!((d.s.displayed().unwrap().number() - want).abs() < 1e-9);
        println!("PASS {} {}", app.get_answer(), app.get_detail())
    };
    esc();
    click(103., 325.);
    "cos(X),0,pi/2)".chars().for_each(key);
    assert!(app.get_answer().is_empty());
    enter();
    wait(1.);
    shot_at(5);
    let box_click = |slot: i32| {
        use slint::Model;
        let g = app.get_formula().iter().find(|g| g.slot == slot).unwrap();
        click(29. + g.left + g.w / 2., 95. + g.top + g.h / 2.);
        assert_eq!(state.borrow().s.cursor, slot as usize);
    };
    esc();
    ctrl('i');
    box_click(3);
    key('2');
    box_click(2);
    key('0');
    box_click(1);
    key('X');
    enter();
    wait(2.);
    esc();
    "sum".chars().for_each(key);
    box_click(2);
    key('1');
    box_click(4);
    key('5');
    box_click(1);
    key('X');
    enter();
    wait(15.);
    shot_at(8);
    esc();
    "speedoflight".chars().for_each(key);
    enter();
    assert_eq!(state.borrow().s.ans.as_ref().unwrap().number(), 299792458.);
    esc();
    ctrl('d');
    "3X²-5X+2,2)".chars().for_each(key);
    enter();
    wait(7.);
    esc();
    "sum(X+1,1,5)".chars().for_each(key);
    enter();
    wait(20.);
    esc();
    key(Key::F2.into());
    key('7');
    assert_eq!(app.get_panel(), "CONST");
    shot_at(6);
    key('2');
    key('8');
    enter();
    assert_eq!(state.borrow().s.ans.as_ref().unwrap().number(), 299792458.);
    esc();
    key('5');
    key(Key::F2.into());
    key('8');
    key('0');
    key('1');
    enter();
    assert!((state.borrow().s.ans.as_ref().unwrap().number() - 12.7).abs() < 1e-10);
    esc();
    "3A+B".chars().for_each(key);
    key(Key::F5.into());
    key('5');
    enter();
    key('1');
    key('0');
    enter();
    wait(25.);
    esc();
    "X^2=9".chars().for_each(key);
    key(Key::F6.into());
    wait(3.);
    shot_at(7);
    esc();
    "X+3=0".chars().for_each(key);
    ctrl(Key::Return.into());
    wait(-3.);
    esc();
    "AX=6".chars().for_each(key);
    key(Key::F6.into());
    key('2');
    enter();
    wait(3.);
    esc();
    key('7');
    enter();
    let history = state.borrow().s.history.len();
    "sum(X,1,9999999999)".chars().for_each(key);
    enter();
    assert!(app.get_suggestion().contains("cancel"));
    let start = Instant::now();
    esc();
    key('4');
    assert_eq!(app.get_answer(), "4");
    assert_eq!(state.borrow().s.history.len(), history);
    assert_eq!(state.borrow().s.ans.as_ref().unwrap().number(), 7.);
    println!(
        "PASS M3 cancel + next input dispatched in {:?}",
        start.elapsed()
    );
    let alt = |c: char| {
        let text = slint::SharedString::from(char::from(Key::Alt).to_string());
        w.dispatch_event(E::KeyPressed { text: text.clone() });
        key(c);
        w.dispatch_event(E::KeyReleased { text });
    };
    esc();
    "12/".chars().for_each(key);
    let cursor = state.borrow().s.cursor;
    alt('2');
    assert_eq!(state.borrow().s.mode(), 2);
    key(Key::F2.into());
    key(Key::F4.into());
    key('1');
    key('1');
    "(2+6".chars().for_each(key);
    click(104., 486.);
    ")/(2i)".chars().for_each(key);
    enter();
    check("3-i");
    shot_at(9);
    esc();
    key('2');
    click(40., 272.);
    click(41., 434.);
    key('4');
    key('5');
    enter();
    check("√2+√2i");
    key(Key::F2.into());
    key('2');
    key('3');
    check("2∠45");
    key(Key::F4.into());
    key('4');
    assert_eq!(state.borrow().s.mode(), 4);
    "15*37".chars().for_each(key);
    enter();
    check("555");
    click(225., 380.);
    check("0000022B");
    shot_at(10);
    esc();
    key('1');
    click(348., 430.);
    key('+');
    key('1');
    enter();
    check("00000020");
    alt('b');
    esc();
    "1010".chars().for_each(key);
    key(Key::F2.into());
    key('3');
    key('1');
    "1100".chars().for_each(key);
    enter();
    check("0000000000001000");
    ctrl('k');
    "COMP · General".chars().for_each(key);
    enter();
    assert_eq!(state.borrow().s.mode(), 1);
    assert_eq!(state.borrow().s.cursor, cursor);
    key('3');
    enter();
    check("4");
    alt('4');
    check("0000000000001000");
    alt('1');
    check("4");
    alt('5');
    "2x^2+5x-3=0".chars().for_each(key);
    enter();
    wait(0.5);
    check("X₁ = 1/2");
    shot_at(11);
    enter();
    check("X₂ = -3");
    key(Key::F8.into());
    key('3');
    for v in ["2", "5", "-3"] {
        v.chars().for_each(key);
        enter()
    }
    enter();
    wait(0.5);
    check("X₁ = 1/2");
    enter();
    check("X₂ = -3");
    key(Key::F8.into());
    key('1');
    for v in "123234".chars() {
        key(v);
        enter()
    }
    shot_at(14);
    enter();
    wait(-1.);
    check("X = -1");
    enter();
    check("Y = 2");
    key(Key::F4.into());
    key('6');
    assert_eq!(state.borrow().s.mode(), 6);
    assert!(state.borrow_mut().s.paste("2\t1\n1\t1"));
    click(278., 174.);
    assert_eq!(state.borrow().s.sheet.cell, 3);
    key('1');
    alt('1');
    alt('6');
    assert_eq!(state.borrow().s.sheet.edit, "1");
    enter();
    shot_at(12);
    esc();
    key(Key::F2.into());
    key('4');
    key('7');
    "MatA)".chars().for_each(key);
    enter();
    check("1");
    ctrl('k');
    "VECTOR · Vectors".chars().for_each(key);
    enter();
    assert_eq!(state.borrow().s.mode(), 8);
    key('1');
    key(Key::Tab.into());
    key('2');
    enter();
    key(Key::F2.into());
    key('5');
    key('2');
    key('2');
    key('3');
    enter();
    key('4');
    enter();
    esc();
    "VctA".chars().for_each(key);
    key(Key::F2.into());
    key('5');
    key('7');
    "VctB".chars().for_each(key);
    enter();
    check("11");
    shot_at(13);
    alt('3');
    assert_eq!(state.borrow().s.mode(), 3);
    key(Key::F8.into());
    key('8');
    assert!(state.borrow().s.prefs.freq);
    assert!(state.borrow_mut().s.paste("1\t1\n2\t2\n3\t3\n4\t2\n5\t1"));
    key(Key::DownArrow.into());
    key(Key::DownArrow.into());
    key('3');
    alt('1');
    alt('3');
    assert_eq!(state.borrow().s.sheet.edit, "3");
    enter();
    shot_at(15);
    key(Key::F2.into());
    key('1');
    key('5');
    key('2');
    enter();
    check("3");
    key(Key::F8.into());
    key('1');
    key('2');
    assert_eq!(state.borrow().page, "Clear STAT data?");
    key('1');
    assert_eq!(state.borrow().s.sheet.table().len(), 5);
    key(Key::F4.into());
    key('7');
    assert_eq!(state.borrow().s.mode(), 7);
    "X²+1/2".chars().for_each(key);
    enter();
    "-1".chars().for_each(key);
    enter();
    key('1');
    enter();
    "0.5".chars().for_each(key);
    shot_at(16);
    enter();
    assert_eq!(state.borrow().s.sheet.table().len(), 5);
    assert_eq!(state.borrow().s.sheet.table()[2][1].number(), 0.5);
    key(Key::DownArrow.into());
    key(Key::DownArrow.into());
    shot_at(17);
    ctrl('k');
    "STAT · Statistics".chars().for_each(key);
    enter();
    assert_eq!(state.borrow().s.mode(), 3);
    check("3");
    alt('7');
    assert_eq!(state.borrow().s.sheet.cell, 4);
    esc();
    for (i, name) in [
        "COMP · General",
        "CMPLX ·",
        "STAT · Statistics",
        "BASE-N · Integer",
        "EQN · Equations",
        "MATRIX · Matrices",
        "TABLE · Function",
        "VECTOR · Vectors",
    ]
    .iter()
    .enumerate()
    {
        let digit = (b'1' + i as u8) as char;
        for route in 0..3 {
            alt(if i == 0 { '2' } else { '1' });
            match route {
                0 => alt(digit),
                1 => {
                    key(Key::F4.into());
                    key(digit)
                }
                _ => {
                    ctrl('k');
                    name.chars().for_each(key);
                    enter()
                }
            }
            assert_eq!(
                state.borrow().s.mode(),
                i as u8 + 1,
                "{name}, route {route}"
            );
        }
    }
    println!("PASS eight modes via Alt, MODE and palette");
    alt('1');
    check("4");
    key(Key::F2.into());
    key(Key::F4.into());
    key('1');
    key('2');
    key('7');
    enter();
    app.hide().unwrap();
}
