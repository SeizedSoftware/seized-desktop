//! Sums and units, typed into the menu.

use std::{iter::Peekable, str::Chars};

/// What `input` comes to, or `None` when it is not a sum. A number alone is not
/// one either: there is nothing to work out.
pub fn answer(input: &str) -> Option<String> {
    let input = input.trim().trim_end_matches('=').to_lowercase();
    if let Some(answer) = convert(&input) {
        return Some(answer);
    }
    let mut parser = Parser::new(&input)?;
    let value = parser.sum()?;
    (parser.is_done() && parser.steps > 0).then(|| write(value, 12))?
}

/// `None` when there is no such number, as after dividing by zero.
///
/// `digits` hides rounding errors: 0.1 + 0.2 is not quite 0.3.
fn write(value: f64, digits: usize) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let size = value.abs();
    if size != 0.0 && !(1e-6..1e15).contains(&size) {
        return Some(format!("{value:.6e}"));
    }
    let before = if size < 1.0 {
        0
    } else {
        size.log10() as usize + 1
    };
    let mut text = format!("{value:.*}", digits.saturating_sub(before));
    if text.contains('.') {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    Some(if text == "-0" { "0".to_owned() } else { text })
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Word(String),
    Sign(char),
}

/// Splits a sum into parts. `None` when it has a character no sum has.
fn tokens(input: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut rest = input.chars().peekable();
    while let Some(&next) = rest.peek() {
        if next.is_whitespace() {
            rest.next();
        } else if next.is_ascii_digit() || next == '.' {
            let digits = take(&mut rest, |c| c.is_ascii_digit() || c == '.' || c == ',');
            tokens.push(Token::Number(number(&digits)?));
        } else if next.is_alphabetic() || next == '°' {
            let word = take(&mut rest, |c| c.is_alphanumeric() || c == '°' || c == '/');
            tokens.push(Token::Word(word));
        } else {
            let sign = match next {
                '×' => '*',
                '÷' | ':' => '/',
                '−' => '-',
                '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' => next,
                _ => return None,
            };
            rest.next();
            tokens.push(Token::Sign(sign));
        }
    }
    Some(tokens)
}

fn take(rest: &mut Peekable<Chars>, belongs: impl Fn(char) -> bool) -> String {
    let mut taken = String::new();
    while let Some(next) = rest.next_if(|c| belongs(*c)) {
        taken.push(next);
    }
    taken
}

/// Reads `1.5`, `1,5` and `1,500`: a comma before every three digits only groups
/// them, any other is a decimal comma.
fn number(digits: &str) -> Option<f64> {
    let mut groups = digits.split('.').next()?.split(',');
    let first = groups.next()?;
    let rest: Vec<_> = groups.collect();
    let is_grouped =
        !rest.is_empty() && !matches!(first, "" | "0") && rest.iter().all(|group| group.len() == 3);
    let digits = if is_grouped {
        digits.replace(',', "")
    } else {
        digits.replace(',', ".")
    };
    digits.parse().ok()
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    /// How much there was to work out.
    steps: usize,
    depth: usize,
}

impl Parser {
    fn new(input: &str) -> Option<Self> {
        Some(Self {
            tokens: tokens(input)?,
            at: 0,
            steps: 0,
            depth: 0,
        })
    }

    fn is_done(&self) -> bool {
        self.at == self.tokens.len()
    }

    fn sign(&mut self, signs: &str) -> Option<char> {
        match self.tokens.get(self.at)? {
            Token::Sign(sign) if signs.contains(*sign) => {
                self.at += 1;
                Some(*sign)
            }
            _ => None,
        }
    }

    fn word(&mut self, wanted: &[&str]) -> bool {
        let found = matches!(self.tokens.get(self.at), Some(Token::Word(word)) if wanted.contains(&word.as_str()));
        self.at += usize::from(found);
        found
    }

    fn sum(&mut self) -> Option<f64> {
        let (mut total, _) = self.product()?;
        while let Some(sign) = self.sign("+-") {
            self.steps += 1;
            let (value, is_percent) = self.product()?;
            // As on any calculator, 200 + 10% is 220.
            let value = if is_percent { total * value } else { value };
            total += if sign == '+' { value } else { -value };
        }
        Some(total)
    }

