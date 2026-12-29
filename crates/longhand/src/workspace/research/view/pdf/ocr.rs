//! Give Tesseract only a rendered page, in a private temporary directory.
use anyhow::{Context as _, Result, bail, ensure};
use std::{
    fs::File,
    io::Read as _,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(super) fn recognize(image: &image::DynamicImage, cancel: &AtomicBool) -> Result<String> {
    let dir = super::private_dir()?;
    image.save(dir.path().join("page.png"))?;
    ensure!(!cancel.load(Ordering::Relaxed), "Cancelled");
    let mut cmd = Command::new("tesseract");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .current_dir(dir.path())
        .args(["page.png", "page", "-l", "eng"])
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context(
            "Install Tesseract with English language data and put tesseract on PATH to use OCR.",
        )?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                "OCR failed. Check that Tesseract has English language data."
            );
            break;
        }
        if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(30) {
            // The process may have exited since the last poll.
            child.kill().ok();
            child.wait()?;
            bail!("OCR stopped after 30 seconds.");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut text = String::new();
    File::open(dir.path().join("page.txt"))?
        .take(1024 * 1024 + 1)
        .read_to_string(&mut text)?;
    ensure!(text.len() <= 1024 * 1024, "OCR exceeds 1 MiB on this page.");
    ensure!(!text.trim().is_empty(), "OCR found no text on this page.");
    Ok(text)
}
