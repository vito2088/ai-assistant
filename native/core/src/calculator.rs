use anyhow::{Result, ensure};

/// The original calculator treats a postfix percent as division by 100.
pub fn calculate(expression: &str) -> Result<f64> {
    let text: String = expression
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '×' => '*',
            '÷' => '/',
            '−' => '-',
            c => c,
        })
        .collect();
    ensure!(!text.is_empty(), "请输入算式");
    ensure!(text.len() <= 256, "算式过长");
    ensure!(text.is_ascii(), "仅支持数字、括号和四则运算");
    let mut p = Parser(text.as_bytes());
    let result = p.expression(0, 0)?;
    ensure!(p.0.is_empty(), "算式格式有误");
    if result == 0. {
        return Ok(0.);
    }
    finite(format!("{result:.11e}").parse()?)
}

struct Parser<'a>(&'a [u8]);

fn finite(value: f64) -> Result<f64> {
    ensure!(value.is_finite(), "计算结果超出范围");
    Ok(value)
}

impl Parser<'_> {
    fn eat(&mut self, byte: u8) -> bool {
        if self.0.first() == Some(&byte) {
            self.0 = &self.0[1..];
            true
        } else {
            false
        }
    }

    fn digits(&mut self) {
        while self.0.first().is_some_and(u8::is_ascii_digit) {
            self.0 = &self.0[1..];
        }
    }

    fn number(&mut self) -> Result<f64> {
        let input = self.0;
        self.digits();
        if self.eat(b'.') {
            self.digits();
        }
        if self.eat(b'e') || self.eat(b'E') {
            if !self.eat(b'-') {
                self.eat(b'+');
            }
            self.digits();
        }
        let raw = std::str::from_utf8(&input[..input.len() - self.0.len()])?;
        finite(raw.parse().map_err(|_| anyhow::anyhow!("算式不完整"))?)
    }

    fn expression(&mut self, min: u8, depth: u8) -> Result<f64> {
        ensure!(depth < 32, "括号或符号嵌套过多");
        let mut value = if self.eat(b'(') {
            let v = self.expression(0, depth + 1)?;
            ensure!(self.eat(b')'), "括号不匹配");
            v
        } else if self.eat(b'-') {
            -self.expression(3, depth + 1)?
        } else if self.eat(b'+') {
            self.expression(3, depth + 1)?
        } else {
            self.number()?
        };
        while self.eat(b'%') {
            value /= 100.;
        }
        while let Some(&op) = self.0.first() {
            let priority = match op {
                b'+' | b'-' => 1,
                b'*' | b'/' => 2,
                _ => break,
            };
            if priority < min {
                break;
            }
            self.0 = &self.0[1..];
            let rhs = self.expression(priority + 1, depth)?;
            value = finite(match op {
                b'+' => value + rhs,
                b'-' => value - rhs,
                b'*' => value * rhs,
                _ => {
                    ensure!(rhs != 0., "不能除以零");
                    value / rhs
                }
            })?;
        }
        Ok(value)
    }
}

#[test]
fn calculator_compatibility() {
    for (text, want) in [
        ("2+3*4", 14.),
        ("(2+3)*4", 20.),
        ("0.1+0.2", 0.3),
        (".5*8", 4.),
        ("-2*-3", 6.),
        ("-(2+3)", -5.),
        ("200*10%", 20.),
        ("50%", 0.5),
        ("1e3/4", 250.),
        ("8÷2×3−1", 11.),
        ("-0", 0.),
    ] {
        assert_eq!(calculate(text).unwrap(), want);
    }
    for text in [
        "",
        "1/0",
        "1+",
        "(2+3",
        "2(3)",
        "1..2",
        "1e999",
        "eval()",
        "2**3",
        &"-".repeat(40),
        &"1".repeat(257),
    ] {
        assert!(calculate(text).is_err(), "{text}");
    }
}
