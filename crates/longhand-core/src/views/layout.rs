//! Two passes give every layer on a named scale the same domain. Gaps break paths.

use super::{Binding, Layer, MAX_MARKS, Mark, Scale, ScaleType, Select, View, cancelled, column};
use crate::dataset::{self, Row, Table, Type};
use crate::num::LossyFrom as _;
use crate::{Project, Slug};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;

pub(super) const LEFT: f64 = 148.;
pub(super) const TOP: f64 = 94.;
pub(super) const WIDTH: f64 = 776.;
pub(super) const HEIGHT: f64 = 346.;

#[derive(Clone, Debug)]
pub struct Hit {
    pub source: String,
    pub row: usize,
    pub x: f64,
    pub y: f64,
    pub end: Option<Slug>,
    pub select: Option<Select>,
    pub(super) mark: Mark,
    pub(super) other: Option<(f64, f64)>,
    pub(super) size: f64,
    pub(super) cell: Option<(f64, f64)>,
    pub(super) intensity: Option<f64>,
    pub(super) color: usize,
    pub(super) label: String,
    pub(super) points: bool,
}

#[derive(Default)]
pub struct Graphic {
    pub hits: Vec<Hit>,
    pub(super) ticks: Vec<(bool, f64, String)>,
    pub(super) titles: Vec<(bool, String)>,
    pub(super) legend: Vec<String>,
    pub(super) heat_key: Option<String>,
    pub(super) nodes: Vec<((f64, f64), String)>,
    pub(super) markers: Vec<(f64, String)>,
}

struct Domain<'a> {
    scale: &'a Scale,
    horizontal: Option<bool>,
    categories: BTreeMap<String, usize>,
    low: f64,
    high: f64,
    dates: BTreeMap<i64, String>,
}

