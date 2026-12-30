//! Allow only the packaged decoder, system runtime and fixed GStreamer plugins.
use anyhow::{Context, Result};
use std::{path::Path, process::Command};

const PLUGINS: &[&str] = &[
    "coreelements",
    "typefindfunctions",
    "app",
    "audioparsers",
    "id3demux",
    "audioconvert",
    "audioresample",
    "audiofx",
    "videofilter",
    "videoconvertscale",
    "videorate",
    "videoparsersbad",
    "libav",
    "openh264",
    "vpx",
    "opus",
    "matroska",
    "isomp4",
    "flac",
    "ogg",
    "vorbis",
    "wavparse",
    "mpg123",
];

fn runtime(path: &str) -> std::path::PathBuf {
    // Test a clean installation even when the container cannot nest Bubblewrap.
    #[cfg(test)]
    if let Some(root) = std::env::var_os("LONGHAND_TEST_RUNTIME") {
        return Path::new(&root).join(path.trim_start_matches('/'));
    }
    path.into()
}

pub(super) fn command(helper: &Path) -> Result<Command> {
    let mut command = Command::new("/usr/bin/bwrap");
    command.env_clear().args([
        "--unshare-all",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--new-session",
    ]);
    command
        .arg("--ro-bind")
        .arg(runtime("/usr/lib"))
        .arg("/usr/lib")
        .arg("--ro-bind-try")
        .arg(runtime("/usr/lib64"))
        .arg("/usr/lib64");
    command.args([
        "--symlink",
        "usr/lib64",
        "/lib64",
        "--symlink",
        "usr/lib",
        "/lib",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--chdir",
        "/tmp",
        "--setenv",
        "HOME",
        "/tmp",
        "--setenv",
        "GST_REGISTRY",
        "/tmp/registry.bin",
        "--setenv",
        "MALLOC_ARENA_MAX",
        "2",
        "--setenv",
        "GST_PLUGIN_SYSTEM_PATH_1_0",
        "/plugins",
        "--setenv",
        "GST_PLUGIN_SCANNER_1_0",
        "/scanner",
    ]);
    let dirs = [
        "/usr/lib64",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/lib",
    ];
    let root = dirs
        .iter()
        .map(|dir| runtime(dir).join("gstreamer-1.0"))
        .find(|dir| dir.join("libgstcoreelements.so").is_file())
        .context("Install the GStreamer runtime plugins.")?;
    let scanner = std::iter::once(runtime("/usr/libexec/gstreamer-1.0/gst-plugin-scanner"))
        .chain(
            dirs.iter()
                .map(|dir| runtime(dir).join("gstreamer1.0/gstreamer-1.0/gst-plugin-scanner")),
        )
        .chain(std::iter::once(root.join("gst-plugin-scanner")))
        .find(|path| path.is_file())
        .context("Install the GStreamer plugin scanner.")?;
    command.arg("--ro-bind").arg(scanner).arg("/scanner");
    for plugin in PLUGINS {
        let name = format!("libgst{plugin}.so");
        command
            .arg("--ro-bind-try")
            .arg(root.join(&name))
            .arg(format!("/plugins/{name}"));
    }
    command
        .arg("--ro-bind")
        .arg(helper)
        .args(["/player", "/player"]);
    Ok(command)
}
