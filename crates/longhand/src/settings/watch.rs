//! Following changes to `config.toml` and `keymap.toml` made outside the
//! app (the writer's editor, a sync tool): the configuration directory is
//! watched, as the project folder is, and the files read again once they
//! have been quiet for a moment. A `config.toml` that no longer parses keeps
//! the settings as they were and makes the Settings page read-only, saying
//! why; the keymaps report a broken `keymap.toml` as they do on Reload
//! keymaps.

use std::future::poll_fn;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use std::time::Duration;

use gpui_kit::{App, Global, Task};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher as _};

use super::source::{ConfigProblem, apply_config};
use crate::config::{self, ConfigDir};

/// How long the file must be quiet before it is read again.
const DEBOUNCE: Duration = Duration::from_millis(200);

/// The watcher and the task that follows it, while the directory is watched.
struct ConfigWatch {
    _watcher: RecommendedWatcher,
    _task: Task<()>,
}

impl Global for ConfigWatch {}

/// Raised on the watcher's thread, awaited on the main thread.
#[derive(Default)]
struct Signal(Mutex<(bool, Option<Waker>)>);

impl Signal {
    fn raise(&self) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.0 = true;
        if let Some(waker) = state.1.take() {
            waker.wake();
        }
    }

    /// Whether it was raised since last taken; lowers it.
    fn take(&self) -> bool {
        std::mem::take(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()).0)
    }

    async fn wait(&self) {
        poll_fn(|cx| {
            let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if std::mem::take(&mut state.0) {
                Poll::Ready(())
            } else {
                state.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
}

/// Set up the Settings page's state.
pub fn init(cx: &mut App) {
    if !cx.has_global::<ConfigProblem>() {
        cx.set_global(ConfigProblem(None));
    }
}

/// Watch `config.toml` from now on.
pub fn start(cx: &mut App) {
    ensure_watching(cx);
}

/// Start watching the configuration directory if files are watched at all
/// ([`crate::app::WatchFiles`]), it exists and isn't watched yet (it may
/// only be made by the first setting saved).
pub fn ensure_watching(cx: &mut App) {
    if cx.has_global::<ConfigWatch>() || !cx.has_global::<crate::app::WatchFiles>() {
        return;
    }
    let Some(dir) = cx.try_global::<ConfigDir>().and_then(|d| d.0.clone()).filter(|d| d.is_dir()) else { return };
    let signal = Arc::new(Signal::default());
    let watcher = match watch(&dir, signal.clone()) {
        Ok(watcher) => watcher,
        Err(e) => {
            eprintln!("longhand: can't watch {} for changes: {e}", dir.display());
            return;
        }
    };
    let task = cx.spawn(async move |cx| {
        loop {
            signal.wait().await;
            loop {
                cx.background_executor().timer(DEBOUNCE).await;
                if !signal.take() {
                    break;
                }
            }
            cx.update(reload);
        }
    });
    cx.set_global(ConfigWatch { _watcher: watcher, _task: task });
}

fn watch(dir: &Path, signal: Arc<Signal>) -> notify::Result<RecommendedWatcher> {
    let files = [dir.join("config.toml"), dir.join("keymap.toml")];
    let handler = move |event: notify::Result<Event>| match event {
        Ok(event) if event.paths.iter().any(|p| files.contains(p)) && !event.kind.is_access() => signal.raise(),
        Ok(_) => {}
        Err(_) => signal.raise(),
    };
    let mut watcher = RecommendedWatcher::new(handler, notify::Config::default())?;
    watcher.watch(dir, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

/// Read `config.toml` and `keymap.toml` again and follow them: apply what
/// changed, or record why `config.toml` can't be used (keeping the settings
/// as they were).
pub fn reload(cx: &mut App) {
    reload_config(cx);
    if cx.has_global::<crate::keymap::Keymaps>() && cx.has_global::<config::Config>() {
        crate::keymap::reload(cx);
        cx.refresh_windows();
    }
}

fn reload_config(cx: &mut App) {
    let dir: Option<PathBuf> = cx.try_global::<ConfigDir>().and_then(|d| d.0.clone());
    let Some(dir) = dir else { return };
    match config::load(Some(&dir)) {
        (config, None) => {
            let had_problem = cx.try_global::<ConfigProblem>().is_some_and(|p| p.0.is_some());
            super::set_problem(None, cx);
            apply_config(config, cx);
            if had_problem {
                cx.refresh_windows();
            }
        }
        (_, Some(problem)) => {
            super::set_problem(Some(problem), cx);
            cx.refresh_windows();
        }
    }
}
