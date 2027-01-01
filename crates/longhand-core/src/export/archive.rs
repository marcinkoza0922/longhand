//! The `.longhand.zip` project archive (`docs/design/import-export/export.md`,
//! "Project archive"): the project folder zipped under one folder named like
//! it, without `.git` unless asked, never `exports/`; and unpacking one safely.
//!
//! An archive is a plain zip, so any unzip tool opens it. Entries carry
//! their modification times twice: as the zip's local DOS time, and as an
//! extended-timestamp field in UTC, which [`unpack`] prefers.

use std::fs;
use std::io::{self, BufReader, BufWriter, Read, Seek};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use zip::write::{FullFileOptions, SimpleFileOptions};
use zip::{CompressionMethod, DateTime, ExtraField, ZipArchive, ZipWriter};

use crate::manifest::{MANIFEST_FILE, Manifest};
use crate::vcs::Vcs;
use crate::{Error, Result};

#[cfg(test)]
mod tests;

mod naming;
mod linked;
use linked::linked_files;
pub use naming::{EXTENSION, archive_path, default_destination, is_archive};

/// Its MIME type.
pub const MIME_TYPE: &str = "application/x-longhand";

/// The project's own folders an archive never holds: its history unless
/// asked for, and the exports made from it.
const GIT_DIR: &str = ".git";
const EXPORTS_DIR: &str = "exports";

/// The extended-timestamp extra field (Info-ZIP "UT"): the modification
/// time in UTC seconds, so unpacking restores it whatever the time zone.
const EXTENDED_TIMESTAMP: u16 = 0x5455;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArchiveOptions {
    /// Include `.git`, the project's history.
    pub include_history: bool,
    pub include_linked: bool,
}

/// What [`write()`] put in the archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchiveSummary {
    pub files: usize,
    /// The archive's size.
    pub bytes: u64,
    /// What was left out because an archive can't safely hold it: symbolic
    /// links (never followed), other special files, names that aren't valid
    /// UTF-8, and the `.git` of repositories inside the project. Paths
    /// relative to the project folder, `/`-separated.
    pub skipped: Vec<String>,
    pub missing_references: Vec<String>,
}

pub fn write(root: &Path, dest: &Path, options: ArchiveOptions) -> Result<ArchiveSummary> {
    write_with_sync(root, dest, options, fs::File::sync_all)
}

fn write_with_sync(
    root: &Path,
    dest: &Path,
    options: ArchiveOptions,
    sync: impl FnOnce(&fs::File) -> io::Result<()>,
) -> Result<ArchiveSummary> {
    let root = fs::canonicalize(root).map_err(|e| Error::io(root, e))?;
    if !root.join(MANIFEST_FILE).is_file() {
        return Err(Error::NotAProject(root));
    }
    let top = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::Invalid(format!("{}: the project folder's name can't be archived", root.display())))?
        .to_owned();

    let file_name = dest.file_name().ok_or_else(|| Error::Invalid(format!("{} isn't a file name", dest.display())))?;
    let dir = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let dir = fs::canonicalize(dir).map_err(|e| Error::io(dir, e))?;
    let dest = dir.join(file_name);
    let tmp = dir.join(format!(".{}.{}.tmp", file_name.to_string_lossy(), std::process::id()));

    let linked = linked_files(&root, options.include_linked)?;
    write_prepared(&root, &dest, &tmp, &top, options, linked, sync)
}

fn write_prepared(root: &Path, dest: &Path, tmp: &Path, top: &str, options: ArchiveOptions, linked: std::collections::BTreeMap<String, (String, PathBuf)>, sync: impl FnOnce(&fs::File) -> io::Result<()>) -> Result<ArchiveSummary> {
    let mut walk = Walk {
        linked,
        // The archive itself, when it's written inside the project.
        leave_out: vec![dest.to_owned(), tmp.to_owned()],
        include_history: options.include_history,
        summary: ArchiveSummary { missing_references: linked::missing_references(root, options.include_linked)?, ..Default::default() },
    };
    let file = fs::File::create_new(tmp).map_err(|e| Error::io(tmp, e))?;
    let result = (|| -> Result<()> {
        let mut zip = ZipWriter::new(BufWriter::new(file));
        walk.dir(&mut zip, root, top, "")?;
        walk.package_links(&mut zip, top)?;
        let file = zip.finish().map_err(|e| zip_error(tmp, e))?;
        let file = file.into_inner().map_err(|e| Error::io(tmp, e.into_error()))?;
        sync(&file).map_err(|e| Error::io(tmp, e))?;
        fs::rename(tmp, dest).map_err(|e| Error::io(dest, e))
    })();
    if let Err(e) = result {
        // Best effort: the error that matters is the one returned.
        fs::remove_file(tmp).ok();
        return Err(e);
    }
    let mut summary = walk.summary;
    summary.bytes = fs::metadata(dest).map_err(|e| Error::io(dest, e))?.len();
    Ok(summary)
}

