//! Allow only the packaged decoder, system runtime and fixed GStreamer plugins.
use anyhow::{Context, Result};
use std::{path::Path, process::Command};

const PLUGINS: &[&str] = &[
    "coreelements",
    "typefindfunctions",
    "app",
    "audioparsers",
    "audioconvert",
    "audioresample",
    "audiofx",
    "videofilter",
    "videoconvertscale",
    "videorate",
    "videoparsersbad",
    "libav",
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

pub(super) fn command(helper: &Path) -> Result<Command> {
    let mut command = Command::new("/usr/bin/bwrap");
    command.env_clear().args([
        "--unshare-all",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--new-session",
        "--ro-bind",
        "/usr/lib",
        "/usr/lib",
        "--ro-bind-try",
        "/usr/lib64",
        "/usr/lib64",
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
        .map(|dir| Path::new(dir).join("gstreamer-1.0"))
        .find(|dir| dir.join("libgstcoreelements.so").is_file())
        .context("Install the GStreamer runtime plugins.")?;
    let scanner =
        std::iter::once(Path::new("/usr/libexec/gstreamer-1.0/gst-plugin-scanner").to_owned())
            .chain(
                dirs.iter().map(|dir| {
                    Path::new(dir).join("gstreamer1.0/gstreamer-1.0/gst-plugin-scanner")
                }),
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
