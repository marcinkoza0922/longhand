//! Standard charts compile to ordinary editable layers and scales.

use super::{Axis, Binding, Chart, Column, Kind, Layer, Mark, Query, Scale, ScaleType, Type, View, column};

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::Table,
        Self::Bar,
        Self::Line,
        Self::Scatter,
        Self::Distribution,
        Self::Heatmap,
        Self::Matrix,
        Self::Timeline,
        Self::Swimlane,
        Self::Network,
    ];

    pub fn compatible(self, c: &Column, horizontal: bool) -> bool {
        if c.list {
            return false;
        }
        let continuous = c.kind == Type::Number || c.kind == Type::Date;
        match self {
            Self::Table | Self::Distribution | Self::Heatmap | Self::Matrix => true,
            Self::Bar => horizontal || c.kind == Type::Number,
            Self::Line | Self::Scatter => {
                if horizontal {
                    continuous
                } else {
                    c.kind == Type::Number
                }
            }
            Self::Timeline | Self::Swimlane => !horizontal || continuous,
            Self::Network => matches!(c.kind, Type::Reference | Type::Text),
        }
    }

    pub fn needs(self) -> &'static str {
        match self {
            Self::Line | Self::Scatter => "Choose a number or date for X and a number for Y.",
            Self::Bar => "Choose a category and a numeric height.",
            Self::Timeline | Self::Swimlane => "Choose a date, tick or position and a lane.",
            Self::Network => "Choose two text or reference columns. Expand lists first.",
            Self::Table | Self::Distribution | Self::Heatmap | Self::Matrix => {
                "Choose scalar columns. Expand lists first."
            }
        }
    }
}

impl Chart {
    pub fn new(kind: Kind, x: String, y: String) -> Self {
        Self {
            kind,
            x,
            y,
            label: None,
            point_color: None,
            points: true,
            markers: Vec::new(),
            x_axis: Axis::default(),
            y_axis: Axis::default(),
        }
    }

    pub fn group_counts(&self, query: &mut Query) {
        if matches!(self.kind, Kind::Distribution | Kind::Heatmap | Kind::Matrix) && query.measure.is_none() {
            query.group_by = vec![self.x.clone()];
            if self.kind != Kind::Distribution && self.y != self.x {
                query.group_by.push(self.y.clone());
            }
            query.columns.clear();
            query.measure = Some("count()".into());
        }
    }
}

fn scale(c: &Column, axis: &Axis, categorical: bool) -> Scale {
    let kind = if categorical {
        ScaleType::Categorical
    } else {
        match c.kind {
            Type::Number if matches!(c.key.as_str(), "word_offset" | "start_words" | "end_words") => {
                ScaleType::ManuscriptWords
            }
            Type::Number if c.key == "position" => ScaleType::ManuscriptScenes,
            Type::Number if c.key == "tick" => ScaleType::Calendar,
            Type::Number => ScaleType::Numeric,
            Type::Date => ScaleType::Calendar,
            Type::Reference | Type::Text | Type::Boolean => ScaleType::Categorical,
        }
    };
    let label = axis.label.clone().unwrap_or_else(|| match c.unit.as_deref() {
        Some(unit) if !c.label.to_lowercase().contains(unit) => format!("{} ({unit})", c.label),
        _ => c.label.clone(),
    });
    Scale { kind, label: Some(label), min: axis.min, max: axis.max }
}

impl View {
    pub fn expose(&mut self, columns: &[Column]) -> Result<(), String> {
        let Some(c) = &self.chart else { return Ok(()) };
        let k = c.kind;
        if k == Kind::Table {
            return Ok(());
        }
        let x = column(columns, &c.x)?;
        let y = column(columns, if k == Kind::Distribution { "value" } else { &c.y })?;
        if !k.compatible(x, true) || !k.compatible(y, false) {
            return Err(k.needs().into());
        }
        let cells = matches!(k, Kind::Heatmap | Kind::Matrix);
        let color = c.point_color.as_deref().or(cells.then_some("value"));
        let label = c.label.as_deref().or(if cells { Some("value") } else { c.point_color.as_deref() });
        let mark = match k {
            Kind::Bar | Kind::Distribution => Mark::Bar,
            Kind::Line => Mark::Line,
            Kind::Heatmap | Kind::Matrix => Mark::Rectangle,
            Kind::Network => Mark::Network,
            Kind::Scatter | Kind::Timeline | Kind::Swimlane | Kind::Table => Mark::Point,
        };
        self.scales.insert("x".into(), scale(x, &c.x_axis, cells || mark == Mark::Bar));
        let mut vertical = scale(y, &c.y_axis, cells || k == Kind::Swimlane);
        if mark == Mark::Bar {
            vertical.kind = ScaleType::Numeric;
        }
        self.scales.insert("y".into(), vertical);
        let b = |s: &str| Binding::column(s, None);
        self.layers.push(Layer {
            source: "data".into(),
            mark,
            x: Binding::column(&x.key, Some("x")),
            y: Binding::column(&y.key, Some("y")),
            x2: None,
            y2: None,
            color: color.map(b),
            label: label.map(b),
            size: None,
            group: None,
            hidden: false,
            points: c.points,
            markers: c.markers.clone(),
            select: self.interaction.as_ref().map(|i| i.select),
        });
        c.group_counts(&mut self.query);
        let q = std::mem::take(&mut self.query);
        self.query.scope = q.scope;
        self.query.book.clone_from(&q.book);
        self.sources.insert("data".into(), Query { book: None, scope: Default::default(), ..q });
        self.chart = None;
        self.interaction = None;
        Ok(())
    }
}