struct Walk {
    linked: std::collections::BTreeMap<String, (String, PathBuf)>,
    leave_out: Vec<PathBuf>,
    include_history: bool,
    summary: ArchiveSummary,
}

impl Walk {
    /// Add the directory `path` as `name/` (`rel` relative to the project),
    /// then everything in it, in name order so archives are reproducible.
    fn dir<W: io::Write + Seek>(&mut self, zip: &mut ZipWriter<W>, path: &Path, name: &str, rel: &str) -> Result<()> {
        let meta = fs::symlink_metadata(path).map_err(|e| Error::io(path, e))?;
        zip.add_directory(format!("{name}/"), entry_options(&meta)?).map_err(|e| zip_error(path, e))?;

        let mut entries = fs::read_dir(path)
            .and_then(|entries| entries.collect::<io::Result<Vec<_>>>())
            .map_err(|e| Error::io(path, e))?;
        entries.sort_by_key(|e| e.file_name());
        let parent = path;
        for entry in entries {
            let path = entry.path();
            let child_rel = |n: &str| if rel.is_empty() { n.to_owned() } else { format!("{rel}/{n}") };
            let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else {
                self.summary.skipped.push(child_rel(&entry.file_name().to_string_lossy()));
                continue;
            };
            if self.leave_out.contains(&path) || self.linked.contains_key(&child_rel(&file_name)) {
                continue;
            }
            if rel.is_empty() && (file_name == EXPORTS_DIR || (file_name == GIT_DIR && !self.include_history)) {
                continue;
            }
            // Another repository's history (a clone in `research/`): unpacking
            // would leave it out.
            if !rel.is_empty() && !in_history(rel) && file_name.eq_ignore_ascii_case(GIT_DIR) {
                self.summary.skipped.push(child_rel(&file_name));
                continue;
            }
            let meta = fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
            if rel.is_empty() && meta.is_file() && crate::folder_icon::generated(parent, &file_name) {
                continue;
            }
            let child_name = format!("{name}/{file_name}");
            if meta.is_dir() {
                self.dir(zip, &path, &child_name, &child_rel(&file_name))?;
            } else if meta.is_file() {
                let options = entry_options(&meta)?.compression_method(CompressionMethod::Deflated);
                let options = options.large_file(meta.len() >= u64::from(u32::MAX));
                zip.start_file(child_name, options).map_err(|e| zip_error(&path, e))?;
                let mut file = fs::File::open(&path).map_err(|e| Error::io(&path, e))?;
                io::copy(&mut file, zip).map_err(|e| Error::io(&path, e))?;
                self.summary.files += 1;
            } else {
                // A symbolic link (which could point anywhere, and which
                // unpacking refuses) or a device, socket or pipe.
                self.summary.skipped.push(child_rel(&file_name));
            }
        }
        Ok(())
    }
}

/// Whether `rel`, a folder relative to the project, is in its `.git`.
fn in_history(rel: &str) -> bool {
    rel.split('/').next().is_some_and(|first| first.eq_ignore_ascii_case(GIT_DIR))
}

