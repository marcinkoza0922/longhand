//! Project settings › Units & Travel page: custom units & currencies
//! (`codex/units.toml`), coordinate frames (`codex/travel/frames.toml`),
//! custom travel modes (`codex/travel/modes.toml`, with an Advanced fold for
//! brachistochrone & non-Euclidean models), and travel continuity checks.

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::world::{
    CoordinateFrame, FrameKind, Quantity, TravelMedium, TravelMode, TravelModel, UnitDef,
};

use super::super::Workspace;
use crate::sheet::{Choice, ChoiceState, choice_state};

mod render;

pub(super) struct Page {
    workspace: WeakEntity<Workspace>,
    // Custom unit form
    unit_id: Entity<InputState>,
    unit_singular: Entity<InputState>,
    unit_plural: Entity<InputState>,
    unit_dim: Entity<InputState>,
    unit_base: bool,
    unit_value: Entity<InputState>,
    unit_in: Entity<InputState>,
    // Coordinate frame form
    frame_name: Entity<InputState>,
    frame_kind: Entity<ChoiceState>,
    frame_unit: Entity<InputState>,
    // Travel mode form
    mode_name: Entity<InputState>,
    mode_medium: Entity<ChoiceState>,
    mode_max_speed: Entity<InputState>,
    mode_typical_speed: Entity<InputState>,
    mode_hours: Entity<InputState>,
    mode_overhead: Entity<InputState>,
    // Advanced travel mode fold
    advanced_open: bool,
    mode_model: Entity<ChoiceState>,
    mode_accel: Entity<InputState>,
    mode_dim: Entity<InputState>,
    mode_rate: Entity<InputState>,
    error: Option<String>,
}

