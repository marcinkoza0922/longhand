//! Parsing the arguments of `cargo xtask shot`, as `USAGE` in `main.rs`
//! lists them.

use std::time::Duration;

use super::ShotArgs;
use crate::Result;

/// Binder id prefixes `shot` accepts.
const ITEM_KINDS: &[&str] = &[
    "scene:", "entity:", "note:", "research:", "type:", "event:", "fact:", "thread:", "issue:", "calendar:", "view:", "manual:",
    "settings:", "manuscript:", "section:",
];

impl ShotArgs {
    pub(crate) fn parse(args: &[String]) -> Result<Self> {
        let mut parsed = Self {
            compare: false,
            binary: None,
            items: Vec::new(),
            beside: None,
            hide_navigation: false,
            out: None,
            project: None,
            new_novel: false,
            wait: Duration::from_secs(4),
            window: false,
            scale: 1.,
            size: (1280, 820),
            annotation: None,
            collapse: None,
            keys: None,
            hover: None,
            config: None,
            external: Vec::new(),
            panel: None,
            hide_panels: false,
            view_state: Vec::new(),
            export: None,
            themes: Vec::new(),
            import: None,
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().cloned().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--out" => parsed.out = Some(value("--out")?.into()),
                "--project" => parsed.project = Some(value("--project")?.into()),
                "--new" => parsed.new_novel = true,
                "--annotation" => parsed.annotation = Some(value("--annotation")?),
                "--collapse" => parsed.collapse = Some(value("--collapse")?),
                "--keys" => parsed.keys = Some(value("--keys")?),
                "--hover" => parsed.hover = Some(value("--hover")?),
                "--config" => parsed.config = Some(value("--config")?.into()),
                "--hide-panels" => parsed.hide_panels = true,
                "--beside" => parsed.beside = Some(value("--beside")?),
                "--hide-navigation" => parsed.hide_navigation = true,
                "--import" => parsed.import = Some(value("--import")?),
                "--export" => {
                    let spec = value("--export")?;
                    let (format, layout) = match spec.split_once(':') {
                        Some((format, layout)) => (format.to_owned(), Some(layout.to_owned())),
                        None => (spec, None),
                    };
                    if !["docx", "odt", "epub", "pdf", "md"].contains(&format.as_str()) {
                        return Err(format!("--export takes docx, odt, epub, pdf or md, not {format:?}").into());
                    }
                    if !matches!(layout.as_deref(), None | Some("book" | "manuscript")) {
                        return Err("--export pdf: takes book or manuscript".into());
                    }
                    parsed.export = Some((format, layout));
                }
                "--theme" => parsed.themes.push(value("--theme")?),
                "--view-state" => {
                    let spec = value("--view-state")?;
                    let (key, value) = spec.split_once('=').ok_or("--view-state takes KEY=VALUE")?;
                    parsed.view_state.push((key.into(), value.into()));
                }
                "--external" => {
                    let spec = value("--external")?;
                    let (path, file) = spec.split_once('=').ok_or("--external takes PATH=FILE")?;
                    parsed.external.push((path.into(), file.into()));
                }
                "--panel" => {
                    let tab = value("--panel")?;
                    if !["search", "highlights"].contains(&tab.as_str()) {
                        return Err(format!("--panel must be search or highlights, not {tab:?}").into());
                    }
                    parsed.panel = Some(tab);
                }
                "--wait" => {
                    let seconds: f64 = value("--wait")?.parse().map_err(|_| "--wait takes a number of seconds")?;
                    parsed.wait = Duration::from_secs_f64(seconds.max(0.));
                }
                "--window" => parsed.window = true,
                "--size" => {
                    let size = value("--size")?;
                    let size = size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                    parsed.size = size.filter(|(w, h)| *w >= 200 && *h >= 200).ok_or("--size takes WIDTHxHEIGHT")?;
                }
                "--scale" => {
                    let scale: f32 = value("--scale")?.parse().map_err(|_| "--scale takes a number")?;
                    if !(0.5..=4.).contains(&scale) {
                        return Err("--scale takes a number from 0.5 to 4".into());
                    }
                    parsed.scale = scale;
                }
                flag if flag.starts_with("--") => return Err(format!("unknown option {flag}").into()),
                item => {
                    if item != "welcome" && !ITEM_KINDS.iter().any(|p| item.starts_with(p)) {
                        return Err(format!("{item:?} isn't a binder id (scene:<id>, entity:<id>, view:timeline, …)").into());
                    }
                    parsed.items.push(item.to_owned());
                }
            }
        }
        if parsed.items.is_empty() {
            parsed.items.push("scene:untitled-scene".into());
        }
        Ok(parsed)
    }
}