/// An entry's options: its modification time, both ways, and on Unix its
/// permissions.
fn entry_options(meta: &fs::Metadata) -> Result<FullFileOptions<'static, 'static>> {
    let mut options = SimpleFileOptions::default().into_full_options();
    if let Some(modified) = meta.modified().ok().and_then(|m| jiff::Timestamp::try_from(m).ok()) {
        options = options.last_modified_time(dos_time(modified));
        if let Ok(seconds) = u32::try_from(modified.as_second()) {
            let mut field = vec![1u8];
            field.extend_from_slice(&seconds.to_le_bytes());
            options.add_extra_field(EXTENDED_TIMESTAMP, field, false).map_err(|e| Error::Invalid(e.to_string()))?;
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        options = options.unix_permissions(meta.permissions().mode() & 0o777);
    }
    Ok(options)
}

/// A zip's DOS date and time: local, to two seconds, 1980 to 2107.
fn dos_time(at: jiff::Timestamp) -> DateTime {
    let local = jiff::tz::TimeZone::system().to_datetime(at);
    DateTime::from_date_and_time(
        u16::try_from(local.year()).unwrap_or(0),
        local.month().unsigned_abs(),
        local.day().unsigned_abs(),
        local.hour().unsigned_abs(),
        local.minute().unsigned_abs(),
        local.second().unsigned_abs(),
    )
    .unwrap_or_default()
}

fn zip_error(path: &Path, e: impl std::fmt::Display) -> Error {
    Error::parse(path, e)
}

/// Unpack `archive` into `dest`, which must not exist or be empty.
/// Refuses entries that would land outside it (`..`, absolute paths,
/// links). If the archive holds no `.git`, starts a repository with the
/// first commit `Unpacked from <file name>`. Returns the project folder.
///
/// An archive may come from anyone, so a history keeps only what git reads
/// as data (objects, refs, the index, logs). Whatever could make git run
/// programs, or change how it reads files or where it looks for them, is
/// left out: hooks, `info/attributes`, `config.worktree`, linked worktrees,
/// `commondir`, object alternates, and a `.git` file pointing elsewhere.
/// So is any `.git` deeper in the project, a repository of its own, whole.
/// The project's `.git/config` is replaced by a fresh default one, as
/// `git init` writes it, so remotes and other repository settings are not
/// carried over; the writer can add a remote again.
///
/// Every entry is checked before anything is written; if unpacking fails
/// after that, what was unpacked is removed again.
pub fn unpack(archive: &Path, dest: &Path) -> Result<PathBuf> {
    let created = match fs::symlink_metadata(dest) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => true,
        Err(e) => return Err(Error::io(dest, e)),
        Ok(meta) if meta.is_dir() => {
            let mut entries = fs::read_dir(dest).map_err(|e| Error::io(dest, e))?;
            if entries.next().is_some() {
                return Err(Error::AlreadyExists(dest.to_path_buf()));
            }
            false
        }
        Ok(_) => return Err(Error::AlreadyExists(dest.to_path_buf())),
    };

    let file = fs::File::open(archive).map_err(|e| Error::io(archive, e))?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| zip_error(archive, e))?;
    let plan = plan(&mut zip, archive)?;

    let result = (|| {
        fs::create_dir_all(dest).map_err(|e| Error::io(dest, e))?;
        let dest = fs::canonicalize(dest).map_err(|e| Error::io(dest, e))?;
        extract(&mut zip, &plan, &dest)?;
        let git_dir = dest.join(GIT_DIR);
        if git_dir.is_dir() {
            write_fresh_git_config(&git_dir)?;
            if dest.join("item-links").is_dir() {
                start_history(&dest, "Reconcile archived reference files")?;
            }
        } else {
            let name = archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            start_history(&dest, &format!("Unpacked from {name}"))?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        remove_unpacked(dest, created);
        return Err(e);
    }
    Ok(dest.to_path_buf())
}

/// One entry to unpack: where it goes, relative to the project folder.
struct Planned {
    index: usize,
    path: PathBuf,
    dir: bool,
}

/// Check every entry, and work out where each goes. Refuses the whole
/// archive if any entry is unsafe, or if it isn't one project folder.
fn plan<R: Read + Seek>(zip: &mut ZipArchive<R>, archive: &Path) -> Result<Vec<Planned>> {
    let refuse = |message: String| Error::Invalid(format!("{} can't be unpacked: {message}", archive.display()));
    let mut top: Option<String> = None;
    let mut plan = Vec::new();
    let mut has_manifest = false;
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index).map_err(|e| zip_error(archive, e))?;
        let name = entry.name().map_err(|e| zip_error(archive, e))?.into_owned();
        if entry.encrypted() {
            return Err(refuse(format!("{name:?} is encrypted")));
        }
        if name.contains('\\') || name.contains('\0') {
            return Err(refuse(format!("{name:?} isn't a plain path")));
        }
        let dir = entry.is_dir();
        if entry.is_symlink() {
            return Err(refuse(format!("{name:?} is a link")));
        }
        if let Some(mode) = entry.unix_mode() {
            let kind = mode & 0o170_000;
            if kind != 0 && kind != 0o100_000 && kind != 0o040_000 {
                return Err(refuse(format!("{name:?} is a special file")));
            }
        }
        // The zip crate's check, then our own, stricter one: only plain
        // names, no `.`, `..`, root or empty components.
        let enclosed = entry.enclosed_name().ok_or_else(|| refuse(format!("{name:?} lies outside the folder")))?;
        let parts: Vec<&str> = name.strip_suffix('/').unwrap_or(&name).split('/').collect();
        let Some((&first, rest)) = parts.split_first() else {
            return Err(refuse(format!("{name:?} lies outside the folder")));
        };
        if parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") {
            return Err(refuse(format!("{name:?} lies outside the folder")));
        }
        let components: Vec<_> = enclosed.components().collect();
        if components.len() != parts.len() || !components.iter().all(|c| matches!(c, Component::Normal(_))) {
            return Err(refuse(format!("{name:?} lies outside the folder")));
        }

        match &top {
            None => top = Some(first.to_owned()),
            Some(top) if top != first => {
                return Err(refuse(format!("it holds more than one folder ({top:?} and {first:?})")));
            }
            Some(_) => {}
        }
        let [second, in_second @ ..] = rest else {
            if !dir {
                return Err(refuse(format!("{name:?} isn't inside the project folder")));
            }
            continue;
        };
        let path: PathBuf = rest.iter().collect();
        if second.eq_ignore_ascii_case(GIT_DIR) {
            if unsafe_in_git_dir(in_second, dir) {
                continue;
            }
        } else if in_second.iter().any(|part| part.eq_ignore_ascii_case(GIT_DIR)) {
            continue;
        }
        if !dir && path == Path::new(MANIFEST_FILE) {
            has_manifest = true;
        }
        plan.push(Planned { index, path, dir });
    }
    if top.is_none() {
        return Err(refuse("it's empty".into()));
    }
    if !has_manifest {
        return Err(refuse(format!("it isn't a Longhand project (no {MANIFEST_FILE} in its folder)")));
    }
    Ok(plan)
}

