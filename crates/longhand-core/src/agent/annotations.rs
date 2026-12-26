//! Agent annotations: adding comments, suggestions and link marks anchored
//! to a quote, resolving the agent's own, and the messages that say where
//! an ambiguous or missing quote occurs.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;

use super::{Agent, AnnotationInput, invalid, no_scene};
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind, Status};
use crate::{Project, Result, Slug};

impl Project {
    /// Add an annotation to a scene, anchored to the quote as the scene is
    /// on disk now, and write the scene's annotations file (merging with
    /// any change made since it was read). Returns the annotation's id and
    /// the file written. An ambiguous or missing quote fails, saying which
    /// paragraphs it occurs in.
    pub fn agent_add_annotation(&mut self, agent: &Agent, input: AnnotationInput) -> Result<(String, PathBuf)> {
        let scene_id = &input.scene;
        if !matches!(input.kind, Kind::Comment | Kind::Suggestion | Kind::Link | Kind::NoLink) {
            return Err(invalid(
                "agents can add comment, suggestion, link and no-link annotations; other kinds are the writer's",
            ));
        }
        let prose = self.scene(scene_id).ok_or_else(|| no_scene(scene_id))?.prose().to_owned();
        let mut set = self.annotations(scene_id);
        let mut annotation = Annotation::new(input.kind.clone(), agent.author());
        annotation.body = input.body.trim().to_owned();

        if input.replacement.is_some() && input.kind != Kind::Suggestion {
            return Err(invalid("replacement is only for suggestions; leave it out, or make the kind suggestion"));
        }
        if input.target.is_some() && input.kind != Kind::Link {
            return Err(invalid("target is only for links; leave it out, or make the kind link"));
        }
        if (input.field.is_some() || input.field_value.is_some()) && input.kind != Kind::Link {
            return Err(invalid("field is only for links; leave it out, or make the kind link"));
        }
        let range = match &input.reply_to {
            Some(parent) => {
                let parent = parent.trim();
                if input.kind != Kind::Comment {
                    return Err(invalid("a reply is a comment: use kind comment with reply_to"));
                }
                if !input.quote.is_empty() {
                    return Err(invalid("a reply has no quote of its own (it shares its thread's); leave quote out"));
                }
                let Some(first) = set.get(parent) else {
                    return Err(invalid(format!(
                        "scene {scene_id} has no annotation {parent}; list_annotations shows the ids"
                    )));
                };
                if let Some(root) = &first.reply_to {
                    return Err(invalid(format!(
                        "{parent} is itself a reply; reply to the comment that starts the thread, {root}"
                    )));
                }
                if !first.status.is_open() {
                    return Err(invalid("Reopen the comment before replying."));
                }
                if first.kind != Kind::Comment {
                    return Err(invalid(format!(
                        "{parent} is a {}; only comments take replies",
                        kind_name(&first.kind)
                    )));
                }
                annotation.reply_to = Some(parent.to_owned());
                None
            }
            None => {
                if input.quote.is_empty() {
                    return Err(invalid(
                        "give quote: the exact text to annotate, copied from read_scene (or reply_to, to reply to \
                         a comment)",
                    ));
                }
                let range = locate_quote(&prose, &input.quote, input.paragraph, input.occurrence)
                    .map_err(|e| invalid(format!("in scene {scene_id}: {e}")))?;
                Some(range)
            }
        };

        match input.kind {
            Kind::Comment if annotation.body.is_empty() => {
                return Err(invalid("a comment needs a body: what you want to say"));
            }
            Kind::Suggestion => {
                let Some(replacement) = &input.replacement else {
                    return Err(invalid(
                        "a suggestion needs a replacement: the text to put in place of the quote (empty to \
                         delete it)",
                    ));
                };
                if replacement == &input.quote {
                    return Err(invalid("the replacement is the same as the quote, so it would change nothing"));
                }
                annotation.replacement = Some(replacement.clone());
            }
            Kind::Link => {
                let Some(target) = &input.target else {
                    return Err(invalid("a link needs a target: the id of the entity the quote refers to"));
                };
                if self.entity(target).is_none() {
                    return Err(invalid(format!(
                        "there's no entity {target} to link to; list_entities shows the ids (create it first with \
                         upsert_entity)"
                    )));
                }
                annotation.target = Some(target.clone());
                annotation.field = input.field.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
                annotation.field_value =
                    input.field_value.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
            }
            Kind::Comment | Kind::NoLink | Kind::Revision | Kind::NextTime | Kind::Cut
            | Kind::SceneVersion | Kind::ReaderHighlight | Kind::Todo | Kind::Provisional
            | Kind::Other(_) => {}
        }

        let id = set.add(annotation, range, &prose);
        self.set_annotations(scene_id, set)?;
        Ok((id, self.relative(&self.annotations_path(scene_id))))
    }

