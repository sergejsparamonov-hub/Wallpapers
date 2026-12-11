//! Button logic of the calculator, like the Windows "Standard" calculator:
//! operations run immediately from left to right (2 + 3 × 4 = 20), "=" again repeats the last operation.

use crate::calc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Digit(u8),
    Dot,
    Op(char), // '+', '-', '*', '/'
    Equals,
    Percent,
    Clear,
    ClearEntry,
    Back,
    Negate,
    Inverse,
    Square,
    Sqrt,
}

#[derive(Clone, Debug, Default)]
pub struct Calc {
    entry: String,
    acc: Option<f64>,
    op: Option<char>,
    /// the next digit starts a new number
    fresh: bool,
    /// the last key was an operator (another operator only replaces it)
    after_op: bool,
    last_eq: Option<(char, f64)>,
    pub expr: String,
    pub error: bool,
    /// set when "=" produced a result (this is what gets saved)
    pub result: Option<String>,
}

fn sym(op: char) -> char {
    match op {
        '*' => '×',
        '/' => '÷',
        '-' => '−',
        x => x,
    }
}

fn apply(a: f64, op: char, b: f64) -> Option<f64> {
    let v = match op {
        '+' => a + b,
        '-' => a - b,
        '*' => a * b,
        '/' if b == 0.0 => return None,
        '/' => a / b,
        _ => b,
    };
    v.is_finite().then_some(v)
}

impl Calc {
    pub fn new(last: &str) -> Calc {
        let mut c = Calc { entry: "0".into(), fresh: true, ..Default::default() };
        if last.parse::<f64>().is_ok() {
            c.entry = last.to_string();
        }
        c
    }

    /// Text of the big display ("." as decimal point).
    pub fn display(&self) -> &str {
        &self.entry
    }

    fn value(&self) -> f64 {
        self.entry.parse().unwrap_or(0.0)
    }

    fn set_value(&mut self, v: f64) {
        self.entry = calc::format(v);
    }

    fn fail(&mut self) {
        *self = Calc { entry: "0".into(), fresh: true, error: true, ..Default::default() };
    }

    pub fn press(&mut self, k: Key) {
        if self.error && !matches!(k, Key::Clear | Key::ClearEntry | Key::Digit(_) | Key::Dot) {
            return;
        }
        if self.error {
            self.error = false;
        }
        self.result = None;
        match k {
            Key::Digit(d) => {
                if self.fresh {
                    self.entry = "0".into();
                    self.fresh = false;
                    if self.op.is_none() {
                        self.expr.clear();
                    }
                }
                let digits = self.entry.chars().filter(|c| c.is_ascii_digit()).count();
                if digits >= 16 {
                    return;
                }
                if self.entry == "0" {
                    self.entry = d.to_string();
                } else if self.entry == "-0" {
                    self.entry = format!("-{d}");
                } else {
                    self.entry.push((b'0' + d) as char);
                }
                self.after_op = false;
            }
            Key::Dot => {
                if self.fresh {
                    self.entry = "0".into();
                    self.fresh = false;
                }
                if !self.entry.contains('.') {
                    self.entry.push('.');
                }
                self.after_op = false;
            }
            Key::Back => {
                if !self.fresh {
                    self.entry.pop();
                    if self.entry.is_empty() || self.entry == "-" {
                        self.entry = "0".into();
                    }
                }
            }
            Key::ClearEntry => {
                self.entry = "0".into();
                self.fresh = false;
            }
            Key::Clear => {
                *self = Calc { entry: "0".into(), fresh: true, ..Default::default() };
            }
            Key::Negate => {
                if self.entry.starts_with('-') {
                    self.entry.remove(0);
                } else if self.entry != "0" {
                    self.entry.insert(0, '-');
                }
            }
            Key::Op(op) => {
                if self.after_op && self.op.is_some() {
                    self.op = Some(op);
                } else {
                    let v = self.value();
                    let acc = match (self.acc, self.op) {
                        (Some(a), Some(o)) => match apply(a, o, v) {
                            Some(r) => r,
                            None => return self.fail(),
                        },
                        _ => v,
                    };
                    self.acc = Some(acc);
                    self.op = Some(op);
                    self.set_value(acc);
                }
                self.expr = format!("{} {}", calc::format(self.acc.unwrap_or(0.0)), sym(op));
                self.fresh = true;
                self.after_op = true;
                self.last_eq = None;
            }
            Key::Equals => {
                let (a, op, b) = match (self.acc, self.op, self.last_eq) {
                    (Some(a), Some(op), _) => (a, op, self.value()),
                    (None, None, Some((op, b))) => (self.value(), op, b),
                    _ => {
                        self.expr = format!("{} =", self.entry);
                        self.result = Some(self.entry.clone());
                        self.fresh = true;
                        return;
                    }
                };
                match apply(a, op, b) {
                    Some(r) => {
                        self.expr = format!("{} {} {} =", calc::format(a), sym(op), calc::format(b));
                        self.set_value(r);
                        self.result = Some(self.entry.clone());
                        self.last_eq = Some((op, b));
                        self.acc = None;
                        self.op = None;
                        self.fresh = true;
                        self.after_op = false;
                    }
                    None => self.fail(),
                }
            }
            Key::Percent => {
                let v = self.value();
                let p = match (self.acc, self.op) {
                    (Some(a), Some('+' | '-')) => a * v / 100.0,
                    (Some(_), Some(_)) => v / 100.0,
                    _ => 0.0,
                };
                self.set_value(p);
                self.after_op = false;
                self.fresh = true;
            }
            Key::Inverse | Key::Square | Key::Sqrt => {
                let v = self.value();
                let r = match k {
                    Key::Inverse if v == 0.0 => None,
                    Key::Inverse => Some(1.0 / v),
                    Key::Square => Some(v * v),
                    _ if v < 0.0 => None,
                    _ => Some(v.sqrt()),
                };
                match r.filter(|x| x.is_finite()) {
                    Some(r) => {
                        self.set_value(r);
                        self.fresh = true;
                        self.after_op = false;
                    }
                    None => self.fail(),
                }
            }
        }
    }

