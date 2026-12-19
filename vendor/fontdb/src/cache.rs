// longhand: mtime- and size-validated binary disk cache for system font
// metadata so cold starts avoid opening and parsing hundreds of megabytes of
// system font files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{FaceInfo, ID, Language, Source, Stretch, Style, Weight};

const MAGIC: &[u8; 8] = b"LHFD\x00\x01\x00\x00";
const MAGIC_FC: &[u8; 8] = b"LHFC\x00\x01\x00\x00";

pub(crate) struct FcSnapshot {
    pub families: [Option<String>; 5],
    pub faces: Vec<FaceInfo>,
}

pub(crate) struct CachedFile {
    pub len: u64,
    pub mtime_sec: i64,
    pub mtime_nsec: u32,
    pub faces: Vec<CachedFace>,
}

pub(crate) struct CachedFace {
    pub index: u32,
    pub families: Vec<(String, Language)>,
    pub post_script_name: String,
    pub style: Style,
    pub weight: Weight,
    pub stretch: Stretch,
    pub monospaced: bool,
}

impl CachedFace {
    pub(crate) fn from_face_info(info: &FaceInfo) -> Self {
        Self {
            index: info.index,
            families: info.families.clone(),
            post_script_name: info.post_script_name.clone(),
            style: info.style,
            weight: info.weight,
            stretch: info.stretch,
            monospaced: info.monospaced,
        }
    }

    pub(crate) fn to_face_info(&self, source: Source) -> FaceInfo {
        FaceInfo {
            id: ID::dummy(),
            source,
            index: self.index,
            families: self.families.clone(),
            post_script_name: self.post_script_name.clone(),
            style: self.style,
            weight: self.weight,
            stretch: self.stretch,
            monospaced: self.monospaced,
        }
    }
}

pub(crate) fn cache_path() -> Option<PathBuf> {
    if std::env::var_os("LONGHAND_NO_FONT_CACHE").is_some() {
        return None;
    }

    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        return Some(
            Path::new(&home)
                .join("Library")
                .join("Caches")
                .join("longhand")
                .join("fontdb-v1.bin"),
        );
    }

    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")?;
        return Some(Path::new(&base).join("longhand").join("fontdb-v1.bin"));
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let base = if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
            PathBuf::from(xdg)
        } else {
            Path::new(&std::env::var_os("HOME")?).join(".cache")
        };
        Some(base.join("longhand").join("fontdb-v1.bin"))
    }
}

pub(crate) fn fc_cache_path() -> Option<PathBuf> {
    let mut p = cache_path()?;
    p.set_file_name("fontdb-fc-v1.bin");
    Some(p)
}

pub(crate) fn path_mtime(path: &Path) -> Option<(i64, u32)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    Some(system_time_to_parts(modified))
}

pub(crate) fn try_read_fc_cache(path: &Path) -> Option<FcSnapshot> {
    let bytes = std::fs::read(path).ok()?;
    decode_fc_cache(&bytes)
}