fn display(p: &Project, binding: &Binding, row: &Row) -> String {
    let value = binding.get(row);
    if value.is_null() {
        return "Missing".into();
    }
    if let Some(key) = binding.field.as_deref()
        && matches!(key, "entry" | "pov" | "who" | "location" | "participants")
        && let Some(entity) = value.as_str().and_then(|s| Slug::new(s).ok()).and_then(|id| p.entity(&id))
    {
        return entity.meta().name.clone();
    }
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

type Places = BTreeMap<String, (f64, f64)>;

fn places(p: &Project, table: &Table) -> Result<Places, String> {
    let q = dataset::Query {
        scope: table.scope,
        book: table.book.clone(),
        columns: vec!["scene".into(), "start_words".into(), "position".into()],
        ..Default::default()
    };
    let scenes = dataset::for_view(p, &q, 100_000)?;
    Ok(scenes
        .rows
        .into_iter()
        .filter_map(|row| {
            Some((
                row.values.get("scene")?.as_str()?.to_owned(),
                (row.values.get("start_words")?.as_f64()?, row.values.get("position")?.as_f64()?),
            ))
        })
        .collect())
}

impl Domain<'_> {
    fn check(&mut self, binding: &Binding, table: &Table, horizontal: bool) -> Result<(), String> {
        if self.horizontal.replace(horizontal).is_some_and(|h| h != horizontal) {
            return Err("Use separate scales for horizontal and vertical positions.".into());
        }
        let kind = binding.check(&table.columns)?;
        let valid = match self.scale.kind {
            ScaleType::Categorical => true,
            ScaleType::Calendar => matches!(kind, Type::Date | Type::Number),
            ScaleType::Numeric => kind == Type::Number,
            ScaleType::ManuscriptScenes | ScaleType::ManuscriptWords => {
                matches!(kind, Type::Number | Type::Reference) || binding.value.as_ref().is_some_and(Value::is_string)
            }
        };
        if !valid {
            return Err(format!(
                "“{}” cannot use {:?}. Choose a compatible column or a categorical scale.",
                binding.field.as_deref().unwrap_or("constant"),
                self.scale.kind
            ));
        }
        Ok(())
    }

    fn raw(&mut self, p: &Project, binding: &Binding, row: &Row, scenes: &Places) -> Option<f64> {
        let v = binding.get(row);
        if self.scale.kind == ScaleType::Categorical {
            let label = display(p, binding, row);
            let next = self.categories.len();
            return Some(f64::lossy_from(*self.categories.entry(label).or_insert(next)));
        }
        let n = match self.scale.kind {
            ScaleType::ManuscriptWords | ScaleType::ManuscriptScenes if v.is_string() => {
                let (words, position) = scenes.get(v.as_str()?)?;
                if self.scale.kind == ScaleType::ManuscriptWords { *words } else { *position }
            }
            ScaleType::Calendar => {
                let tick = v
                    .as_i64()
                    .or_else(|| crate::fields::Field::date_tick(p, v).ok())
                    .or_else(|| v.as_str()?.parse::<jiff::Timestamp>().ok().map(|t| t.as_second()))
                    .or_else(|| p.calendars().span(v.as_str()?, None).ok().map(|s| s.start))?;
                let date = row
                    .values
                    .get("time")
                    .and_then(Value::as_str)
                    .or_else(|| v.get("at").and_then(Value::as_str))
                    .or_else(|| v.as_str());
                if let Some(date) = date {
                    self.dates.insert(tick, date.into());
                }
                f64::lossy_from(tick)
            }
            ScaleType::ManuscriptWords | ScaleType::ManuscriptScenes | ScaleType::Numeric | ScaleType::Categorical => {
                v.as_f64()?
            }
        };
        if !n.is_finite() {
            return None;
        }
        self.low = self.low.min(n);
        self.high = self.high.max(n);
        Some(n)
    }

    fn finish(&mut self, key: &str, graphic: &mut Graphic, warnings: &mut Vec<String>) -> Result<(), String> {
        let Some(h) = self.horizontal else { return Ok(()) };
        let s = self.scale;
        if let Some(label) = &s.label {
            graphic.titles.push((h, label.clone()));
        }
        if s.kind == ScaleType::Categorical {
            if s.min.is_some() || s.max.is_some() {
                return Err(format!("Remove numeric bounds from categorical scale {key}."));
            }
            self.low = -0.5;
            self.high = f64::lossy_from(self.categories.len().max(1)) - 0.5;
            let stride = self.categories.len().div_ceil(if h { 7 } else { 16 }).max(1);
            if stride > 1 {
                warnings.push(format!("Scale {key} shows every {stride}th label. See the table for all values."));
            }
            for (label, i) in &self.categories {
                if i % stride == 0 {
                    graphic.ticks.push((h, self.coord(f64::lossy_from(*i)), label.clone()));
                }
            }
            return Ok(());
        }
        if matches!(s.kind, ScaleType::ManuscriptScenes | ScaleType::ManuscriptWords) {
            self.low = self.low.min(0.);
        }
        if !self.low.is_finite() {
            self.low = s.max.unwrap_or(1.) - 1.;
        }
        if !self.high.is_finite() {
            self.high = s.min.unwrap_or(0.) + 1.;
        }
        self.low = s.min.unwrap_or(self.low);
        self.high = s.max.unwrap_or(self.high);
        if self.low >= self.high {
            if s.max.is_none() {
                self.high = self.low + 1.;
            } else if s.min.is_none() {
                self.low = self.high - 1.;
            }
        }
        let span = self.high - self.low;
        if !span.is_finite() || span <= 0. {
            return Err(format!("Scale {key} needs finite bounds with min below max."));
        }
        if !self.dates.is_empty() {
            let mut last = f64::NEG_INFINITY;
            for (n, date) in &self.dates {
                let t = (f64::lossy_from(*n) - self.low) / span;
                if (0.0..=1.0).contains(&t) && t - last > 0.16 {
                    graphic.ticks.push((h, self.coord(f64::lossy_from(*n)), date.clone()));
                    last = t;
                }
            }
        } else {
            for i in 0..=4 {
                let n = self.low + (f64::from(i) / 4.) * span;
                let label = format!("{n:.2}").trim_end_matches('0').trim_end_matches('.').to_owned();
                graphic.ticks.push((h, self.coord(n), label));
            }
        }
        Ok(())
    }

    fn coord(&self, n: f64) -> f64 {
        let ratio = (n - self.low) / (self.high - self.low);
        if self.horizontal == Some(true) { LEFT + ratio * WIDTH } else { TOP + (1. - ratio) * HEIGHT }
    }
}

type Domains<'a> = BTreeMap<&'a str, Domain<'a>>;

fn key(b: &Binding) -> &str {
    b.scale.as_deref().unwrap_or_default()
}