    /// Ctrl+V: a whole expression is calculated at once.
    pub fn paste(&mut self, text: &str) {
        match calc::eval(text) {
            Ok(v) => {
                *self = Calc { entry: calc::format(v), fresh: true, ..Default::default() };
                self.expr = format!("{} =", text.trim());
                self.result = Some(self.entry.clone());
            }
            Err(_) => self.fail(),
        }
    }

    /// Key for a typed character (keyboard input).
    pub fn key_for_char(c: char) -> Option<Key> {
        Some(match c {
            '0'..='9' => Key::Digit(c as u8 - b'0'),
            '.' | ',' => Key::Dot,
            '+' => Key::Op('+'),
            '-' => Key::Op('-'),
            '*' | 'x' | 'X' => Key::Op('*'),
            '/' => Key::Op('/'),
            '=' | '\r' => Key::Equals,
            '%' => Key::Percent,
            '\u{8}' => Key::Back,
            '\u{1b}' => Key::Clear,
            '@' => Key::Sqrt,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(keys: &str) -> Calc {
        let mut c = Calc::new("");
        for ch in keys.chars() {
            let k = match ch {
                'n' => Key::Negate,
                'q' => Key::Square,
                'r' => Key::Sqrt,
                'i' => Key::Inverse,
                'C' => Key::Clear,
                'E' => Key::ClearEntry,
                'b' => Key::Back,
                _ => Calc::key_for_char(ch).unwrap(),
            };
            c.press(k);
        }
        c
    }

    #[test]
    fn left_to_right_like_windows() {
        assert_eq!(run("2+3*4=").display(), "20");
        let c = run("1250*1.21/3=");
        assert_eq!(c.display(), "504.1666666667");
        assert_eq!(c.result.as_deref(), Some("504.1666666667"));
        assert_eq!(c.expr, "1512.5 ÷ 3 =");
    }

    #[test]
    fn repeat_equals_and_operator_change() {
        assert_eq!(run("2+3==").display(), "8");
        assert_eq!(run("5+*2=").display(), "10");
        assert_eq!(run("7-2=").display(), "5");
    }

    #[test]
    fn percent_and_unary() {
        assert_eq!(run("200+15%=").display(), "230");
        assert_eq!(run("50*10%=").display(), "5");
        assert_eq!(run("5q").display(), "25");
        assert_eq!(run("9r").display(), "3");
        assert_eq!(run("4i").display(), "0.25");
        assert_eq!(run("12n").display(), "-12");
        assert_eq!(run("12nn").display(), "12");
    }

    #[test]
    fn editing_and_errors() {
        assert_eq!(run("123b").display(), "12");
        assert_eq!(run("1.5.2").display(), "1.52");
        assert_eq!(run("9+5E3=").display(), "12");
        let c = run("1/0=");
        assert!(c.error);
        let c = run("1/0=7");
        assert!(!c.error);
        assert_eq!(c.display(), "7");
        assert_eq!(run("12+3C").display(), "0");
    }

    #[test]
    fn paste_and_last() {
        let mut c = Calc::new("504.5");
        assert_eq!(c.display(), "504.5");
        c.paste("(2+3)*4");
        assert_eq!(c.display(), "20");
        c.paste("2+");
        assert!(c.error);
    }
}
