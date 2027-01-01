//! Shared MCP document selectors and exact review locations.

use crate::{tools::Args, write::refused};
use longhand_core::{
    Project,
    review::{Document, ReviewKey, Target, TextSlot},
};

pub fn document(args: &Args) -> Result<Option<Document>, String> {
    match (args.slug("scene")?, args.slug("entry")?) {
        (Some(_), Some(_)) => Err("Choose either scene or entry.".into()),
        (Some(id), None) => Ok(Some(Document::Scene(id))),
        (None, Some(id)) => Ok(Some(Document::Entry(id))),
        (None, None) => Ok(None),
    }
}

pub fn required_document(args: &Args) -> Result<Document, String> {
    document(args)?.ok_or_else(|| "Give a scene or entry.".into())
}

pub fn location(project: &Project, args: &Args) -> Result<Target, String> {
    let doc = required_document(args)?;
    let slot = args.str("slot")?;
    let key = args.str("key")?;
    let quote = args.str("quote")?;
    let paragraph = args.positive("paragraph")?;
    let occurrence = args.positive("occurrence")?;
    let text = match (&doc, slot, key) {
        (Document::Scene(id), None, None) => {
            crate::read::find_document(project, id)?;
            None
        }
        (Document::Entry(id), Some("entry"), None) if quote.is_none() => {
            if paragraph.is_some() || occurrence.is_some() {
                return Err("Paragraph and occurrence require a quote.".into());
            }
            return Ok(Target::Entry(id.clone()));
        }
        (Document::Entry(id), Some("field"), Some(key)) if quote.is_none() => {
            if paragraph.is_some() || occurrence.is_some() {
                return Err("Paragraph and occurrence require a quote.".into());
            }
            return Ok(Target::Field(id.clone(), key.into()));
        }
        (Document::Entry(_), Some("field"), Some(key)) => Some(TextSlot::Field(key.into())),
        (Document::Entry(_), Some("notes"), None) => Some(TextSlot::Notes),
        _ => {
            return Err("Use scene with quote, or entry with slot entry, notes or field. Only field takes key.".into());
        }
    };
    project
        .agent_quote(&doc, text, quote.ok_or("`quote` is required.")?, paragraph, occurrence)
        .map_err(refused)
}

pub fn key(key: &ReviewKey) -> String {
    match key {
        ReviewKey::Scene(scene, id) => format!("scene:{scene}:{id}"),
        ReviewKey::Entry(entry, id) => format!("entry:{entry}:{id}"),
        ReviewKey::Record(id) => format!("record:{id}"),
        ReviewKey::Issue(id) => format!("issue:{id}"),
        ReviewKey::Language { .. } | ReviewKey::Stale(_) => String::new(),
    }
}
