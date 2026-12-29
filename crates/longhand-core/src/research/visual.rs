//! Bounded image loading and version-specific details on reference records.

use super::{Converted, convert};
use crate::{
    Error, Result,
    items::{ItemPath, links, records::Index},
    num::LossyFrom,
};
use image::{DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Cursor, Read as _},
    path::Path,
};
use uuid::Uuid;

const INPUT_LIMIT: u64 = 128 * 1024 * 1024;

pub fn load(root: &Path, path: &str) -> Result<(DynamicImage, String)> {
    let file = links::source(root, path)?;
    let mut data = Vec::new();
    File::open(&file)
        .and_then(|f| f.take(INPUT_LIMIT + 1).read_to_end(&mut data))
        .map_err(|e| Error::io(&file, e))?;
    if u64::lossy_from(data.len()) > INPUT_LIMIT {
        return Err(Error::Invalid("Image exceeds 128 MiB.".into()));
    }
    let format = convert::guess_format(&file, &data)?;
    let info = convert::header(&file, &data, format)?;
    if u64::from(info.width) * u64::from(info.height) > 40_000_000
        || info.width.max(info.height) > 65536
        || info.width.min(info.height) == 0
    {
        return Err(Error::Invalid(
            "Image exceeds 40 megapixels or 65,536 pixels on one side, or has an empty dimension."
                .into(),
        ));
    }
    let digest = blake3::hash(&data).to_hex().to_string();
    Ok((convert::decode(&file, &data, format)?, digest))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
}

impl Spot {
    fn valid(self) -> bool {
        (0.0..=1.).contains(&self.x) && (0.0..=1.).contains(&self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub center: Spot,
    pub scale: f32,
    pub turns: u8,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: Spot { x: 0.5, y: 0.5 },
            scale: 0.,
            turns: 0,
        }
    }
}