pub(crate) fn write_fc_cache(
    path: &Path,
    fc_env: Option<&str>,
    watched: &[(PathBuf, Option<(i64, u32)>)],
    families: &[Option<&str>; 5],
    faces: &[&FaceInfo],
) {
    let parent = match path.parent() {
        Some(p) => p,
        None => return,
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let encoded = encode_fc_cache(fc_env, watched, families, faces);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!("fontdb-fc-v1.{}.{}.tmp", pid, nanos));
    if std::fs::write(&tmp, &encoded).is_ok() {
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

fn encode_fc_cache(
    fc_env: Option<&str>,
    watched: &[(PathBuf, Option<(i64, u32)>)],
    families: &[Option<&str>; 5],
    faces: &[&FaceInfo],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(faces.len() * 96 + 512);
    out.extend_from_slice(MAGIC_FC);
    match fc_env {
        Some(v) => {
            out.push(1);
            write_bytes(&mut out, v.as_bytes());
        }
        None => out.push(0),
    }
    out.extend_from_slice(&(watched.len() as u32).to_le_bytes());
    for (p, mtime) in watched {
        let pb = path_to_bytes(p).unwrap_or(&[]);
        write_bytes(&mut out, pb);
        match mtime {
            Some((sec, nsec)) => {
                out.push(1);
                out.extend_from_slice(&sec.to_le_bytes());
                out.extend_from_slice(&nsec.to_le_bytes());
            }
            None => out.push(0),
        }
    }
    for fam in families {
        match fam {
            Some(s) => {
                out.push(1);
                write_bytes(&mut out, s.as_bytes());
            }
            None => out.push(0),
        }
    }

    // Deduplicate file paths across multi-face font files.
    let mut path_ids: HashMap<&Path, u32> = HashMap::new();
    let mut unique_paths: Vec<&Path> = Vec::new();
    let mut indexed_faces: Vec<(u32, &FaceInfo)> = Vec::with_capacity(faces.len());
    for info in faces {
        let Source::File(ref p) = info.source else {
            continue;
        };
        let pid = *path_ids.entry(p.as_path()).or_insert_with(|| {
            let id = unique_paths.len() as u32;
            unique_paths.push(p.as_path());
            id
        });
        indexed_faces.push((pid, info));
    }

    out.extend_from_slice(&(unique_paths.len() as u32).to_le_bytes());
    for p in unique_paths {
        write_bytes(&mut out, path_to_bytes(p).unwrap_or(&[]));
    }
    out.extend_from_slice(&(indexed_faces.len() as u32).to_le_bytes());
    for (pid, face) in indexed_faces {
        out.extend_from_slice(&pid.to_le_bytes());
        out.extend_from_slice(&face.index.to_le_bytes());
        write_bytes(&mut out, face.post_script_name.as_bytes());
        out.extend_from_slice(&(face.families.len() as u32).to_le_bytes());
        for (name, lang) in &face.families {
            write_bytes(&mut out, name.as_bytes());
            out.extend_from_slice(&(*lang as u16).to_le_bytes());
        }
        let style_byte: u8 = match face.style {
            Style::Normal => 0,
            Style::Italic => 1,
            Style::Oblique => 2,
        };
        out.push(style_byte);
        out.extend_from_slice(&face.weight.0.to_le_bytes());
        out.push(face.stretch.to_number() as u8);
        out.push(u8::from(face.monospaced));
    }
    out
}

fn decode_fc_cache(data: &[u8]) -> Option<FcSnapshot> {
    let mut r = Reader { data, pos: 0 };
    if r.take(MAGIC_FC.len())? != MAGIC_FC {
        return None;
    }
    let cached_env = match r.u8()? {
        0 => None,
        1 => Some(r.string()?),
        _ => return None,
    };
    let current_env = std::env::var("FONTCONFIG_FILE").ok();
    if cached_env != current_env {
        return None;
    }
    let watched_len = r.u32()? as usize;
    if watched_len > 16_384 {
        return None;
    }
    for _ in 0..watched_len {
        let p = bytes_to_path(r.bytes()?)?;
        let expected = match r.u8()? {
            0 => None,
            1 => Some((r.i64()?, r.u32()?)),
            _ => return None,
        };
        if path_mtime(&p) != expected {
            return None;
        }
    }
    let mut families: [Option<String>; 5] = [None, None, None, None, None];
    for slot in &mut families {
        *slot = match r.u8()? {
            0 => None,
            1 => Some(r.string()?),
            _ => return None,
        };
    }
    let path_count = r.u32()? as usize;
    let mut paths = Vec::with_capacity(path_count.min(32_768));
    for _ in 0..path_count {
        paths.push(bytes_to_path(r.bytes()?)?);
    }
    let face_count = r.u32()? as usize;
    let mut faces = Vec::with_capacity(face_count.min(65_536));
    for _ in 0..face_count {
        let pid = r.u32()? as usize;
        let path = paths.get(pid)?.clone();
        let index = r.u32()?;
        let post_script_name = r.string()?;
        let family_count = r.u32()? as usize;
        let mut fam_list = Vec::with_capacity(family_count.min(32));
        for _ in 0..family_count {
            let name = r.string()?;
            let lang = decode_language(r.u16()?)?;
            fam_list.push((name, lang));
        }
        let style = match r.u8()? {
            0 => Style::Normal,
            1 => Style::Italic,
            2 => Style::Oblique,
            _ => return None,
        };
        let weight = Weight(r.u16()?);
        let stretch = match r.u8()? {
            1 => Stretch::UltraCondensed,
            2 => Stretch::ExtraCondensed,
            3 => Stretch::Condensed,
            4 => Stretch::SemiCondensed,
            5 => Stretch::Normal,
            6 => Stretch::SemiExpanded,
            7 => Stretch::Expanded,
            8 => Stretch::ExtraExpanded,
            9 => Stretch::UltraExpanded,
            _ => return None,
        };
        let monospaced = match r.u8()? {
            0 => false,
            1 => true,
            _ => return None,
        };
        faces.push(FaceInfo {
            id: ID::dummy(),
            source: Source::File(path),
            index,
            families: fam_list,
            post_script_name,
            style,
            weight,
            stretch,
            monospaced,
        });
    }
    if r.pos != data.len() {
        return None;
    }
    Some(FcSnapshot { families, faces })
}

pub(crate) fn file_stamp(path: &Path) -> Option<(u64, i64, u32)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let (sec, nsec) = system_time_to_parts(modified);
    Some((meta.len(), sec, nsec))
}

fn system_time_to_parts(t: SystemTime) -> (i64, u32) {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_nanos()),
        Err(e) => {
            let d = e.duration();
            (-(d.as_secs() as i64), d.subsec_nanos())
        }
    }
}

