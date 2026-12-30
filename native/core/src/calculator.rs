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
    ensure!(text.is_ascii(), "算式中有不支持的字符");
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

    fn function(&mut self, depth: u8) -> Result<f64> {
        let name = self.0;
        while self.0.first().is_some_and(u8::is_ascii_alphabetic) {
            self.0 = &self.0[1..];
        }
        let name = &name[..name.len() - self.0.len()];
        ensure!(self.eat(b'('), "函数需要括号");
        let x = self.expression(0, depth + 1)?;
        ensure!(self.eat(b')'), "括号不匹配");
        match name {
            b"sqrt" => {
                ensure!(x >= 0., "负数不能开平方");
                Ok(x.sqrt())
            }
            b"sq" => finite(x * x),
            b"abs" => Ok(x.abs()),
            b"inv" => {
                ensure!(x != 0., "不能除以零");
                finite(1. / x)
            }
            _ => anyhow::bail!("不支持该函数"),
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
            if self.0.first().is_some_and(u8::is_ascii_alphabetic) {
                self.function(depth)?
            } else {
                self.number()?
            }
        };
        while self.eat(b'%') {
            value /= 100.;
        }
        // Recurse at unary precedence so 2^3^2 groups right and 2^-3 is valid.
        if self.eat(b'^') {
            let exponent = self.expression(3, depth + 1)?;
            ensure!(value != 0. || exponent > 0., "零的指数必须为正数");
            ensure!(
                value >= 0. || exponent.fract() == 0.,
                "负数的指数必须为整数"
            );
            value = finite(value.powf(exponent))?;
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
fn calculator_powers() {
    for (text, expected) in [
        ("2^3^2", 512.),
        ("2×3^2+1", 19.),
        ("-2^2", -4.),
        ("(-2)^2", 4.),
        ("2^-3", 0.125),
        ("9^50%", 3.),
        ("(1+2)^sqrt(4)", 9.),
        ("0^2", 0.),
        ("5^0", 1.),
    ] {
        assert_eq!(calculate(text).unwrap(), expected, "{text}");
    }
    for text in [
        "0^0",
        "0^-1",
        "(-2)^0.5",
        "10^309",
        "2^",
        "2^^3",
        &"1^".repeat(40),
    ] {
        assert!(calculate(text).is_err(), "{text}");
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
        ("sqrt(sq(-3)+sq(4))", 5.),
        ("2*abs(-1.5)+inv(4)", 3.25),
        ("sq(50%)+sqrt(1e-4)", 0.26),
        ("-sqrt(9)%", -0.03),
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
        "sqrt(-1)",
        "inv(0)",
        "sq(1e200)",
        "sqrt9",
        "abs(1",
        "unknown(1)",
        &format!("{}1{}", "abs(".repeat(33), ")".repeat(33)),
        "2**3",
        &"-".repeat(40),
        &"1".repeat(257),
    ] {
        assert!(calculate(text).is_err(), "{text}");
    }
}