fn check(layer: &Layer, table: &Table, domains: &mut Domains<'_>) -> Result<(), String> {
    for (b, h) in [(&layer.x, true), (&layer.y, false)]
        .into_iter()
        .chain(layer.x2.iter().map(|b| (b, true)))
        .chain(layer.y2.iter().map(|b| (b, false)))
    {
        let Some(domain) = domains.get_mut(key(b)) else {
            return Err(format!("Unknown scale “{}”. Choose from {:?}.", key(b), domains.keys()));
        };
        domain.check(b, table, h)?;
        if layer.mark == Mark::Bar && !h {
            domain.low = domain.low.min(0.);
            domain.high = domain.high.max(0.);
        }
    }
    for b in [&layer.color, &layer.label, &layer.group, &layer.size].into_iter().flatten() {
        b.check(&table.columns)?;
        if b.scale.is_some() {
            return Err("Use named scales only for positions.".into());
        }
    }
    if let Some(b) = &layer.size
        && b.check(&table.columns)? != Type::Number
    {
        return Err("Size needs a numeric field or constant.".into());
    }
    if layer.mark == Mark::Bar && domains.get(key(&layer.y)).is_some_and(|d| d.scale.kind != ScaleType::Numeric) {
        return Err("Bar height requires a numeric scale.".into());
    }
    if layer.mark == Mark::Arrow && layer.x2.is_none() && layer.y2.is_none() {
        return Err("An arrow needs an x2 or y2 endpoint.".into());
    }
    if layer.mark == Mark::Text && layer.label.is_none() {
        return Err("A text mark needs a label.".into());
    }
    for marker in &layer.markers {
        column(&table.columns, marker)?;
    }
    Ok(())
}

