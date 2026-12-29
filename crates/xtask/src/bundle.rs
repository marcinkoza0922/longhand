//! Build the standalone Linux player beside Longhand, then optionally launch it.
use crate::{Result, workspace_root};
use std::{env, path::PathBuf, process::Command};

pub(super) fn run(launch: bool, args: &[String]) -> Result<()> {
    let (mut editor, player) = commands(launch, args)?;
    if cfg!(target_os = "linux") {
        let mut player = player;
        player_libraries(&mut player);
        if !player.status()?.success() {
            return Err("building longhand-player failed. Check the GStreamer and PulseAudio development packages (README.md).".into());
        }
    }
    let status = editor.status()?;
    if !status.success() {
        return Err(format!("Longhand command failed ({status})").into());
    }
    Ok(())
}

fn commands(launch: bool, args: &[String]) -> Result<(Command, Command)> {
    // Both workspaces must agree on the output directory. Keep the caller's
    // working directory so relative project paths still work from a subfolder.
    let root = workspace_root();
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut editor = Command::new(&cargo);
    let mut player = Command::new(&cargo);
    editor
        .arg(if launch { "run" } else { "build" })
        .args(["-p", "longhand"]);
    player
        .args(["build", "--locked", "--manifest-path"])
        .arg(root.join("playback/Cargo.toml"));
    for cmd in [&mut editor, &mut player] {
        cmd.arg("--target-dir").arg(&target);
    }
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--release" => {
                player.arg(arg);
                editor.arg(arg);
            }
            "--no-default-features" => {
                editor.arg(arg);
            }
            "--" if launch => {
                editor.arg("--").args(rest);
                break;
            }
            _ => return Err(format!("unexpected argument {arg:?}. See cargo xtask help.").into()),
        }
    }
    Ok((editor, player))
}

// Some Linux desktops have the runtime plugins but only ship the development
// libraries in an installed Freedesktop SDK. Keep its search paths local to
// the helper build and leave explicit pkg-config settings alone.
fn player_libraries(player: &mut Command) {
    if env::var_os("PKG_CONFIG_PATH").is_some()
        || env::var_os("PKG_CONFIG_LIBDIR").is_some()
        || Command::new("pkg-config")
            .args(["--exists", "gstreamer-app-1.0 >= 1.22"])
            .status()
            .is_ok_and(|s| s.success())
    {
        return;
    }
    if let Some(lib) = sdk_lib() {
        player.env("PKG_CONFIG_PATH", lib.join("pkgconfig"));
        let mut paths = vec![lib];
        if let Some(old) = env::var_os("LIBRARY_PATH") {
            paths.extend(env::split_paths(&old));
        }
        if let Ok(value) = env::join_paths(paths) {
            player.env("LIBRARY_PATH", value);
        }
    }
}

fn sdk_lib() -> Option<PathBuf> {
    let arch = env::consts::ARCH;
    let list = Command::new("flatpak")
        .args(["list", "--runtime", "--columns=ref"])
        .output()
        .ok()?;
    let refs = String::from_utf8(list.stdout).ok()?;
    let prefix = format!("org.freedesktop.Sdk/{arch}/");
    let sdk = refs
        .lines()
        .filter(|line| line.starts_with(&prefix))
        .max()?;
    let info = Command::new("flatpak")
        .args(["info", "--show-location", sdk])
        .output()
        .ok()?;
    let path = String::from_utf8(info.stdout).ok()?;
    let lib = PathBuf::from(path.trim()).join(format!("files/lib/{arch}-linux-gnu"));
    (info.status.success() && lib.join("pkgconfig/gstreamer-app-1.0.pc").is_file()).then_some(lib)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_and_target_are_shared_but_editor_options_and_arguments_are_private() {
        let args = [
            "--no-default-features",
            "--release",
            "--",
            "My Novel",
            "--release",
        ]
        .map(String::from);
        let (editor, player) = commands(true, &args).unwrap();
        let editor = editor.get_args().collect::<Vec<_>>();
        let player = player.get_args().collect::<Vec<_>>();
        assert_eq!(editor[0], "run");
        assert_eq!(player[0], "build");
        assert_eq!(editor[4], player[5]);
        assert_eq!(player[6..], ["--release"]);
        assert_eq!(
            editor[5..],
            [
                "--no-default-features",
                "--release",
                "--",
                "My Novel",
                "--release"
            ]
        );
        assert!(commands(false, &args).is_err());
        assert!(commands(true, &["--unknown".into()]).is_err());
    }
}