pub(crate) fn read_cache(path: &Path) -> Option<HashMap<PathBuf, CachedFile>> {
    let bytes = std::fs::read(path).ok()?;
    decode_cache(&bytes)
}

pub(crate) fn write_cache(path: &Path, entries: &[(PathBuf, CachedFile)]) {
    let parent = match path.parent() {
        Some(p) => p,
        None => return,
    };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let encoded = encode_cache(entries);
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!("fontdb-v1.{}.{}.tmp", pid, nanos));
    if std::fs::write(&tmp, &encoded).is_ok() {
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

fn path_to_bytes(path: &Path) -> Option<&[u8]> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(path.as_os_str().as_bytes())
    }
    #[cfg(not(unix))]
    {
        path.to_str().map(|s| s.as_bytes())
    }
}

fn bytes_to_path(bytes: &[u8]) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(bytes).ok().map(PathBuf::from)
    }
}

fn encode_cache(entries: &[(PathBuf, CachedFile)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len() * 128 + 16);
    out.extend_from_slice(MAGIC);
    let count_pos = out.len();
    out.extend_from_slice(&0u32.to_le_bytes());

    let mut written: u32 = 0;
    for (path, entry) in entries {
        let path_bytes = match path_to_bytes(path) {
            Some(b) if b.len() <= u32::MAX as usize => b,
            _ => continue,
        };
        written += 1;
        write_bytes(&mut out, path_bytes);
        out.extend_from_slice(&entry.len.to_le_bytes());
        out.extend_from_slice(&entry.mtime_sec.to_le_bytes());
        out.extend_from_slice(&entry.mtime_nsec.to_le_bytes());
        out.extend_from_slice(&(entry.faces.len() as u32).to_le_bytes());
        for face in &entry.faces {
            out.extend_from_slice(&face.index.to_le_bytes());
            write_bytes(&mut out, face.post_script_name.as_bytes());
            out.extend_from_slice(&(face.families.len() as u32).to_le_bytes());
            for (name, lang) in &face.families {
                write_bytes(&mut out, name.as_bytes());
                out.extend_from_slice(&(*lang as u16).to_le_bytes());
            }
            let style_byte: u8 = match face.style {
                Style::Normal => 0,
                Style::Italic => 1,
                Style::Oblique => 2,
            };
            out.push(style_byte);
            out.extend_from_slice(&face.weight.0.to_le_bytes());
            out.push(face.stretch.to_number() as u8);
            out.push(u8::from(face.monospaced));
        }
    }
    out[count_pos..count_pos + 4].copy_from_slice(&written.to_le_bytes());
    out
}