/// Whether the entry at `rest` inside `.git` (or `.git` itself, when
/// `rest` is empty) is left out of an unpacked history, because it could
/// make git run programs, read files differently or look elsewhere.
/// Compared without case, for case-insensitive file systems.
fn unsafe_in_git_dir(rest: &[&str], dir: bool) -> bool {
    let is = |path: &[&str]| rest.len() == path.len() && rest.iter().zip(path).all(|(a, b)| a.eq_ignore_ascii_case(b));
    let first = |name: &str| rest.first().is_some_and(|f| f.eq_ignore_ascii_case(name));
    // A `.git` file is a link to a repository elsewhere.
    (rest.is_empty() && !dir)
        // Replaced by a fresh one: it can name programs (core.fsmonitor,
        // filters, aliases, core.sshCommand…).
        || is(&["config"])
        || first("hooks")
        || is(&["info", "attributes"])
        || rest.last().is_some_and(|l| l.eq_ignore_ascii_case("config.worktree"))
        || first("worktrees")
        || is(&["commondir"])
        || is(&["objects", "info", "alternates"])
        || is(&["objects", "info", "http-alternates"])
}

/// Write `.git/config` as a new repository's: gix initializes a scratch
/// repository inside `.git`, so its probe of the file system (executable
/// bits, case, links) is of the same one, and its config is copied.
fn write_fresh_git_config(git_dir: &Path) -> Result<()> {
    let scratch = git_dir.join(format!("longhand-init.{}.tmp", std::process::id()));
    let result = (|| {
        gix::init(&scratch).map_err(|e| Error::Vcs(e.to_string()))?;
        let config = fs::read(scratch.join(GIT_DIR).join("config")).map_err(|e| Error::io(&scratch, e))?;
        crate::fsutil::write_atomic(&git_dir.join("config"), &config)
    })();
    // Best effort: a leftover scratch folder does no harm.
    fs::remove_dir_all(&scratch).ok();
    result
}

