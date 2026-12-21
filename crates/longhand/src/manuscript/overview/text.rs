//! The text below a title. Reference fields keep the synopsis in sight
//! and offer a round trip to the other scene.

use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{Overview, PlanningView};
use crate::binder::BinderRef;
use crate::manuscript::cards::words;
use crate::manuscript::model::{Manuscript, SceneRow, SectionRow, ThreadMark};
use crate::story::StoryEvent;

impl Overview {
    pub fn visit(&mut self, book: &Manuscript, from: Slug, to: &Slug) -> bool {
        if book.scene(to).is_none_or(|s| !book.visible(s, None)) {
            return false;
        }
        if self.returning.as_ref().is_some_and(|(a, b)| a == to && b == &from) {
            self.returning = None;
        } else {
            self.returning = Some((from, to.clone()));
        }
        true
    }

    pub fn section(&self, book: &Manuscript, section: &SectionRow) -> Body {
        match self.content(book, Some(&section.level)).0.as_str() {
            "titles" => Body::Titles,
            "synopsis" => Body::Synopsis,
            "threads" => threads(&section.threads),
            field => {
                let Some((k, _, value)) =
                    section.details.iter().find(|(k, _, _)| Some(k.as_str()) == field.strip_prefix("field."))
                else {
                    return Body::Synopsis;
                };
                Body::Answer(BinderRef::Section(section.id.clone()), k.clone(), value.clone())
            }
        }
    }

    pub fn scene(&self, book: &Manuscript, scene: &SceneRow) -> Body {
        if let Some((from, to)) = &self.returning
            && to == scene.id()
            && let Some(origin) = book.scene(from)
        {
            return Body::Link(from.clone(), format!("Back to {}", origin.label), scene.meta.synopsis.clone());
        }
        match self.content(book, None).0.as_str() {
            "titles" => Body::Titles,
            "synopsis" => Body::Synopsis,
            "threads" => threads(&scene.threads),
            "pov" => Body::Field(scene.pov.clone().unwrap_or_default()),
            "status" => Body::Field(scene.meta.status.label().to_owned()),
            field => {
                let Some(f) = book.fields.iter().find(|f| f.scene && Some(f.key.as_str()) == field.strip_prefix("field."))
                else {
                    return Body::Synopsis;
                };
                let value = scene.answers.get(&f.id).and_then(Option::as_ref).map(|a| a.display.clone()).unwrap_or_default();
                if f.kind == longhand_core::fields::FieldKind::Scene {
                    if let Some(id) = scene.meta.custom.get(&f.key).and_then(|v| Slug::new(v.as_str()?).ok())
                        && &id != scene.id()
                        && let Some(distance) = book.distance(scene.id(), &id)
                    {
                        return Body::Link(id, format!("{} · {value} · {distance}", f.name), scene.meta.synopsis.clone());
                    }
                    if value.is_empty() {
                        return Body::Synopsis;
                    }
                }
                Body::Answer(BinderRef::Scene(scene.id().clone()), f.key.clone(), value)
            }
        }
    }
}

fn threads(values: &[ThreadMark]) -> Body {
    Body::Field(values.iter().map(|t| t.title.as_str()).collect::<Vec<_>>().join(", "))
}

pub enum Body {
    Synopsis,
    Titles,
    Field(String),
    Answer(BinderRef, String, String),
    Link(Slug, String, String),
}

impl Body {
    pub fn render<V: PlanningView>(&self, source: &Slug, cx: &mut Context<V>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let text = div().w_full().text_sm().line_height(relative(1.4));
        match self {
            Self::Field(value) if value.is_empty() => text.text_color(muted).child("—").into_any_element(),
            Self::Field(value) => text.child(value.clone()).into_any_element(),
            Self::Answer(target, key, value) => {
                let (target, key) = (target.clone(), key.clone());
                text.id(SharedString::from(format!("overview-{source}-{key}")))
                    .debug_selector(|| format!("overview-{source}-{key}"))
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .child(if value.is_empty() { "—".to_owned() } else { value.clone() })
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(StoryEvent::EditField { target: target.clone(), key: key.clone() });
                    }))
                    .into_any_element()
            }
            Self::Link(id, label, synopsis) => {
                let (id, from) = (id.clone(), source.clone());
                v_flex()
                    .w_full()
                    .gap_1()
                    .when(!synopsis.is_empty(), |d| d.child(text.child(synopsis.clone())))
                    .child(
                        div()
                            .id(SharedString::from(format!("linked-scene-{source}")))
                            .debug_selector(|| format!("linked-scene-{source}"))
                            .w_full()
                            .text_xs()
                            .text_color(cx.theme().primary)
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .child(label.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.focus_handle(cx).focus(window, cx);
                                this.follow_link(from.clone(), id.clone(), cx);
                            })),
                    )
                    .into_any_element()
            }
            Self::Titles | Self::Synopsis => div().into_any_element(),
        }
    }
}

impl Manuscript {
    fn distance(&self, a: &Slug, b: &Slug) -> Option<String> {
        let (a, b) = (self.word_positions.get(a)?, self.word_positions.get(b)?);
        let (start, end) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        let count = end.0.saturating_sub(start.0 + 1);
        let unit = if count == 1 { "scene" } else { "scenes" };
        Some(format!("{} and {count} {unit} between", words(end.1.saturating_sub(start.2))))
    }
}

#[cfg(test)]
mod tests {
    use super::{Manuscript, Overview, Slug};
    use longhand_core::Project;
    use longhand_core::fields::{Field, FieldKind};

    #[test]
    fn reference_distances_exclude_both_endpoints_even_outside_the_current_scope() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("book"), "Novel").unwrap();
        let chapter = project.structure.sections[0].id.clone();
        let setup = project.create_scene(&chapter, "Setup").unwrap();
        let gap = project.create_scene(&chapter, "Gap").unwrap();
        let next = project.create_section(&Slug::new("chapter").unwrap(), "Two", None).unwrap();
        let payoff = project.create_scene(&next, "Payoff").unwrap();
        project.save_scene_prose(&setup, "A secret.").unwrap();
        project.save_scene_prose(&gap, "Three words here.").unwrap();
        project.save_scene_prose(&payoff, "The answer.").unwrap();
        project.set_fields(vec![Field::new("scene", "echo", "Echo", FieldKind::Scene)]).unwrap();
        project.set_section_synopsis(&chapter, "A question.").unwrap();
        let full = Manuscript::of(&project, &Default::default());
        assert_eq!(Overview::default().level(&full), Some(&Slug::new("chapter").unwrap()));
        let book = Manuscript::in_section(&project, &Default::default(), Some(&chapter));
        assert!(book.scene(&payoff).is_none());
        assert_eq!(book.distance(&setup, &payoff).as_deref(), Some("3 words and 1 scene between"));
        assert_eq!(book.distance(&setup, &payoff), book.distance(&payoff, &setup));
        assert_eq!(book.distance(&setup, &gap).as_deref(), Some("0 words and 0 scenes between"));
    }
}
