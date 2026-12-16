//! `--window`: a real window, shot with KDE's Spectacle, for what only the
//! desktop shows (the title bar, scaling, animations). It comes up in front
//! of whatever the writer is doing. Nothing can type or click into a window
//! on KDE Wayland, so keys come from the app itself (`LONGHAND_KEYS`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, fs, thread};

use super::{External, ShotArgs};
use crate::{Result, which, workspace_root};

/// Build the app; where it is.
pub(super) fn build() -> Result<PathBuf> {
    which("spectacle").ok_or("spectacle (KDE) is needed for screenshots of a window")?;
    let root = workspace_root();
    let status = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .args(["build", "--quiet", "--package", "longhand"])
        .current_dir(&root)
        .status()?;
    if !status.success() {
        return Err("building longhand failed".into());
    }
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    Ok(target.join("debug/longhand"))
}

pub(super) fn command(app: &Path, project: Option<&Path>) -> Command {
    let mut command = Command::new(app);
    command.args(project);
    command
}

pub(super) fn shoot(mut command: Command, args: &ShotArgs, external: &External, png: &Path, log: &Path) -> Result<()> {
    let out = png.parent().ok_or("the screenshot goes in a folder")?;
    let mut child = command
        .stdout(fs::File::create(log)?)
        .stderr(Stdio::from(fs::File::options().append(true).open(log)?))
        .spawn()?;
    if external.is_empty() {
        thread::sleep(args.wait);
    } else {
        external.write()?;
        thread::sleep(args.wait.saturating_sub(super::EXTERNAL_AFTER).max(Duration::from_secs(1)));
    }
    if let Some(status) = child.try_wait()? {
        let log_text = fs::read_to_string(log).unwrap_or_default();
        return Err(format!("longhand exited early ({status}); {}:\n{log_text}", log.display()).into());
    }
    // Other apps (another Longhand) may have taken focus meanwhile: bring
    // this one's window to the front, and give it time to draw.
    if activate_window(child.id(), out) {
        thread::sleep(Duration::from_millis(800));
    }
    // -a takes the active window. Spectacle is one instance per
    // session: while another shot is being taken, it may report success
    // and write nothing, so check and try again.
    let mut shot = Ok(());
    for attempt in 0..4 {
        if attempt > 0 {
            thread::sleep(Duration::from_secs(2));
            activate_window(child.id(), out);
            thread::sleep(Duration::from_millis(500));
        }
        shot = match Command::new("spectacle").args(["-b", "-n", "-a", "-o"]).arg(png).status() {
            Ok(status) if status.success() && png.is_file() => Ok(()),
            Ok(status) if status.success() => Err("spectacle wrote no screenshot".to_owned()),
            Ok(_) => Err("spectacle failed".to_owned()),
            Err(e) => Err(format!("spectacle: {e}")),
        };
        if shot.is_ok() {
            break;
        }
    }
    child.kill()?;
    child.wait()?;
    Ok(shot?)
}

/// Make the window of process `pid` the active one, through a KWin script
/// (KDE Plasma 6). Whether it ran.
fn activate_window(pid: u32, out: &Path) -> bool {
    let Some(qdbus) = which("qdbus") else { return false };
    let script = out.join("activate-window.js");
    let window = format!("for (const w of workspace.windowList()) if (w.pid === {pid})");
    let source = format!("{window} {{ w.keepAbove = true; workspace.activeWindow = w; }}");
    if fs::write(&script, source).is_err() {
        return false;
    }
    let name = format!("longhand-shot-{pid}");
    let kwin = |path: &str, method: &str, args: &[&str]| {
        let mut command = Command::new(&qdbus);
        let output = command.args(["org.kde.KWin", path, method]).args(args).stderr(Stdio::null()).output();
        output.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let scripting = "org.kde.kwin.Scripting";
    let id = kwin("/Scripting", &format!("{scripting}.loadScript"), &[&script.to_string_lossy(), &name]);
    let id = id.and_then(|id| id.parse::<i64>().ok()).filter(|id| *id >= 0);
    let ran = id.is_some_and(|id| kwin(&format!("/Scripting/Script{id}"), "org.kde.kwin.Script.run", &[]).is_some());
    kwin("/Scripting", &format!("{scripting}.unloadScript"), &[&name]);
    ran
}