    /// Resolve one of the agent's own annotations: a comment (and its
    /// thread) becomes `resolved`, a suggestion `rejected`. Fails for
    /// annotations by anyone else. Returns the file written.
    pub fn agent_resolve_annotation(&mut self, agent: &Agent, scene: &Slug, id: &str) -> Result<PathBuf> {
        self.scene(scene).ok_or_else(|| no_scene(scene))?;
        let mut set = self.annotations(scene);
        let id = id.trim();
        let Some(annotation) = set.get(id).cloned() else {
            return Err(invalid(format!("scene {scene} has no annotation {id}; list_annotations shows the ids")));
        };
        if annotation.author != agent.author() {
            let by = match annotation.author.as_str() {
                AUTHOR_HUMAN | "" => "the writer".to_owned(),
                other => other.to_owned(),
            };
            return Err(invalid(format!(
                "{id} is by {by}; you can only resolve your own annotations (yours are by {}). To respond, \
                 add a comment instead",
                agent.author()
            )));
        }
        if let Some(root) = &annotation.reply_to {
            return Err(invalid(format!("{id} is a reply; resolve the thread by resolving its first comment, {root}")));
        }
        let path = self.relative(&self.annotations_path(scene));
        if !annotation.status.is_open() {
            return Ok(path);
        }
        match annotation.kind {
            Kind::Comment => set.set_status(id, Status::Resolved),
            Kind::Suggestion => {
                set.set_status(id, Status::Rejected);
            }
            other @ (Kind::Link | Kind::NoLink | Kind::Revision | Kind::NextTime | Kind::Cut
            | Kind::SceneVersion | Kind::ReaderHighlight | Kind::Todo | Kind::Provisional
            | Kind::Other(_)) => {
                return Err(invalid(format!(
                    "{id} is a {}; only comments and suggestions can be resolved",
                    kind_name(&other)
                )));
            }
        }
        self.set_annotations(scene, set)?;
        Ok(path)
    }
}

fn kind_name(kind: &Kind) -> &str {
    match kind {
        Kind::Comment => "comment",
        Kind::Suggestion => "suggestion",
        Kind::Link => "link",
        Kind::NoLink => "no-link",
        Kind::Revision => "revision mark",
        Kind::NextTime => "reminder",
        Kind::Cut => "cut",
        Kind::SceneVersion => "scene version",
        Kind::ReaderHighlight => "review highlight",
        Kind::Todo => "TODO",
        Kind::Provisional => "provisional",
        Kind::Other(other) => other,
    }
}