impl Camera {
    pub fn valid(self) -> bool {
        self.center.valid()
            && (0.0..=32.).contains(&self.scale)
            && (self.scale == 0. || self.scale >= 0.0001)
            && self.turns < 4
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pin,
    Rectangle,
    Highlight,
    Arrow,
    View,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    pub id: Uuid,
    pub digest: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<usize>,
    pub start: Spot,
    pub end: Spot,
    pub text: String,
    pub camera: Camera,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub source: Uuid,
    pub path: String,
    pub digest: String,
    pub start: Spot,
    pub end: Spot,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Album {
    pub origin: Option<Origin>,
    #[serde(default)]
    pub details: Vec<Detail>,
}

impl Album {
    fn check(&self) -> Result<()> {
        let mut ids = std::collections::HashSet::new();
        if self.details.iter().any(|d| {
            !ids.insert(d.id)
                || d.id.get_version_num() != 4
                || !d.camera.valid()
                || !d.start.valid()
                || !d.end.valid()
                || (d.text.trim().is_empty() && d.kind != Kind::Highlight)
                || (d.page.is_none() && d.kind == Kind::Highlight)
                || d.page
                    .is_some_and(|page| !(1..=1_000_000).contains(&page) || d.camera.turns != 0)
                || blake3::Hash::from_hex(&d.digest).is_err()
        }) || self.origin.as_ref().is_some_and(|o| {
            !o.start.valid()
                || !o.end.valid()
                || ItemPath::parse(&o.path).is_none()
                || blake3::Hash::from_hex(&o.digest).is_err()
        }) {
            return Err(Error::Invalid(
                "Invalid file details. Check the item record.".into(),
            ));
        }
        Ok(())
    }

    pub fn read(index: &Index, id: Uuid) -> Result<Self> {
        #[derive(Deserialize)]
        struct Fields {
            #[serde(default)]
            image: Album,
        }
        let record = index
            .record(id)
            .filter(|r| r.storage.is_some() && !r.missing)
            .ok_or_else(|| Error::Invalid("Image record unavailable.".into()))?;
        let fields: Fields =
            toml::from_str(&record.original).map_err(|e| Error::Invalid(e.to_string()))?;
        fields.image.check()?;
        Ok(fields.image)
    }

    pub fn save(&self, root: &Path, id: Uuid, previous: &Self) -> Result<()> {
        self.check()?;
        let index = Index::read(root)?;
        if &Self::read(&index, id)? != previous {
            return Err(Error::Invalid(
                "File details changed. Reopen the file before editing.".into(),
            ));
        }
        let text = toml::to_string(self).map_err(|e| Error::Invalid(e.to_string()))?;
        let doc = text
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| Error::Invalid(e.to_string()))?;
        index.edit_record(root, id, |record| {
            record.insert("image", toml_edit::Item::Table(doc.into_table()));
        })
    }
}

pub fn crop(root: &Path, origin: &Origin) -> Result<String> {
    let path = &origin.path;
    let index = Index::read(root)?;
    let Some((folder, name)) = path.rsplit_once('/') else {
        return Err(Error::Invalid("Invalid image path".into()));
    };
    if !origin.start.valid()
        || !origin.end.valid()
        || ItemPath::parse(path).and_then(|p| index.find(&p)) != Some(origin.source)
    {
        return Err(Error::Invalid(
            "Check the image and region before cropping.".into(),
        ));
    }
    let (image, digest) = load(root, path)?;
    if digest != origin.digest {
        return Err(Error::Invalid(
            "Image changed. Reopen it before cropping.".into(),
        ));
    }
    let range = |a: f32, b: f32, n: u32| {
        let first = u32::lossy_from((a.min(b) * f32::lossy_from(n)).round()).min(n - 1);
        let last = u32::lossy_from((a.max(b) * f32::lossy_from(n)).round()).clamp(first + 1, n);
        (first, last - first)
    };
    let (x, width) = range(origin.start.x, origin.end.x, image.width());
    let (y, height) = range(origin.start.y, origin.end.y, image.height());
    let mut bytes = Cursor::new(Vec::new());
    image
        .crop_imm(x, y, width, height)
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|e| convert::unreadable(Path::new(path), e))?;
    let converted = Converted {
        bytes: bytes.into_inner(),
        width,
        height,
        extension: "png".into(),
    };
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let target = super::copy_reference(
        root,
        folder,
        Path::new(&format!("{stem}-crop.png")),
        Some(&converted),
    )?;
    let save = || {
        let index = Index::read(root)?;
        let id = ItemPath::parse(&target)
            .and_then(|p| index.find(&p))
            .ok_or_else(|| Error::Invalid("Missing crop record".into()))?;
        Album {
            origin: Some(origin.clone()),
            details: Vec::new(),
        }
        .save(root, id, &Album::default())
    };
    save().map_err(|e| {
        Error::Invalid(format!(
            "Saved {target} but could not record its origin. {e}"
        ))
    })?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_overlong_images_and_corrupt_files_without_modifying_them() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("notes")).unwrap();
        let path = "notes/banner.png";
        image::GrayImage::new(65537, 1)
            .save(root.join(path))
            .unwrap();
        assert!(load(root, path).unwrap_err().to_string().contains("65,536"));
        std::fs::write(root.join(path), b"broken").unwrap();
        assert!(load(root, path).is_err());
        assert_eq!(std::fs::read(root.join(path)).unwrap(), b"broken");
    }

    #[test]
    fn image_details_and_crops_preserve_source_and_reject_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = crate::Project::create(dir.path().join("book"), "Book").unwrap();
        let root = project.root().to_owned();
        std::fs::create_dir_all(root.join("research")).unwrap();
        let path = "research/map.png";
        let file = root.join(path);
        let pixels = image::RgbImage::from_fn(3000, 20, |x, y| image::Rgb([x as u8, y as u8, 80]));
        pixels.save(&file).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        project.enable_item_links().unwrap();
        let index = Index::read(&root).unwrap();
        let source = index.find(&ItemPath::parse(path).unwrap()).unwrap();
        let (img, digest) = load(&root, path).unwrap();
        assert_eq!(img.width(), 3000);
        let start = Spot { x: 0.75, y: 0.75 };
        let end = Spot { x: 0.25, y: 0.25 };
        let origin = Origin {
            path: path.into(),
            source,
            digest: digest.clone(),
            start,
            end,
        };
        let detail = Detail {
            id: Uuid::new_v4(),
            digest,
            kind: Kind::Rectangle,
            page: None,
            start,
            end,
            text: "Waterfront".into(),
            camera: Camera {
                turns: 3,
                ..Camera::default()
            },
        };
        let album = Album {
            origin: None,
            details: vec![detail],
        };
        album.save(&root, source, &Album::default()).unwrap();
        assert!(
            Album::default()
                .save(&root, source, &Album::default())
                .is_err()
        );
        let target = crop(&root, &origin).unwrap();
        assert_eq!(target, "research/map-crop.png");
        assert_eq!(crop(&root, &origin).unwrap(), "research/map-crop-2.png");
        let out = image::open(root.join(&target)).unwrap().into_rgb8();
        assert_eq!(
            out,
            image::imageops::crop_imm(&pixels, 750, 5, 1500, 10).to_image()
        );
        let index = Index::read(&root).unwrap();
        let crop_id = index.find(&ItemPath::parse(&target).unwrap()).unwrap();
        assert_eq!(
            Album::read(&index, crop_id).unwrap().origin.as_ref(),
            Some(&origin)
        );
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        image::RgbImage::new(3000, 20).save(&file).unwrap();
        assert!(crop(&root, &origin).is_err());
        assert_eq!(Album::read(&index, source).unwrap(), album);
        let mut invalid = album.clone();
        invalid.details[0].camera.center.x = f32::NAN;
        assert!(invalid.save(&root, source, &album).is_err());
        project.refresh();
        project
            .rename_note(&crate::note::NotePath::page_path(path).unwrap(), "atlas")
            .unwrap();
        let index = Index::read(&root).unwrap();
        assert_eq!(
            index.find(&ItemPath::parse("research/atlas.png").unwrap()),
            Some(source)
        );
        assert_eq!(Album::read(&index, source).unwrap(), album);
    }
}
