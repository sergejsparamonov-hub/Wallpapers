//! Small calculator: + - * / ^, brackets, unary minus, postfix %, sqrt(), decimal point or comma.

pub fn eval(src: &str) -> Result<f64, String> {
    let toks = lex(src)?;
    let mut p = Parser { t: toks, i: 0 };
    let v = p.expr()?;
    if p.i != p.t.len() {
        return Err("unexpected text".into());
    }
    if !v.is_finite() {
        return Err("not a number".into());
    }
    Ok(v)
}

/// Result as text: no exponent for normal numbers, at most 10 decimals, no trailing zeros.
pub fn format(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if v.abs() >= 1e15 || v.abs() < 1e-9 {
        return format!("{v:e}");
    }
    let s = format!("{v:.10}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
    Ident(String),
}

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || ch == '.' || ch == ',' {
            let st = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || c[i] == ',') {
                i += 1;
            }
            let n: String = c[st..i].iter().map(|x| if *x == ',' { '.' } else { *x }).collect();
            out.push(Tok::Num(n.parse().map_err(|_| format!("bad number {n}"))?));
        } else if ch.is_alphabetic() {
            let st = i;
            while i < c.len() && c[i].is_alphabetic() {
                i += 1;
            }
            out.push(Tok::Ident(c[st..i].iter().collect::<String>().to_lowercase()));
        } else if "+-*/^()%×÷−".contains(ch) {
            out.push(Tok::Op(match ch {
                '×' => '*',
                '÷' => '/',
                '−' => '-',
                x => x,
            }));
            i += 1;
        } else {
            return Err(format!("unknown sign {ch}"));
        }
    }
    Ok(out)
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn eat(&mut self, op: char) -> bool {
        if self.peek() == Some(&Tok::Op(op)) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop {
            if self.eat('+') {
                v += self.term()?;
            } else if self.eat('-') {
                v -= self.term()?;
            } else {
                return Ok(v);
            }
        }
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            if self.eat('*') {
                v *= self.unary()?;
            } else if self.eat('/') {
                let d = self.unary()?;
                if d == 0.0 {
                    return Err("division by zero".into());
                }
                v /= d;
            } else {
                return Ok(v);
            }
        }
    }
    fn unary(&mut self) -> Result<f64, String> {
        if self.eat('-') {
            return Ok(-self.unary()?);
        }
        if self.eat('+') {
            return self.unary();
        }
        self.power()
    }
    fn power(&mut self) -> Result<f64, String> {
        let b = self.postfix()?;
        if self.eat('^') {
            let e = self.unary()?;
            return Ok(b.powf(e));
        }
        Ok(b)
    }
    fn postfix(&mut self) -> Result<f64, String> {
        let mut v = self.atom()?;
        while self.eat('%') {
            v /= 100.0;
        }
        Ok(v)
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.t.get(self.i).cloned() {
            Some(Tok::Num(n)) => {
                self.i += 1;
                Ok(n)
            }
            Some(Tok::Op('(')) => {
                self.i += 1;
                let v = self.expr()?;
                if !self.eat(')') {
                    return Err("missing )".into());
                }
                Ok(v)
            }
            Some(Tok::Ident(name)) => {
                self.i += 1;
                match name.as_str() {
                    "pi" => Ok(std::f64::consts::PI),
                    "sqrt" => {
                        let v = self.atom()?;
                        if v < 0.0 { Err("sqrt of negative".into()) } else { Ok(v.sqrt()) }
                    }
                    _ => Err(format!("unknown name {name}")),
                }
            }
            _ => Err("number expected".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(eval("1+2*3").unwrap(), 7.0);
        assert_eq!(eval("(1+2)*3").unwrap(), 9.0);
        assert_eq!(eval("-2^2").unwrap(), -4.0);
        assert_eq!(eval("2^3^2").unwrap(), 512.0);
        assert_eq!(eval("200*15%").unwrap(), 30.0);
        assert_eq!(eval("1,5 + 1.5").unwrap(), 3.0);
        assert_eq!(eval("sqrt(16)+pi*0").unwrap(), 4.0);
        assert_eq!(eval("10 ÷ 4 × 2").unwrap(), 5.0);
        assert!(eval("1/0").is_err());
        assert!(eval("2+").is_err());
        assert!(eval("(2").is_err());
        assert!(eval("abc").is_err());
    }

    #[test]
    fn formatting() {
        assert_eq!(format(eval("(1250*1.21)/3").unwrap()), "504.1666666667");
        assert_eq!(format(0.1 + 0.2), "0.3");
        assert_eq!(format(42.0), "42");
        assert_eq!(format(-0.0), "0");
    }
}
