//! Saved definitions are read independently. Broken files never block a project load.

use super::{MAX_BYTES, View};
use crate::fsutil::{checked_path, read_to_string, write_checked};
use crate::{Error, Project, Result, Slug};
use std::fs;
use std::path::PathBuf;

pub struct Saved {
    pub id: Slug,
    pub text: String,
    pub definition: std::result::Result<View, String>,
}

impl Project {
    fn view_dir(&self) -> Result<PathBuf> {
        let path = self.root().join("views");
        if path.try_exists().map_err(|e| Error::io(&path, e))? { checked_path(self.root(), "views") } else { Ok(path) }
    }

    pub fn views(&self) -> Result<Vec<Saved>> {
        let path = self.view_dir()?;
        if !path.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for entry in fs::read_dir(&path).map_err(|e| Error::io(&path, e))?.flatten() {
            let file = entry.path();
            let Some(id) = file.file_stem().and_then(|s| s.to_str()).and_then(|s| Slug::new(s).ok()) else { continue };
            if file.extension().is_none_or(|ext| ext != "toml") {
                continue;
            }
            let (text, definition) = match self.view_text(&id) {
                Ok(Some(text)) => {
                    let parsed = View::parse(&text).and_then(|v| {
                        if v.id == id { Ok(v) } else { Err(format!("Set id to “{id}” to match the file name.")) }
                    });
                    let parsed = parsed.map_err(|error| {
                        let name = text.parse::<toml::Table>().ok()
                            .and_then(|table| table.get("name")?.as_str().map(str::to_owned))
                            .unwrap_or_else(|| id.to_string());
                        format!("“{name}” · {error}")
                    });
                    (text, parsed)
                }
                Ok(None) => continue,
                Err(e) => (String::new(), Err(e.to_string())),
            };
            out.push(Saved { id, text, definition });
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    pub fn view_text(&self, id: &Slug) -> Result<Option<String>> {
        let path = self.view_dir()?.join(format!("{id}.toml"));
        if !path.try_exists().map_err(|e| Error::io(&path, e))? {
            return Ok(None);
        }
        let path = checked_path(self.root(), &format!("views/{id}.toml"))?;
        if fs::metadata(&path).map_err(|e| Error::io(&path, e))?.len() > u64::try_from(MAX_BYTES).expect("small limit")
        {
            return Err(Error::Invalid(format!("View {id} exceeds 256 KiB.")));
        }
        read_to_string(&path).map(Some)
    }

    pub fn save_view(&self, view: &View, current: Option<&Slug>, before: Option<&str>) -> Result<String> {
        let text = view.text().map_err(Error::Invalid)?;
        View::parse(&text).and_then(|v| v.preview(self, current, &Default::default())).map_err(Error::Invalid)?;
        let path = self.view_dir()?.join(format!("{}.toml", view.id));
        write_checked(&path, before, &text)?;
        Ok(text)
    }

    pub fn delete_view(&self, id: &Slug, before: &str) -> Result<()> {
        let path = self.view_dir()?.join(format!("{id}.toml"));
        if self.view_text(id)?.as_deref() != Some(before) {
            return Err(Error::ChangedOnDisk(path));
        }
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))
    }
}
