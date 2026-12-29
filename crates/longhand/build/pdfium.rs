//! Verify the target archive and embed just its runtime and redistribution notices.
use flate2::read::GzDecoder;
use sha2::{Digest as _, Sha256};
use std::{
    env, fs,
    io::{self, Write as _},
    path::Path,
};

pub(super) fn bundle(dir: &Path, out: &Path) -> io::Result<()> {
    let os = env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").expect("Cargo architecture");
    let runtime = out.join("pdfium.bin");
    let notices = out.join("pdfium-notices.txt");
    fs::write(&runtime, [])?;
    let mut licenses = fs::File::create(notices)?;
    let (platform, library) = match os.as_str() {
        "linux" if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") => {
            ("linux", "lib/libpdfium.so")
        }
        "macos" => ("mac", "lib/libpdfium.dylib"),
        "windows" => ("win", "bin/pdfium.dll"),
        _ => return Ok(()),
    };
    let cpu = match arch.as_str() {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return Ok(()),
    };
    let file = format!("pdfium-{platform}-{cpu}.tgz");
    let sums = dir.join("SHA256SUMS");
    let path = dir.join(&file);
    println!("cargo:rerun-if-changed={}", sums.display());
    println!("cargo:rerun-if-changed={}", path.display());
    let bytes = fs::read(path)?;
    let signature = format!("{:x}  {file}", Sha256::digest(&bytes));
    if !fs::read_to_string(sums)?.lines().any(|s| s == signature) {
        return Err(io::Error::other(format!("Checksum mismatch for {file}")));
    }
    let mut archive = tar::Archive::new(GzDecoder::new(bytes.as_slice()));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.into_owned();
        if name == Path::new(library) {
            io::copy(&mut entry, &mut fs::File::create(&runtime)?)?;
        } else if name == Path::new("LICENSE") || name.starts_with("licenses") {
            writeln!(licenses, "\n{}\n", name.display())?;
            io::copy(&mut entry, &mut licenses)?;
        }
    }
    if fs::metadata(runtime)?.len() == 0 || licenses.metadata()?.len() == 0 {
        return Err(io::Error::other("Missing PDFium library or notices"));
    }
    Ok(())
}