pub(super) fn build(
    view: &View,
    tables: &BTreeMap<String, Table>,
    project: &Project,
    warnings: &mut Vec<String>,
    cancel: &AtomicBool,
) -> Result<Graphic, String> {
    let mut graphic = Graphic::default();
    let mut domains: Domains<'_> = view
        .scales
        .iter()
        .map(|(name, scale)| {
            (
                name.as_str(),
                Domain {
                    scale,
                    horizontal: None,
                    categories: BTreeMap::new(),
                    low: f64::INFINITY,
                    high: f64::NEG_INFINITY,
                    dates: BTreeMap::new(),
                },
            )
        })
        .collect();
    let mut positions = Places::new();
    let mut budget = MAX_MARKS;
    let mut runs = Vec::new();
    for (i, layer) in view.layers.iter().enumerate() {
        cancelled(cancel)?;
        let table = tables
            .get(&layer.source)
            .ok_or_else(|| format!("Layer {} needs a source from {:?}.", i + 1, tables.keys()))?;
        check(layer, table, &mut domains).map_err(|e| format!("Layer {} · {e}", i + 1))?;
        if layer.hidden {
            continue;
        }
        budget = budget
            .checked_sub(table.rows.len())
            .ok_or(format!("More than {MAX_MARKS} marks. Hide a layer or filter its source."))?;
        if positions.is_empty()
            && domains
                .values()
                .any(|d| matches!(d.scale.kind, ScaleType::ManuscriptWords | ScaleType::ManuscriptScenes))
        {
            positions = places(project, table)?;
        }
        let mut missing = 0;
        let mut raw = Vec::new();
        for row in &table.rows {
            let mut read = |b: &Binding| domains.get_mut(key(b))?.raw(project, b, row, &positions);
            let a = read(&layer.x).zip(read(&layer.y));
            let b = read(layer.x2.as_ref().unwrap_or(&layer.x)).zip(read(layer.y2.as_ref().unwrap_or(&layer.y)));
            if a.is_none() || b.is_none() {
                missing += 1;
            }
            raw.push(a.zip(b));
        }
        if missing > 0 {
            warnings
                .push(format!("Layer {} · {missing} missing values or unresolved endpoints. Gaps left open.", i + 1));
        }
        runs.push((layer, table, raw));
    }
    for (name, domain) in &mut domains {
        domain.finish(name, &mut graphic, warnings)?;
    }
    let mut labels = super::render::Labels::default();
    for (layer, table, raw) in runs {
        cancelled(cancel)?;
        let mut last = BTreeMap::new();
        let mut markers = BTreeSet::new();
        let mut clipped = 0;
        let mut omitted = 0;
        let mut nodes = BTreeMap::new();
        let heat = if layer.mark == Mark::Rectangle
            && layer.color.as_ref().is_some_and(|b| b.check(&table.columns) == Ok(Type::Number))
        {
            let color = layer.color.as_ref().expect("numeric binding");
            let (min, max) = table
                .rows
                .iter()
                .filter_map(|row| color.get(row).as_f64())
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), n| (a.min(n), b.max(n)));
            if min.is_finite() && max.is_finite() {
                graphic.heat_key = Some(format!("{min}  →  {max}"));
                Some((min, max))
            } else {
                None
            }
        } else {
            None
        };
        let cell = if layer.mark == Mark::Rectangle && layer.size.is_none() && layer.x2.is_none() && layer.y2.is_none()
        {
            let count = |b: &Binding| domains.get(key(b)).map_or(0, |d| d.categories.len());
            let (nx, ny) = (count(&layer.x), count(&layer.y));
            (nx > 0 && ny > 0).then(|| (WIDTH / f64::lossy_from(nx) * 0.48, HEIGHT / f64::lossy_from(ny) * 0.48))
        } else {
            None
        };
        if layer.mark == Mark::Network {
            for row in &table.rows {
                for b in [&layer.x, &layer.y] {
                    let n = nodes.len();
                    nodes.entry(display(project, b, row)).or_insert(n);
                }
            }
        }
        let network = |name: &str| {
            let n = nodes.get(name).copied().unwrap_or_default();
            let angle = f64::lossy_from(n) * std::f64::consts::TAU / f64::lossy_from(nodes.len().max(1));
            (LEFT + WIDTH * (0.5 + angle.cos() * 0.41), TOP + HEIGHT * (0.5 + angle.sin() * 0.43))
        };
        for (ix, (row, pair)) in table.rows.iter().zip(raw).enumerate() {
            let group = layer.group.as_ref().map(|b| display(project, b, row));
            let Some(((x, y), (u, v))) = pair else {
                last.remove(&group);
                continue;
            };
            let coord = |b: &Binding, n: f64| domains.get(key(b)).expect("validated domain").coord(n);
            let (mut x, mut y) = (coord(&layer.x, x), coord(&layer.y, y));
            let end =
                (coord(layer.x2.as_ref().unwrap_or(&layer.x), u), coord(layer.y2.as_ref().unwrap_or(&layer.y), v));
            let inside = |(x, y)| (LEFT..=LEFT + WIDTH).contains(&x) && (TOP..=TOP + HEIGHT).contains(&y);
            if !inside((x, y)) || !inside(end) {
                clipped += 1;
                last.remove(&group);
                continue;
            }
            let mut size = layer.size.as_ref().and_then(|b| b.get(row).as_f64()).unwrap_or(5.);
            if !(0.5..=80.).contains(&size) {
                return Err(format!("Layer {} row {} needs a size from 0.5 to 80.", layer.source, ix + 1));
            }
            let other = match layer.mark {
                Mark::Line | Mark::Path => last.insert(group, (x, y)),
                Mark::Arrow => Some(end),
                Mark::Rectangle if layer.x2.is_some() || layer.y2.is_some() => Some(end),
                Mark::Bar => {
                    let base = coord(&layer.y, 0.).clamp(TOP, TOP + HEIGHT);
                    size = (WIDTH / f64::lossy_from(table.rows.len().max(1)) * 0.65).clamp(1., 90.);
                    Some((x, base))
                }
                Mark::Network => {
                    (x, y) = network(&display(project, &layer.x, row));
                    Some(network(&display(project, &layer.y, row)))
                }
                Mark::Point | Mark::Text | Mark::Rectangle => None,
            };
            let label = layer.label.as_ref().map(|b| display(project, b, row)).unwrap_or_default();
            let intensity = heat.and_then(|(min, max)| {
                let n = layer.color.as_ref()?.get(row).as_f64()?;
                let factor = if max > min { (n - min) / (max - min) } else { 1. };
                Some(0.12 + 0.62 * factor)
            });
            let color = layer.color.as_ref().filter(|_| intensity.is_none()).map_or(0, |b| {
                let name = display(project, b, row);
                graphic.legend.iter().position(|s| s == &name).unwrap_or_else(|| {
                    graphic.legend.push(name);
                    graphic.legend.len() - 1
                })
            });
            for marker in &layer.markers {
                if let Some(value) = row.values.get(marker).and_then(Value::as_str)
                    && markers.insert(value)
                {
                    graphic.markers.push((x, value.into()));
                }
            }
            let target = layer.x2.iter().chain(layer.y2.iter()).find_map(|b| {
                let id = b.get(row).as_str()?;
                positions.contains_key(id).then(|| Slug::new(id).ok()).flatten()
            });
            let mut hit = Hit {
                source: layer.source.clone(),
                row: ix,
                x,
                y,
                other,
                size,
                color,
                label,
                cell,
                intensity,
                mark: layer.mark,
                points: layer.points,
                end: target,
                select: layer.select,
            };
            if !hit.label.is_empty() && !labels.reserve(&hit) {
                omitted += 1;
                hit.label.clear();
            }
            graphic.hits.push(hit);
        }
        if clipped > 0 {
            warnings.push(format!("{clipped} values outside the displayed range."));
        }
        if omitted > 0 {
            warnings.push(format!("{omitted} long or crowded labels omitted. Inspect the rows in the table."));
        }
        if !nodes.is_empty() {
            for name in nodes.keys() {
                graphic.nodes.push((network(name), name.clone()));
            }
            if nodes.len() > 18 {
                warnings.push("Network labels limited to 18. See all edges in the table.".into());
            }
            graphic.ticks.clear();
        }
    }
    if graphic.legend.len() > 6 || graphic.markers.len() > 6 {
        warnings.push("Only the first six legend entries or markers fit. See the table for all values.".into());
    }
    Ok(graphic)
}