fn write_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Option<u64> {
        let b = self.take(8)?;
        Some(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn i64(&mut self) -> Option<i64> {
        let b = self.take(8)?;
        Some(i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let len = self.u32()? as usize;
        self.take(len)
    }

    fn string(&mut self) -> Option<String> {
        std::str::from_utf8(self.bytes()?).ok().map(String::from)
    }
}

fn decode_cache(data: &[u8]) -> Option<HashMap<PathBuf, CachedFile>> {
    let mut r = Reader { data, pos: 0 };
    if r.take(MAGIC.len())? != MAGIC {
        return None;
    }
    let count = r.u32()? as usize;
    let mut map = HashMap::with_capacity(count.min(16_384));
    for _ in 0..count {
        let path = bytes_to_path(r.bytes()?)?;
        let len = r.u64()?;
        let mtime_sec = r.i64()?;
        let mtime_nsec = r.u32()?;
        let face_count = r.u32()? as usize;
        let mut faces = Vec::with_capacity(face_count.min(64));
        for _ in 0..face_count {
            let index = r.u32()?;
            let post_script_name = r.string()?;
            let family_count = r.u32()? as usize;
            let mut families = Vec::with_capacity(family_count.min(32));
            for _ in 0..family_count {
                let name = r.string()?;
                let lang = decode_language(r.u16()?)?;
                families.push((name, lang));
            }
            let style = match r.u8()? {
                0 => Style::Normal,
                1 => Style::Italic,
                2 => Style::Oblique,
                _ => return None,
            };
            let weight = Weight(r.u16()?);
            let stretch = match r.u8()? {
                1 => Stretch::UltraCondensed,
                2 => Stretch::ExtraCondensed,
                3 => Stretch::Condensed,
                4 => Stretch::SemiCondensed,
                5 => Stretch::Normal,
                6 => Stretch::SemiExpanded,
                7 => Stretch::Expanded,
                8 => Stretch::ExtraExpanded,
                9 => Stretch::UltraExpanded,
                _ => return None,
            };
            let monospaced = match r.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            faces.push(CachedFace {
                index,
                families,
                post_script_name,
                style,
                weight,
                stretch,
                monospaced,
            });
        }
        map.insert(
            path,
            CachedFile {
                len,
                mtime_sec,
                mtime_nsec,
                faces,
            },
        );
    }
    if r.pos != data.len() {
        return None;
    }
    Some(map)
}

fn decode_language(idx: u16) -> Option<Language> {
    LANGUAGES.get(idx as usize).copied()
}

// Mirrors `ttf_parser::Language` discriminants (0..=206) for zero-unsafe decoding.
#[rustfmt::skip]
const LANGUAGES: &[Language] = &[
    Language::Unknown,
    Language::Afrikaans_SouthAfrica,
    Language::Albanian_Albania,
    Language::Alsatian_France,
    Language::Amharic_Ethiopia,
    Language::Arabic_Algeria,
    Language::Arabic_Bahrain,
    Language::Arabic_Egypt,
    Language::Arabic_Iraq,
    Language::Arabic_Jordan,
    Language::Arabic_Kuwait,
    Language::Arabic_Lebanon,
    Language::Arabic_Libya,
    Language::Arabic_Morocco,
    Language::Arabic_Oman,
    Language::Arabic_Qatar,
    Language::Arabic_SaudiArabia,
    Language::Arabic_Syria,
    Language::Arabic_Tunisia,
    Language::Arabic_UAE,
    Language::Arabic_Yemen,
    Language::Armenian_Armenia,
    Language::Assamese_India,
    Language::Azeri_Cyrillic_Azerbaijan,
    Language::Azeri_Latin_Azerbaijan,
    Language::Bashkir_Russia,
    Language::Basque_Basque,
    Language::Belarusian_Belarus,
    Language::Bengali_Bangladesh,
    Language::Bengali_India,
    Language::Bosnian_Cyrillic_BosniaAndHerzegovina,
    Language::Bosnian_Latin_BosniaAndHerzegovina,
    Language::Breton_France,
    Language::Bulgarian_Bulgaria,
    Language::Catalan_Catalan,
    Language::Chinese_HongKongSAR,
    Language::Chinese_MacaoSAR,
    Language::Chinese_PeoplesRepublicOfChina,
    Language::Chinese_Singapore,
    Language::Chinese_Taiwan,
    Language::Corsican_France,
    Language::Croatian_Croatia,
    Language::Croatian_Latin_BosniaAndHerzegovina,
    Language::Czech_CzechRepublic,
    Language::Danish_Denmark,
    Language::Dari_Afghanistan,
    Language::Divehi_Maldives,
    Language::Dutch_Belgium,
    Language::Dutch_Netherlands,
    Language::English_Australia,
    Language::English_Belize,
    Language::English_Canada,
    Language::English_Caribbean,
    Language::English_India,
    Language::English_Ireland,
    Language::English_Jamaica,
    Language::English_Malaysia,
    Language::English_NewZealand,
    Language::English_RepublicOfThePhilippines,
    Language::English_Singapore,
    Language::English_SouthAfrica,
    Language::English_TrinidadAndTobago,
    Language::English_UnitedKingdom,
    Language::English_UnitedStates,
    Language::English_Zimbabwe,
    Language::Estonian_Estonia,
    Language::Faroese_FaroeIslands,
    Language::Filipino_Philippines,
    Language::Finnish_Finland,
    Language::French_Belgium,
    Language::French_Canada,
    Language::French_France,
    Language::French_Luxembourg,
    Language::French_PrincipalityOfMonaco,
    Language::French_Switzerland,
    Language::Frisian_Netherlands,
    Language::Galician_Galician,
    Language::Georgian_Georgia,
    Language::German_Austria,
    Language::German_Germany,
    Language::German_Liechtenstein,
    Language::German_Luxembourg,
    Language::German_Switzerland,
    Language::Greek_Greece,
    Language::Greenlandic_Greenland,
    Language::Gujarati_India,
    Language::Hausa_Latin_Nigeria,
    Language::Hebrew_Israel,
    Language::Hindi_India,
    Language::Hungarian_Hungary,
    Language::Icelandic_Iceland,
    Language::Igbo_Nigeria,
    Language::Indonesian_Indonesia,
    Language::Inuktitut_Canada,
    Language::Inuktitut_Latin_Canada,
    Language::Irish_Ireland,
    Language::isiXhosa_SouthAfrica,
    Language::isiZulu_SouthAfrica,
    Language::Italian_Italy,
    Language::Italian_Switzerland,
    Language::Japanese_Japan,
    Language::Kannada_India,
    Language::Kazakh_Kazakhstan,
    Language::Khmer_Cambodia,
    Language::Kiche_Guatemala,
    Language::Kinyarwanda_Rwanda,
    Language::Kiswahili_Kenya,
    Language::Konkani_India,
    Language::Korean_Korea,
    Language::Kyrgyz_Kyrgyzstan,
    Language::Lao_LaoPDR,
    Language::Latvian_Latvia,
    Language::Lithuanian_Lithuania,
    Language::LowerSorbian_Germany,
    Language::Luxembourgish_Luxembourg,
    Language::Macedonian_NorthMacedonia,
    Language::Malay_BruneiDarussalam,
    Language::Malay_Malaysia,
    Language::Malayalam_India,
    Language::Maltese_Malta,
    Language::Maori_NewZealand,
    Language::Mapudungun_Chile,
    Language::Marathi_India,
    Language::Mohawk_Mohawk,
    Language::Mongolian_Cyrillic_Mongolia,
    Language::Mongolian_Traditional_PeoplesRepublicOfChina,
    Language::Nepali_Nepal,
    Language::Norwegian_Bokmal_Norway,
    Language::Norwegian_Nynorsk_Norway,
    Language::Occitan_France,
    Language::Odia_India,
    Language::Pashto_Afghanistan,
    Language::Polish_Poland,
    Language::Portuguese_Brazil,
    Language::Portuguese_Portugal,
    Language::Punjabi_India,
    Language::Quechua_Bolivia,
    Language::Quechua_Ecuador,
    Language::Quechua_Peru,
    Language::Romanian_Romania,
    Language::Romansh_Switzerland,
    Language::Russian_Russia,
    Language::Sami_Inari_Finland,
    Language::Sami_Lule_Norway,
    Language::Sami_Lule_Sweden,
    Language::Sami_Northern_Finland,
    Language::Sami_Northern_Norway,
    Language::Sami_Northern_Sweden,
    Language::Sami_Skolt_Finland,
    Language::Sami_Southern_Norway,
    Language::Sami_Southern_Sweden,
    Language::Sanskrit_India,
    Language::Serbian_Cyrillic_BosniaAndHerzegovina,
    Language::Serbian_Cyrillic_Serbia,
    Language::Serbian_Latin_BosniaAndHerzegovina,
    Language::Serbian_Latin_Serbia,
    Language::SesothoSaLeboa_SouthAfrica,
    Language::Setswana_SouthAfrica,
    Language::Sinhala_SriLanka,
    Language::Slovak_Slovakia,
    Language::Slovenian_Slovenia,
    Language::Spanish_Argentina,
    Language::Spanish_Bolivia,
    Language::Spanish_Chile,
    Language::Spanish_Colombia,
    Language::Spanish_CostaRica,
    Language::Spanish_DominicanRepublic,
    Language::Spanish_Ecuador,
    Language::Spanish_ElSalvador,
    Language::Spanish_Guatemala,
    Language::Spanish_Honduras,
    Language::Spanish_Mexico,
    Language::Spanish_Nicaragua,
    Language::Spanish_Panama,
    Language::Spanish_Paraguay,
    Language::Spanish_Peru,
    Language::Spanish_PuertoRico,
    Language::Spanish_ModernSort_Spain,
    Language::Spanish_TraditionalSort_Spain,
    Language::Spanish_UnitedStates,
    Language::Spanish_Uruguay,
    Language::Spanish_Venezuela,
    Language::Swedish_Finland,
    Language::Swedish_Sweden,
    Language::Syriac_Syria,
    Language::Tajik_Cyrillic_Tajikistan,
    Language::Tamazight_Latin_Algeria,
    Language::Tamil_India,
    Language::Tatar_Russia,
    Language::Telugu_India,
    Language::Thai_Thailand,
    Language::Tibetan_PRC,
    Language::Turkish_Turkey,
    Language::Turkmen_Turkmenistan,
    Language::Uighur_PRC,
    Language::Ukrainian_Ukraine,
    Language::UpperSorbian_Germany,
    Language::Urdu_IslamicRepublicOfPakistan,
    Language::Uzbek_Cyrillic_Uzbekistan,
    Language::Uzbek_Latin_Uzbekistan,
    Language::Vietnamese_Vietnam,
    Language::Welsh_UnitedKingdom,
    Language::Wolof_Senegal,
    Language::Yakut_Russia,
    Language::Yi_PRC,
    Language::Yoruba_Nigeria,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_table_matches_discriminants() {
        for (i, &lang) in LANGUAGES.iter().enumerate() {
            assert_eq!(lang as usize, i);
            assert_eq!(decode_language(i as u16), Some(lang));
        }
        assert_eq!(decode_language(LANGUAGES.len() as u16), None);
    }

    #[test]
    fn roundtrip_cache_encoding() {
        let entries = vec![(
            PathBuf::from("/usr/share/fonts/test.ttf"),
            CachedFile {
                len: 12345,
                mtime_sec: 1700000000,
                mtime_nsec: 987654321,
                faces: vec![CachedFace {
                    index: 0,
                    families: vec![("Test Sans".into(), Language::English_UnitedStates)],
                    post_script_name: "TestSans-Regular".into(),
                    style: Style::Italic,
                    weight: Weight::BOLD,
                    stretch: Stretch::Condensed,
                    monospaced: true,
                }],
            },
        )];
        let encoded = encode_cache(&entries);
        let decoded = decode_cache(&encoded).expect("valid cache");
        assert_eq!(decoded.len(), 1);
        let got = decoded.get(Path::new("/usr/share/fonts/test.ttf")).unwrap();
        assert_eq!(got.len, 12345);
        assert_eq!(got.mtime_sec, 1700000000);
        assert_eq!(got.mtime_nsec, 987654321);
        assert_eq!(got.faces.len(), 1);
        assert_eq!(got.faces[0].post_script_name, "TestSans-Regular");
        assert_eq!(got.faces[0].style, Style::Italic);
        assert_eq!(got.faces[0].weight, Weight::BOLD);
        assert_eq!(got.faces[0].stretch, Stretch::Condensed);
        assert!(got.faces[0].monospaced);
        assert_eq!(
            got.faces[0].families,
            vec![("Test Sans".into(), Language::English_UnitedStates)]
        );
    }
}
