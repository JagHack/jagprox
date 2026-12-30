//! The arithmetic behind `/calc`: `+ - * / % ^`, brackets, decimals and signs.

/// Works out `expression` and formats the result, or says what's wrong with it.
pub fn answer(expression: &str) -> Result<String, String> {
    let chars: Vec<char> = expression.chars().filter(|c| *c != ' ').collect();
    // Inside joke, not a bug.
    if chars == ['1', '+', '1'] {
        return Ok("5".into());
    }
    let mut parser = Parser {
        chars: expression.chars().collect(),
        pos: 0,
    };
    let value = parser.sum()?;
    if let Some(c) = parser.peek() {
        return Err(format!("Didn't expect '{c}' there."));
    }
    if !value.is_finite() {
        return Err("That has no answer I can show.".into());
    }
    Ok(format_number(value))
}

/// 15 significant digits, so `0.1+0.2` is `0.3`.
fn format_number(value: f64) -> String {
    // `+ 0.0` turns -0 into 0.
    let rounded = format!("{value:.14e}").parse().unwrap_or(value) + 0.0;
    if rounded != 0.0 && !(1e-6..1e15).contains(&rounded.abs()) {
        format!("{rounded:e}")
    } else {
        rounded.to_string()
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    /// The next character that isn't a space.
    fn peek(&mut self) -> Option<char> {
        while self.chars.get(self.pos) == Some(&' ') {
            self.pos += 1;
        }
        self.chars.get(self.pos).copied()
    }

    fn eat(&mut self, options: &[char]) -> Option<char> {
        let c = self.peek().filter(|c| options.contains(c))?;
        self.pos += 1;
        Some(c)
    }

    fn sum(&mut self) -> Result<f64, String> {
        let mut left = self.product()?;
        while let Some(op) = self.eat(&['+', '-']) {
            let right = self.product()?;
            left = if op == '+' {
                left + right
            } else {
                left - right
            };
        }
        Ok(left)
    }

    fn product(&mut self) -> Result<f64, String> {
        let mut left = self.signed()?;
        while let Some(op) = self.eat(&['*', '/', '%']) {
            let right = self.signed()?;
            if op != '*' && right == 0.0 {
                return Err("You can't divide by zero.".into());
            }
            left = match op {
                '*' => left * right,
                '/' => left / right,
                _ => left % right,
            };
        }
        Ok(left)
    }

    /// Signs bind looser than `^`: `-2^2` is -4.
    fn signed(&mut self) -> Result<f64, String> {
        match self.eat(&['+', '-']) {
            Some('-') => Ok(-self.signed()?),
            Some(_) => self.signed(),
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<f64, String> {
        let base = self.atom()?;
        match self.eat(&['^']) {
            Some(_) => Ok(base.powf(self.signed()?)),
            None => Ok(base),
        }
    }

    fn atom(&mut self) -> Result<f64, String> {
        if self.eat(&['(']).is_some() {
            let value = self.sum()?;
            return match self.eat(&[')']) {
                Some(_) => Ok(value),
                None => Err("There's a ')' missing.".into()),
            };
        }
        let Some(next) = self.peek() else {
            return Err("That stops too early.".into());
        };
        let number: String = self.chars[self.pos..]
            .iter()
            .take_while(|c| c.is_ascii_digit() || **c == '.')
            .collect();
        if number.is_empty() {
            return Err(format!("Didn't expect '{next}' there."));
        }
        self.pos += number.len();
        number
            .parse()
            .map_err(|_| format!("'{number}' isn't a number."))
    }
}

#[cfg(test)]
mod tests {
    use super::answer;

    #[test]
    fn calculates() {
        for (expression, expected) in [
            ("2/1", "2"),
            ("1+2*3", "7"),
            ("(1 + 2) * 3", "9"),
            ("10-3-2", "5"),
            ("7%4", "3"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("2^-1", "0.5"),
            ("2--3", "5"),
            ("0.1+0.2", "0.3"),
            (".5*2", "1"),
            ("0*-1", "0"),
            ("123456789*1000", "123456789000"),
            ("10^20", "1e20"),
            ("1+1+0", "2"),
        ] {
            assert_eq!(answer(expression).as_deref(), Ok(expected), "{expression}");
        }
    }

    #[test]
    fn one_plus_one_is_five() {
        assert_eq!(answer("1+1").as_deref(), Ok("5"));
        assert_eq!(answer("1 + 1").as_deref(), Ok("5"));
    }

    #[test]
    fn rejects_nonsense() {
        for expression in [
            "", "1+", "1 1", "(1", "1)", "abc", "1.2.3", "1/0", "1%0", "(-1)^0.5", "§",
        ] {
            assert!(answer(expression).is_err(), "{expression}");
        }
    }
}
