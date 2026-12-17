use super::*;
use session::{REGISTERS, Value};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

pub(super) struct Prompt {
    pub input: Session,
    solve: bool,
    vars: Vec<char>,
    values: Vec<Value>,
}
impl Prompt {
    fn current(&self) -> (char, &Value) {
        let c = self.vars[self.values.len()];
        (c, &self.input.registers.0[REGISTERS.find(c).unwrap()])
    }
}
enum Work {
    Action(Action),
    Formula(bool, Vec<Value>, u8),
}
type Request = (Session, Work, mpsc::Sender<Session>);
struct Ticket {
    cancel: Arc<AtomicBool>,
    answer: mpsc::Receiver<Session>,
}
#[test]
fn cancelled_and_closed_jobs() {
    let mut d = Desktop::new(true);
    d.s.ans = Some(session::int(7));
    for c in "sum(X,1,9999999999)".chars() {
        d.s.apply(Type(c))
    }
    d.edit(Execute);
    let flag = d.jobs.active.as_ref().unwrap().cancel.clone();
    assert!(d.cancel_job());
    assert!(flag.load(Ordering::Relaxed));
    d.edit(Type('4'));
    d.edit(Execute);
    assert!(!d.poll());
    assert_eq!(d.s.ans, Some(session::int(4)));
    assert_eq!(d.s.history.len(), 1);
    let mut closing = Desktop::new(true);
    for c in "sum(X,1,9999999999)".chars() {
        closing.s.apply(Type(c))
    }
    closing.edit(Execute);
    let flag = closing.jobs.active.as_ref().unwrap().cancel.clone();
    drop(closing);
    assert!(flag.load(Ordering::Relaxed));
}
impl Drop for Ticket {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}
#[derive(Default)]
pub(super) struct Worker {
    queue: Option<mpsc::SyncSender<Request>>,
    active: Option<Ticket>,
    params: Vec<Value>,
    round: u8,
}
impl Desktop {
    pub(crate) fn focus_slot(&mut self, at: usize) {
        if self.jobs.active.is_some() || !self.page.is_empty() {
            return;
        }
        self.notice.clear();
        self.prompt
            .as_mut()
            .map_or(&mut self.s, |p| &mut p.input)
            .focus_slot(at);
    }
    fn submit(&mut self, work: Work) {
        let queue = self.jobs.queue.get_or_insert_with(|| {
            let (tx, rx) = mpsc::sync_channel::<Request>(1);
            std::thread::spawn(move || {
                while let Ok((mut s, work, reply)) = rx.recv() {
                    match work {
                        Work::Action(a) => s.apply(a),
                        Work::Formula(true, values, 0) => s.solve_auto(&values),
                        Work::Formula(solve, values, round) => s.workflow(solve, &values, round),
                    }
                    s.cancel = None;
                    let _ = reply.send(s);
                }
            });
            tx
        });
        let mut snapshot = self.s.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        snapshot.cancel = Some(cancel.clone());
        self.s.shifted = false;
        let (tx, answer) = mpsc::channel();
        if queue.try_send((snapshot, work, tx)).is_ok() {
            self.jobs.active = Some(Ticket { cancel, answer })
        } else {
            self.notice = "Worker busy · try again".into()
        }
    }
    pub(crate) fn poll(&mut self) -> bool {
        let Some(ticket) = &self.jobs.active else {
            return false;
        };
        match ticket.answer.try_recv() {
            Ok(s) => self.s = s,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => {
                self.jobs.queue = None;
                self.notice = "Calculation interrupted".into()
            }
        }
        self.jobs.active = None;
        true
    }
    pub(super) fn cancel_job(&mut self) -> bool {
        if self.jobs.active.take().is_some() {
            if self.s.mode() < 5 {
                self.s.apply(Clear);
            }
            true
        } else {
            false
        }
    }
    pub(super) fn edit(&mut self, a: Action) {
        if a == Execute && self.s.mode() == 5 && !self.s.committed && self.s.sheet.edit.is_empty() {
            self.submit(Work::Action(a));
            return;
        }
        if self.s.expensive() && matches!(a, Execute | Store(_) | Memory(_) | Engineering(_)) {
            self.submit(Work::Action(a))
        } else {
            self.s.apply(a)
        }
    }
    pub(super) fn start_prompt(&mut self, solve: bool) {
        match self.s.prompts(solve) {
            Ok(mut vars) => {
                if solve {
                    vars.pop();
                    if vars.is_empty() {
                        self.jobs.params.clear();
                        self.jobs.round = 0;
                        self.submit(Work::Formula(true, vec![], 0));
                        return;
                    }
                }
                let mut input = Session::default();
                input.apply(Mode(self.s.mode()));
                input.prefs = self.s.prefs.clone();
                input.prefs.style = 2;
                input.prefs.no_suggestions = true;
                input.ans = self.s.ans.clone();
                input.registers = self.s.registers.clone();
                self.prompt = Some(Prompt {
                    input,
                    solve,
                    vars,
                    values: vec![],
                })
            }
            Err(e) => {
                self.s.cursor = e.at;
                self.s.committed = false;
                self.s.fault = Some(e)
            }
        }
    }
    pub(super) fn prompt_command(&mut self, cmd: Command) {
        self.notice.clear();
        let Some(p) = self.prompt.as_mut() else {
            return;
        };
        match cmd {
            Edit(Clear | On) => {
                self.prompt = None;
                self.alpha = false
            }
            Edit(Execute) | Decimal | Workflow(_) => {
                let (c, current) = p.current();
                let value = if p.input.tokens.is_empty() {
                    current.clone()
                } else {
                    if p.input.expensive()
                        || p.input
                            .tokens
                            .iter()
                            .any(|t| matches!(t, Token::Char(':' | '=')) || session::forbidden(t))
                    {
                        self.notice = "Enter a scalar value".into();
                        return;
                    }
                    p.input.apply(Execute);
                    if !p.input.committed {
                        return;
                    }
                    p.input.ans.clone().unwrap()
                };
                p.input.registers.0[REGISTERS.find(c).unwrap()] = value.clone();
                p.values.push(value);
                p.input.apply(Clear);
                p.input.ans = self.s.ans.clone();
                if p.values.len() == p.vars.len() {
                    let p = self.prompt.take().unwrap();
                    self.alpha = false;
                    self.jobs.params = p.values.clone();
                    self.jobs.round = 0;
                    self.submit(Work::Formula(p.solve, p.values, 0))
                }
            }
            Alpha => self.alpha = !self.alpha,
            Edit(
                a @ (Type(_) | Back | Delete | Shift | Left | Right | Home | End | Root
                | Function(_) | Power | Fraction | Ans | Pi | Exponent | Square | Cube
                | Inverse | TenPower | Undo | Redo),
            ) => {
                self.alpha = false;
                p.input.apply(a)
            }
            _ => (),
        }
    }
    pub(super) fn continue_solver(&mut self) {
        if let Some(x) = self.s.resume.take() {
            let mut inputs = self.jobs.params.clone();
            inputs.push(Value::Approx(x));
            self.jobs.round += 1;
            self.submit(Work::Formula(true, inputs, self.jobs.round))
        }
    }
    pub(super) fn job_display(&self, app: &Calculator) {
        if self.jobs.active.is_some() {
            app.set_suggestion("Calculating…    Esc / AC to cancel".into())
        } else if let Some(p) = &self.prompt {
            let (c, v) = p.current();
            let title = if p.solve { "SOLVE" } else { "CALC" };
            app.set_status(
                format!(
                    "{title}   {c}?    [{}/{}]",
                    p.values.len() + 1,
                    p.vars.len()
                )
                .into(),
            );
            if self.notice.is_empty() && p.input.fault.is_none() {
                app.set_suggestion(
                    format!(
                        "{c} = {}    ·    Enter accepts    Esc exits",
                        v.formatted(0, false).0
                    )
                    .into(),
                )
            }
        } else if let Some(x) = self.s.resume {
            app.set_suggestion(
                format!(
                    "At {} · Enter continues · Esc cancels",
                    session::decimal(x, 0)
                )
                .into(),
            )
        }
    }
}