/// Where `quote` is in `prose`, narrowed by `paragraph` and `occurrence`
/// (both 1-based); exactly one place must be left. The error says where
/// it occurs, for a model to try again.
pub(super) fn locate_quote(
    prose: &str,
    quote: &str,
    paragraph: Option<usize>,
    occurrence: Option<usize>,
) -> std::result::Result<Range<usize>, String> {
    let projection = crate::draft::projection::Projection::new(prose);
    let projected = !quote.contains("]{.");
    let prose = if projected { projection.text.as_ref() } else { prose };
    let paras = crate::text::paragraphs(prose);
    let para_of = |at: usize| paras.iter().position(|r| at < r.end).map_or(paras.len().max(1), |i| i + 1);
    let mut hits: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    while let Some(i) = prose.get(from..).and_then(|rest| rest.find(quote)) {
        let at = from + i;
        hits.push((at, para_of(at)));
        from = at + prose.get(at..).and_then(|rest| rest.chars().next()).map_or(1, char::len_utf8);
    }
    let shown = short(quote);
    if hits.is_empty() {
        let mut message = format!("\"{shown}\" isn't in the scene's prose.");
        let numbered = quote.trim_start().strip_prefix('[').and_then(|r| r.split_once(']')).is_some_and(|(n, _)| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
        });
        if numbered {
            message.push_str(" Leave out the paragraph number ([3]): it isn't part of the text.");
        } else if prose.to_lowercase().contains(&quote.to_lowercase()) {
            message.push_str(" It occurs with different capitalization; copy it exactly.");
        }
        message.push_str(
            " The quote must be exact text as read_scene shows it (Markdown such as *emphasis* included, \
             paragraph numbers left out); a short phrase from one paragraph is safest.",
        );
        return Err(message);
    }
    if let Some(p) = paragraph {
        if p == 0 || p > paras.len() {
            return Err(format!(
                "there's no paragraph {p}: the scene has {} paragraphs, numbered from 1",
                paras.len()
            ));
        }
        let all: Vec<usize> = hits.iter().map(|h| h.1).collect();
        hits.retain(|h| h.1 == p);
        if hits.is_empty() {
            return Err(format!("\"{shown}\" isn't in paragraph {p}; it occurs in {}", where_(&all)));
        }
    }
    let within = paragraph.map(|p| format!(" in paragraph {p}")).unwrap_or_default();
    if let Some(o) = occurrence {
        if o == 0 || o > hits.len() {
            return Err(format!(
                "there's no occurrence {o}: \"{shown}\" occurs {}{within} (occurrences are numbered from 1)",
                times(hits.len())
            ));
        }
        hits = hits.get(o - 1).copied().into_iter().collect();
    }
    if hits.len() > 1 {
        let paras: Vec<usize> = hits.iter().map(|h| h.1).collect();
        let same_paragraph = paras.iter().zip(paras.iter().skip(1)).any(|(a, b)| a == b);
        let advice = match (paragraph, same_paragraph) {
            (Some(_), _) => "pass occurrence (1-based, within that paragraph) to pick one".to_owned(),
            (None, false) => "pass paragraph to pick one".to_owned(),
            (None, true) => "pass paragraph to pick one, and occurrence (1-based, within that paragraph) where it \
                             occurs more than once in it"
                .to_owned(),
        };
        let place = if paragraph.is_some() { String::new() } else { format!(", in {}", where_(&paras)) };
        return Err(format!("\"{shown}\" occurs {}{within}{place}; {advice}", times(hits.len())));
    }
    let Some(&(at, _)) = hits.first() else {
        return Err(format!("\"{shown}\" isn't in the scene's prose."));
    };
    let range = at..at + quote.len();
    Ok(if projected { projection.source(range) } else { range })
}

/// A quote for a message, cut short if long.
fn short(quote: &str) -> String {
    const MAX: usize = 60;
    match quote.char_indices().nth(MAX) {
        Some(_) => format!("{}…", quote.chars().take(MAX).collect::<String>()),
        None => quote.to_owned(),
    }
}

fn times(n: usize) -> String {
    match n {
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        n => format!("{n} times"),
    }
}

/// Paragraph numbers for a message: `paragraphs 2 and 5 (twice in 5)`.
pub(super) fn where_(paras: &[usize]) -> String {
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    for p in paras {
        *counts.entry(*p).or_default() += 1;
    }
    let numbers: Vec<String> = counts.keys().map(usize::to_string).collect();
    let list = match numbers.as_slice() {
        [one] => format!("paragraph {one}"),
        [rest @ .., last] => format!("paragraphs {} and {last}", rest.join(", ")),
        [] => "no paragraph".to_owned(),
    };
    let repeats: Vec<String> =
        counts.iter().filter(|(_, n)| **n > 1).map(|(p, n)| format!("{} in {p}", times(*n))).collect();
    if repeats.is_empty() { list } else { format!("{list} ({})", repeats.join(", ")) }
}
