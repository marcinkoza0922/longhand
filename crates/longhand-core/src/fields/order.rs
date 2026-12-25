//! Sort keys for custom planning fields (shared by outline and dataset tables).

use serde_json::Value;

use super::{Field, FieldKind};
use crate::Project;

/// A numeric key compares both encodings of zero equally. JSON numbers are finite.
#[derive(Debug, Clone, Copy)]
pub struct Number(f64);

impl Ord for Number {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.partial_cmp(&other.0).expect("finite field values")
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Number {}

/// The outline and dataset tables use the same sort key. Missing or
/// unparseable numbers and dates stay at the end in either direction.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Order {
    Number(Number),
    Date(i64),
    Choices(Vec<usize>),
    Text(String),
}

impl Field {
    pub fn order(&self, project: &Project, value: &Value) -> Option<Order> {
        if value.is_null() {
            return None;
        }
        match self.kind {
            FieldKind::Date => Self::date_tick(project, value).ok().map(Order::Date),
            FieldKind::Number => Some(Order::Number(Number(value.as_f64()?))),
            FieldKind::Quantity => {
                let qty = crate::world::Quantity::from_json(value).ok()?;
                let (_, base) = project.units().to_base(&qty, self.dimension.as_deref(), project.default_hours_per_day()).ok()?;
                base.is_finite().then_some(Order::Number(Number(base)))
            }
            FieldKind::Enum => {
                let items = value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice);
                let mut ranks = items
                    .iter()
                    .map(|v| self.options.iter().position(|option| option == v).unwrap_or(usize::MAX))
                    .collect::<Vec<_>>();
                ranks.sort_unstable();
                Some(Order::Choices(ranks))
            }
            FieldKind::Bool
            | FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::List
            | FieldKind::Time
            | FieldKind::Ref
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => Some(Order::Text(self.display(project, value).to_lowercase())),
        }
    }
}