/// Write the planned entries under `dest` (canonical), with their
/// modification times and (on Unix) permissions.
fn extract<R: Read + Seek>(zip: &mut ZipArchive<R>, plan: &[Planned], dest: &Path) -> Result<()> {
    for planned in plan {
        let out = dest.join(&planned.path);
        if planned.dir {
            fs::create_dir_all(&out).map_err(|e| Error::io(&out, e))?;
            continue;
        }
        let parent = out.parent().unwrap_or(dest);
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        // Checked again on disk: nothing on the way may lead elsewhere.
        let real_parent = fs::canonicalize(parent).map_err(|e| Error::io(parent, e))?;
        if !real_parent.starts_with(dest) {
            return Err(Error::Invalid(format!("{} lies outside {}", out.display(), dest.display())));
        }
        let mut entry = zip.by_index(planned.index).map_err(|e| zip_error(&out, e))?;
        let mut file =
            fs::OpenOptions::new().write(true).create_new(true).open(&out).map_err(|e| Error::io(&out, e))?;
        io::copy(&mut entry, &mut file).map_err(|e| Error::io(&out, e))?;
        // Times and permissions are restored where the file system allows:
        // the file's contents are what matters.
        if let Some(modified) = modified_time(&entry) {
            file.set_modified(modified).ok();
        }
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt as _;
            // Never setuid and the like; always readable and writable by
            // the writer.
            file.set_permissions(fs::Permissions::from_mode((mode & 0o777) | 0o600)).ok();
        }
    }
    Ok(())
}

/// An entry's modification time: the UTC extended timestamp if it has one,
/// else its DOS time, read as local time.
fn modified_time<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> Option<SystemTime> {
    let utc = entry.extra_data_fields().find_map(|field| {
        if let ExtraField::ExtendedTimestamp(ts) = field {
            ts.mod_time()
        } else {
            None
        }
    });
    let timestamp = match utc {
        Some(seconds) => jiff::Timestamp::from_second(i64::from(seconds)).ok()?,
        None => {
            let dos = entry.last_modified()?;
            let civil = jiff::civil::DateTime::new(
                i16::try_from(dos.year()).ok()?,
                i8::try_from(dos.month()).ok()?,
                i8::try_from(dos.day()).ok()?,
                i8::try_from(dos.hour()).ok()?,
                i8::try_from(dos.minute()).ok()?,
                i8::try_from(dos.second()).ok()?,
                0,
            )
            .ok()?;
            jiff::tz::TimeZone::system().to_timestamp(civil).ok()?
        }
    };
    SystemTime::try_from(timestamp).ok()
}

/// Start the unpacked project's history: a repository and a first commit
/// of everything, by whoever the writer's own commits are by.
fn start_history(root: &Path, message: &str) -> Result<()> {
    let manifest_path = root.join(MANIFEST_FILE);
    let manifest: Option<Manifest> =
        fs::read_to_string(&manifest_path).ok().and_then(|text| toml::from_str(&text).ok());
    let mut vcs = Vcs::open_or_init(root)?;
    let author = vcs.author(manifest.as_ref().map_or("", |m| m.author.as_str()));
    let versioning = manifest.map(|m| m.versioning).unwrap_or_default();
    vcs.commit_all(Some(message), &author, &versioning)?;
    Ok(())
}

/// Undo a failed unpack: remove the folder if it was made for it, else
/// empty it again. Best effort: the error that made the unpack fail is the
/// one reported.
fn remove_unpacked(dest: &Path, created: bool) {
    if created {
        fs::remove_dir_all(dest).ok();
        return;
    }
    if let Ok(entries) = fs::read_dir(dest) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if is_dir { fs::remove_dir_all(&path) } else { fs::remove_file(&path) }.ok();
        }
    }
}
