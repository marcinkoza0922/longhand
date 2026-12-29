//! Private snapshot and bounded PDFium invocations for one open reference.
use super::{Position, Scans};
use crate::pdf_worker::{self, Request};
use anyhow::{Context as _, Result, bail, ensure};
use std::{
    fs::File,
    io::Read as _,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(super) struct Document {
    input: tempfile::NamedTempFile,
    pub pages: usize,
    pub digest: String,
}

const LIMIT: u64 = 256 * 1024 * 1024;

impl Document {
    pub fn open(root: &Path, path: &str, cancel: &AtomicBool) -> Result<Self> {
        ensure!(
            pdf_worker::supported(),
            "PDF reading is unavailable on this platform."
        );
        let path = longhand_core::items::links::source(root, path)?;
        let mut source = File::open(path)?;
        ensure!(
            source.metadata()?.len() <= LIMIT,
            "This PDF exceeds 256 MiB."
        );
        let mut input = tempfile::NamedTempFile::new()?;
        let mut hash = blake3::Hasher::new();
        let mut buffer = vec![0; 65536];
        loop {
            ensure!(!cancel.load(Ordering::Relaxed), "Cancelled");
            let n = source.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            ensure!(
                hash.count() + u64::try_from(n)? <= LIMIT,
                "This PDF exceeds 256 MiB."
            );
            let chunk = buffer.get(..n).context("Invalid read length")?;
            hash.update(chunk);
            std::io::Write::write_all(&mut input, chunk)?;
        }
        let mut doc = Self {
            input,
            pages: 0,
            digest: hash.finalize().to_hex().to_string(),
        };
        let info = doc.run(Request::Count, cancel)?;
        doc.pages = std::str::from_utf8(&info)?.parse()?;
        ensure!(
            (1..=1_000_000).contains(&doc.pages),
            "Invalid PDF page count."
        );
        Ok(doc)
    }

    pub fn resume(&self, saved: Option<Position>) -> usize {
        saved
            .filter(|p| p.digest == self.digest && (1..=self.pages).contains(&p.page))
            .map_or(1, |p| p.page)
    }

    fn run(&self, request: Request, cancel: &AtomicBool) -> Result<Vec<u8>> {
        ensure!(!cancel.load(Ordering::Relaxed), "Cancelled");
        let dir = super::private_dir()?;
        let mut cmd = Command::new(std::env::current_exe()?);
        #[cfg(not(test))]
        cmd.arg("--pdf-worker");
        #[cfg(test)]
        cmd.args(["--exact", "pdf_worker::child", "--ignored"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .current_dir(dir.path())
            .env("LONGHAND_PDF_INPUT", self.input.path().canonicalize()?)
            .env("LONGHAND_PDF_REQUEST", serde_json::to_string(&request)?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                ensure!(
                    status.success(),
                    "Couldn’t read the PDF. It may be damaged or too complex."
                );
                break;
            }
            if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(15) {
                // It may have exited between polling and cancellation.
                child.kill().ok();
                child.wait()?;
                bail!("PDF reading stopped. The document took too long.");
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        if let Ok(file) = File::open(dir.path().join("error")) {
            let mut message = String::new();
            file.take(1024).read_to_string(&mut message)?;
            bail!("{message}");
        }
        let mut bytes = Vec::new();
        File::open(dir.path().join("result"))
            .context("The PDF reader returned no data.")?
            .take(u64::try_from(request.limit())? + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= request.limit(),
            "PDF output exceeds the reader limit."
        );
        Ok(bytes)
    }

    pub fn render(&self, page: usize, cancel: &AtomicBool) -> Result<image::DynamicImage> {
        bitmap(&self.run(Request::Render(page), cancel)?)
    }

    pub fn outline(&self, cancel: &AtomicBool) -> Result<Vec<(usize, String)>> {
        let rows: Vec<(usize, String)> =
            serde_json::from_slice(&self.run(Request::Outline, cancel)?)?;
        ensure!(
            rows.len() <= 5000 && rows.iter().all(|(n, _)| (1..=self.pages).contains(n)),
            "Invalid PDF outline."
        );
        Ok(rows)
    }

    pub fn text(&self, page: usize, cancel: &AtomicBool) -> Result<String> {
        Ok(String::from_utf8(self.run(Request::Text(page), cancel)?)?)
    }

    pub fn find(
        &self,
        query: &str,
        scans: &Scans,
        cancel: &AtomicBool,
    ) -> Result<Vec<(usize, String)>> {
        let bytes = self.run(Request::Search, cancel)?;
        matches(std::str::from_utf8(&bytes)?, query, self.pages, scans)
    }
}

fn bitmap(bytes: &[u8]) -> Result<image::DynamicImage> {
    let (width, rest) = bytes
        .split_first_chunk::<4>()
        .context("Missing page width.")?;
    let (height, data) = rest
        .split_first_chunk::<4>()
        .context("Missing page height.")?;
    let (w, h) = (u32::from_le_bytes(*width), u32::from_le_bytes(*height));
    ensure!(
        (1..=2048).contains(&w)
            && (1..=2048).contains(&h)
            && usize::try_from(w * h * 4)? == data.len(),
        "Invalid PDF page size."
    );
    let pixels = image::RgbaImage::from_raw(w, h, data.to_vec()).context("Invalid PDF page.")?;
    Ok(image::DynamicImage::ImageRgba8(pixels))
}

fn matches(text: &str, query: &str, pages: usize, scans: &Scans) -> Result<Vec<(usize, String)>> {
    let normalize = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let query = normalize(query);
    ensure!(
        !scans.is_empty() || !text.trim().is_empty(),
        "No searchable text in this PDF."
    );
    let mut rows = Vec::new();
    for (i, page) in text.split('\x0c').take(pages).enumerate() {
        let line = normalize(page);
        let scan = scans
            .get(&(i + 1))
            .map(|s| normalize(s))
            .unwrap_or_default();
        let line = if line.contains(&query) { line } else { scan };
        if let Some((before, after)) = line.split_once(&query) {
            let start = before.char_indices().rev().nth(32).map_or(0, |(i, _)| i);
            let snippet = before
                .get(start..)
                .unwrap_or_default()
                .chars()
                .chain(query.chars())
                .chain(after.chars())
                .take(120)
                .collect();
            rows.push((i + 1, snippet));
            ensure!(
                rows.len() <= 1000,
                "Over 1,000 matching pages. Try a longer phrase."
            );
        }
    }
    ensure!(!rows.is_empty(), "No matching pages.");
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_reader_validates_bitmap_dimensions_and_payload() {
        assert!(bitmap(&[0; 8]).is_err());
        assert!(bitmap(&[1, 0, 0, 0, 1, 0, 0, 0]).is_err());
        assert!(bitmap(&[1, 0, 0, 0, 1, 0, 0, 0, 1, 2, 3, 4]).is_ok());
    }

    #[test]
    fn pdf_reader_search_counts_blank_sheets_and_stays_on_one_page() {
        let text = "\x0cFÉRRY\n  crossing\x0cPort\x0c";
        assert_eq!(
            matches(text, "férry crossing", 3, &Scans::new()).unwrap(),
            [(2, "férry crossing".into())]
        );
        assert!(matches(text, "crossing port", 3, &Scans::new()).is_err());
        assert!(matches("\x0c", "letters", 1, &Scans::new()).is_err());
        let scans = Scans::from([(1, "Letters".into())]);
        assert_eq!(matches(text, "letters", 3, &scans).unwrap()[0].0, 1);
    }

    #[test]
    fn pdf_reader_rejects_invalid_positions_and_cancelled_work() {
        let doc = Document {
            input: tempfile::NamedTempFile::new().unwrap(),
            digest: "current".into(),
            pages: 3,
        };
        for (digest, page) in [("current", 0), ("old", 2), ("current", 4)] {
            assert_eq!(
                doc.resume(Some(Position {
                    digest: digest.into(),
                    page
                })),
                1
            );
        }
        assert!(doc.render(1, &AtomicBool::new(true)).is_err());
    }
}