    /// The value, and whether it is only a percentage.
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut total, mut is_percent) = self.power()?;
        loop {
            if self.sign("*").is_some() || self.word(&["of", "x", "times", "van"]) {
                total *= self.power()?.0;
            } else if self.sign("/").is_some() {
                total /= self.power()?.0;
            } else {
                return Some((total, is_percent));
            }
            self.steps += 1;
            is_percent = false;
        }
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        // Deep nesting is no sum a person types, and would use up the stack.
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let result = self.power_inside();
        self.depth -= 1;
        result
    }

    fn power_inside(&mut self) -> Option<(f64, bool)> {
        if let Some(sign) = self.sign("+-") {
            let (value, is_percent) = self.power()?;
            return Some((if sign == '-' { -value } else { value }, is_percent));
        }
        let mut value = self.value()?;
        if self.sign("^").is_some() {
            self.steps += 1;
            value = value.powf(self.power()?.0);
        }
        let is_percent = self.sign("%").is_some();
        if is_percent {
            self.steps += 1;
            value /= 100.0;
        }
        Some((value, is_percent))
    }

    fn value(&mut self) -> Option<f64> {
        if self.sign("(").is_some() {
            let value = self.sum()?;
            self.sign(")")?;
            return Some(value);
        }
        let token = self.tokens.get(self.at)?.clone();
        self.at += 1;
        match token {
            Token::Number(number) => Some(number),
            Token::Word(word) => {
                self.steps += 1;
                match word.as_str() {
                    "pi" => return Some(std::f64::consts::PI),
                    "e" => return Some(std::f64::consts::E),
                    _ => {}
                }
                let apply: fn(f64) -> f64 = match word.as_str() {
                    "sqrt" => f64::sqrt,
                    "abs" => f64::abs,
                    "round" => f64::round,
                    "ln" => f64::ln,
                    "log" => f64::log10,
                    "sin" => |degrees| degrees.to_radians().sin(),
                    "cos" => |degrees| degrees.to_radians().cos(),
                    "tan" => |degrees| degrees.to_radians().tan(),
                    _ => return None,
                };
                Some(apply(self.power()?.0))
            }
            Token::Sign(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Length,
    Mass,
    Volume,
    Time,
    Speed,
    Data,
    Temperature,
}

/// Every name of a unit, how many of the first unit of its kind it is, and for
/// temperatures also where zero is.
const UNITS: &[(&[&str], Kind, f64, f64)] = &[
    (
        &["m", "meter", "meters", "metre", "metres"],
        Kind::Length,
        1.0,
        0.0,
    ),
    (
        &["km", "kilometer", "kilometers", "kilometre", "kilometres"],
        Kind::Length,
        1000.0,
        0.0,
    ),
    (
        &["cm", "centimeter", "centimeters"],
        Kind::Length,
        0.01,
        0.0,
    ),
    (
        &["mm", "millimeter", "millimeters"],
        Kind::Length,
        0.001,
        0.0,
    ),
    (&["mi", "mile", "miles"], Kind::Length, 1609.344, 0.0),
    (&["yd", "yard", "yards"], Kind::Length, 0.9144, 0.0),
    (&["ft", "foot", "feet"], Kind::Length, 0.3048, 0.0),
    (&["inch", "inches"], Kind::Length, 0.0254, 0.0),
    (&["g", "gram", "grams"], Kind::Mass, 1.0, 0.0),
    (
        &["kg", "kilo", "kilos", "kilogram", "kilograms"],
        Kind::Mass,
        1000.0,
        0.0,
    ),
    (&["mg", "milligram", "milligrams"], Kind::Mass, 0.001, 0.0),
    (
        &["lb", "lbs", "pound", "pounds"],
        Kind::Mass,
        453.592_37,
        0.0,
    ),
    (&["oz", "ounce", "ounces"], Kind::Mass, 28.349_523_125, 0.0),
    (
        &["l", "liter", "liters", "litre", "litres"],
        Kind::Volume,
        1.0,
        0.0,
    ),
    (&["dl"], Kind::Volume, 0.1, 0.0),
    (&["cl"], Kind::Volume, 0.01, 0.0),
    (&["ml"], Kind::Volume, 0.001, 0.0),
    (
        &["gallon", "gallons", "gal"],
        Kind::Volume,
        3.785_411_784,
        0.0,
    ),
    (&["cup", "cups"], Kind::Volume, 0.236_588_236_5, 0.0),
    (&["s", "sec", "second", "seconds"], Kind::Time, 1.0, 0.0),
    (&["min", "minute", "minutes"], Kind::Time, 60.0, 0.0),
    (&["h", "hr", "hour", "hours"], Kind::Time, 3600.0, 0.0),
    (&["day", "days"], Kind::Time, 86_400.0, 0.0),
    (&["week", "weeks"], Kind::Time, 604_800.0, 0.0),
    (&["m/s"], Kind::Speed, 1.0, 0.0),
    (&["km/h", "kmh", "kph"], Kind::Speed, 1.0 / 3.6, 0.0),
    (&["mph"], Kind::Speed, 0.447_04, 0.0),
    (&["b", "byte", "bytes"], Kind::Data, 1.0, 0.0),
    (&["kb"], Kind::Data, 1e3, 0.0),
    (&["mb"], Kind::Data, 1e6, 0.0),
    (&["gb"], Kind::Data, 1e9, 0.0),
    (&["tb"], Kind::Data, 1e12, 0.0),
    (&["kib"], Kind::Data, 1024.0, 0.0),
    (&["mib"], Kind::Data, 1_048_576.0, 0.0),
    (&["gib"], Kind::Data, 1_073_741_824.0, 0.0),
    (&["tib"], Kind::Data, 1_099_511_627_776.0, 0.0),
    (&["c", "°c", "celsius"], Kind::Temperature, 1.0, 0.0),
    (
        &["f", "°f", "fahrenheit"],
        Kind::Temperature,
        5.0 / 9.0,
        -160.0 / 9.0,
    ),
    (&["k", "kelvin"], Kind::Temperature, 1.0, -273.15),
];

/// Reads `12 km in miles`.
fn convert(input: &str) -> Option<String> {
    let (amount, to) = [" in ", " to ", " naar "]
        .iter()
        .find_map(|word| input.rsplit_once(word))?;
    let mut parser = Parser::new(amount)?;
    let Token::Word(from) = parser.tokens.pop()? else {
        return None;
    };
    let unit = |name: &str| UNITS.iter().find(|unit| unit.0.contains(&name));
    let (_, kind, size, zero) = unit(&from)?;
    let (names, other_kind, other_size, other_zero) = unit(to.trim())?;
    if kind != other_kind {
        return None;
    }
    let value = parser.sum().filter(|_| parser.is_done())?;
    let value = (value * size + zero - other_zero) / other_size;
    Some(format!("{} {}", write(value, 7)?, names[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_follow_the_usual_order() {
        for (input, expected) in [
            ("2+3*4", "14"),
            ("(2+3)*4 =", "20"),
            ("-2^2", "-4"),
            ("2^3^2", "512"),
            ("10 / 4", "2.5"),
            ("0.1+0.2", "0.3"),
            ("1,5 x 2", "3"),
            ("1,500 + 1", "1501"),
            ("18% of 250", "45"),
            ("200 + 10%", "220"),
            ("200 - 25%", "150"),
            ("sqrt(16) + 1", "5"),
            ("sin 30", "0.5"),
            ("2*pi", "6.28318530718"),
            ("3-3", "0"),
            ("10^20", "1.000000e20"),
        ] {
            assert_eq!(answer(input).as_deref(), Some(expected), "{input}");
        }
    }

    #[test]
    fn units_are_converted_within_their_kind() {
        for (input, expected) in [
            ("12 km in miles", "7.456454 mi"),
            ("100 f to c", "37.77778 c"),
            ("0 c in k", "273.15 k"),
            ("2*3 inch in cm", "15.24 cm"),
            ("1 gib in mb", "1073.742 mb"),
            ("100 km/h in m/s", "27.77778 m/s"),
        ] {
            assert_eq!(answer(input).as_deref(), Some(expected), "{input}");
        }
        assert_eq!(answer("12 km in kg"), None);
    }

    #[test]
    fn what_is_not_a_sum_gives_nothing() {
        for input in [
            "",
            "42",
            "fire",
            "region",
            "1/0",
            "2+",
            "(2",
            "2 2",
            "record 2",
            "e mail",
            "1..2+1",
            "sqrt",
            "text in picture",
        ] {
            assert_eq!(answer(input), None, "{input}");
        }
        assert_eq!(answer(&"(".repeat(100_000)), None);
        assert_eq!(answer(&"-".repeat(100_000)), None);
    }
}