impl Page {
    pub(super) fn new(workspace: WeakEntity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |ph: &'static str, def: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(ph).default_value(def))
        };
        let frame_kind = choice_state(
            FrameKind::ALL.into_iter().map(|k| Choice::new(k.label(), Some(frame_kind_key(k).into()))).collect(),
            Some("planar_2d".into()),
            window,
            cx,
        );
        let mode_medium = choice_state(
            TravelMedium::BUILTIN.into_iter().map(|m| Choice::new(m, Some(m.into()))).collect(),
            Some("land".into()),
            window,
            cx,
        );
        let mode_model = choice_state(
            vec![
                Choice::new(TravelModel::ConstantSpeed.label(), Some("constant_speed".into())),
                Choice::new(TravelModel::Brachistochrone.label(), Some("brachistochrone".into())),
                Choice::new(TravelModel::NonEuclidean.label(), Some("non_euclidean".into())),
            ],
            Some("constant_speed".into()),
            window,
            cx,
        );
        Self {
            workspace,
            unit_id: input("ID (e.g. league, gp, jump)", "", window, cx),
            unit_singular: input("Singular (e.g. league)", "", window, cx),
            unit_plural: input("Plural (e.g. leagues)", "", window, cx),
            unit_dim: input("Dimension (length, mass, currency:name, hyperspace)", "length", window, cx),
            unit_base: false,
            unit_value: input("Multiplier (e.g. 4.8)", "", window, cx),
            unit_in: input("In unit (e.g. km, pace, copper)", "km", window, cx),
            frame_name: input("Frame name (e.g. World Map, Milky Way)", "", window, cx),
            frame_kind,
            frame_unit: input("Axis unit or planet radius (e.g. km, ly)", "km", window, cx),
            mode_name: input("Mode name (e.g. Dragon, Airship, Hyperdrive)", "", window, cx),
            mode_medium,
            mode_max_speed: input("Max speed / floor (e.g. 80 km/h, 0.2 c)", "", window, cx),
            mode_typical_speed: input("Typical speed (optional)", "", window, cx),
            mode_hours: input("Max hours/day (blank = 24)", "", window, cx),
            mode_overhead: input("Overhead (e.g. 1h, optional)", "", window, cx),
            advanced_open: false,
            mode_model,
            mode_accel: input("Acceleration (e.g. 1 g)", "", window, cx),
            mode_dim: input("Custom dimension (e.g. hyperspace)", "", window, cx),
            mode_rate: input("Min time / unit (e.g. 4h)", "", window, cx),
            error: None,
        }
    }

    fn add_unit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.unit_id.read(cx).value().trim().to_owned();
        if id.is_empty() {
            self.error = Some("Enter a unit ID.".into());
            cx.notify();
            return;
        }
        let singular = self.unit_singular.read(cx).value().trim().to_owned();
        let singular = if singular.is_empty() { id.clone() } else { singular };
        let plural = self.unit_plural.read(cx).value().trim().to_owned();
        let dimension = self.unit_dim.read(cx).value().trim().to_owned();
        if dimension.is_empty() {
            self.error = Some("Enter a dimension (for example, length or currency:calder).".into());
            cx.notify();
            return;
        }
        let (value, in_unit) = if self.unit_base {
            (None, None)
        } else {
            let val_s = self.unit_value.read(cx).value().trim().to_owned();
            let Ok(v) = val_s.parse::<f64>() else {
                self.error = Some("Enter a positive conversion multiplier, or check Base unit.".into());
                cx.notify();
                return;
            };
            let target = self.unit_in.read(cx).value().trim().to_owned();
            (Some(v), (!target.is_empty()).then_some(target))
        };
        let def = UnitDef {
            id,
            singular,
            plural,
            symbol: None,
            aliases: Vec::new(),
            dimension,
            base: self.unit_base,
            value,
            in_unit,
            note: String::new(),
        };
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            let r = ws.project.upsert_unit(def);
            if r.is_ok() {
                ws.commit(None, cx);
                ws.refresh_sheet_knowledge(cx);
            }
            r
        });
        match res {
            Ok(()) => {
                self.error = None;
                self.unit_id.update(cx, |i, cx| i.set_value("", window, cx));
                self.unit_singular.update(cx, |i, cx| i.set_value("", window, cx));
                self.unit_plural.update(cx, |i, cx| i.set_value("", window, cx));
                self.unit_value.update(cx, |i, cx| i.set_value("", window, cx));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    fn delete_unit(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        ws.update(cx, |ws, cx| {
            if ws.project.delete_unit(&id).is_ok() {
                ws.commit(None, cx);
                ws.refresh_sheet_knowledge(cx);
            }
        });
        cx.notify();
    }

    fn add_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.frame_name.read(cx).value().trim().to_owned();
        let Some(id) = Slug::from_title(&name) else {
            self.error = Some("Enter a coordinate frame name.".into());
            cx.notify();
            return;
        };
        let kind = match self.frame_kind.read(cx).selected_value().and_then(Option::as_deref) {
            Some("spherical") => FrameKind::Spherical,
            Some("space_3d") => FrameKind::Space3d,
            _ => FrameKind::Planar2d,
        };
        let u_text = self.frame_unit.read(cx).value().trim().to_owned();
        let (unit, radius) = match kind {
            FrameKind::Spherical => (None, (!u_text.is_empty()).then(|| Quantity::parse_text(&u_text)).transpose().ok().flatten()),
            FrameKind::Planar2d | FrameKind::Space3d => ((!u_text.is_empty()).then_some(u_text), None),
        };
        let frame = CoordinateFrame { id, name, kind, unit, radius, note: String::new() };
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            let r = ws.project.upsert_frame(frame);
            if r.is_ok() {
                ws.commit(None, cx);
                ws.refresh_sheet_knowledge(cx);
            }
            r
        });
        match res {
            Ok(()) => {
                self.error = None;
                self.frame_name.update(cx, |i, cx| i.set_value("", window, cx));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    fn delete_frame(&mut self, id: Slug, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        ws.update(cx, |ws, cx| {
            if ws.project.delete_frame(&id).is_ok() {
                ws.commit(None, cx);
                ws.refresh_sheet_knowledge(cx);
            }
        });
        cx.notify();
    }

    fn add_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.mode_name.read(cx).value().trim().to_owned();
        let Some(id) = Slug::from_title(&name) else {
            self.error = Some("Enter a travel mode name.".into());
            cx.notify();
            return;
        };
        let medium = self
            .mode_medium
            .read(cx)
            .selected_value()
            .and_then(Option::as_deref)
            .map(TravelMedium::from_str_lossy)
            .unwrap_or(TravelMedium::Land);
        let model = match self.mode_model.read(cx).selected_value().and_then(Option::as_deref) {
            Some("brachistochrone") => TravelModel::Brachistochrone,
            Some("non_euclidean") => TravelModel::NonEuclidean,
            _ => TravelModel::ConstantSpeed,
        };
        let parse_q = |input: &Entity<InputState>, cx: &App| -> Result<Option<Quantity>, String> {
            let s = input.read(cx).value().trim().to_owned();
            if s.is_empty() { Ok(None) } else { Quantity::parse_text(&s).map(Some).map_err(|e| e.to_string()) }
        };
        let max_speed = match parse_q(&self.mode_max_speed, cx) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        let typical_speed = match parse_q(&self.mode_typical_speed, cx) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        let accel = match parse_q(&self.mode_accel, cx) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        let hours_s = self.mode_hours.read(cx).value().trim().to_owned();
        let max_hours_per_day = if hours_s.is_empty() {
            None
        } else {
            match hours_s.parse::<f64>() {
                Ok(h) if h > 0.0 => Some(h),
                _ => {
                    self.error = Some("Max hours / day must be a positive number.".into());
                    cx.notify();
                    return;
                }
            }
        };
        let overhead_s = self.mode_overhead.read(cx).value().trim().to_owned();
        let dim_s = self.mode_dim.read(cx).value().trim().to_owned();
        let rate_s = self.mode_rate.read(cx).value().trim().to_owned();
        let mode = TravelMode {
            id,
            name,
            medium,
            model,
            max_speed,
            typical_speed,
            max_hours_per_day,
            fixed_overhead: (!overhead_s.is_empty()).then_some(overhead_s),
            accel,
            dimension: (!dim_s.is_empty()).then_some(dim_s),
            min_time_per_unit: (!rate_s.is_empty()).then_some(rate_s),
            valid: None,
            note: String::new(),
            from_vehicle: None,
        };
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            let r = ws.project.upsert_travel_mode(mode);
            if r.is_ok() {
                ws.commit(None, cx);
                ws.refresh_sheet_knowledge(cx);
            }
            r
        });
        match res {
            Ok(()) => {
                self.error = None;
                self.mode_name.update(cx, |i, cx| i.set_value("", window, cx));
                self.mode_max_speed.update(cx, |i, cx| i.set_value("", window, cx));
                self.mode_typical_speed.update(cx, |i, cx| i.set_value("", window, cx));
                self.mode_hours.update(cx, |i, cx| i.set_value("", window, cx));
                self.mode_overhead.update(cx, |i, cx| i.set_value("", window, cx));
                self.mode_accel.update(cx, |i, cx| i.set_value("", window, cx));
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    fn delete_mode(&mut self, id: Slug, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        ws.update(cx, |ws, cx| {
            if ws.project.delete_travel_mode(&id).is_ok() {
                ws.commit(None, cx);
                ws.refresh_sheet_knowledge(cx);
            }
        });
        cx.notify();
    }
}

fn frame_kind_key(k: FrameKind) -> &'static str {
    match k {
        FrameKind::Planar2d => "planar_2d",
        FrameKind::Spherical => "spherical",
        FrameKind::Space3d => "space_3d",
    }
}
