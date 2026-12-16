//! How long after or before something: `1d 6h` as a number for each unit.

use gpui_kit::component::input::InputState;
use gpui_kit::*;

use super::{DatePanel, Problem, text_field};

const UNITS: [(char, &str); 4] = [('w', "Weeks"), ('d', "Days"), ('h', "Hours"), ('m', "Minutes")];

pub(super) struct OffsetFields {
    fields: Vec<(char, &'static str, Entity<InputState>)>,
    /// Seconds aren't offered, and kept if they were typed.
    seconds: u64,
}

impl OffsetFields {
    pub fn new(
        offset: &str,
        subscriptions: &mut Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<DatePanel>,
    ) -> Self {
        let fields = UNITS.into_iter().map(|(unit, name)| {
            let text = Some(amount(offset, unit)).filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default();
            (unit, name, text_field(text, "0", subscriptions, window, cx))
        });
        Self { fields: fields.collect(), seconds: amount(offset, 's') }
    }

    pub fn fields(&self) -> impl Iterator<Item = (&'static str, &Entity<InputState>)> {
        self.fields.iter().map(|(_, name, input)| (*name, input))
    }

    /// As it's written in a time; none for right after or right before.
    pub fn text(&self, cx: &App) -> Result<Option<String>, Problem> {
        let mut parts = Vec::new();
        for (unit, name, input) in &self.fields {
            let text = input.read(cx).value().trim().to_owned();
            let amount: u64 = match text.as_str() {
                "" => 0,
                text => text.parse().map_err(|_| Problem::Wrong(format!("{name}: “{text}” isn't a whole number.")))?,
            };
            if amount > 0 {
                parts.push(format!("{amount}{unit}"));
            }
        }
        if self.seconds > 0 {
            parts.push(format!("{}s", self.seconds));
        }
        Ok((!parts.is_empty()).then(|| parts.join(" ")))
    }
}

/// How much of `unit` there is in an offset: 6 of `h` in `1d 6h`.
fn amount(offset: &str, unit: char) -> u64 {
    let mut total: u64 = 0;
    let mut digits = String::new();
    for c in offset.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if !c.is_whitespace() {
            if c == unit {
                total = total.saturating_add(digits.parse().unwrap_or(0));
            }
            digits.clear();
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::amount;

    #[test]
    fn amounts_of_an_offset() {
        assert_eq!(amount("1d 6h", 'h'), 6);
        assert_eq!(amount("1d6h 2h", 'h'), 8);
        assert_eq!(amount("10d", 'd'), 10);
        assert_eq!(amount("10d", 'w'), 0);
        assert_eq!(amount("", 'd'), 0);
    }
}
