//! Scoped filesystem probes for disposable test projects.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

#[cfg(test)]
pub(crate) mod child;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Create,
    Write,
    Sync,
    Compare,
    Read,
    Rename,
    Cleanup,
    Directory,
    Installed,
    Advanced,
}

#[derive(Clone, Debug)]
pub enum Effect {
    Fail,
    Collision,
    Prefix,
    Replace(String),
    Stop,
}

#[derive(Debug)]
struct Probe {
    effects: Vec<(Op, usize, Effect)>,
    calls: Vec<(Op, Option<io::ErrorKind>)>,
}

static PROBES: Mutex<BTreeMap<PathBuf, Probe>> = Mutex::new(BTreeMap::new());

fn probes() -> MutexGuard<'static, BTreeMap<PathBuf, Probe>> {
    PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Exact target identity keeps unrelated background writes out of the trace.
pub struct Plan(PathBuf);

impl Plan {
    pub fn new(root: &Path, relative: &str, effects: Vec<(Op, usize, Effect)>) -> Self {
        let path = root.join(relative);
        let mut registry = probes();
        assert!(
            !registry.contains_key(&path),
            "duplicate probe for {}",
            path.display()
        );
        registry.insert(
            path.clone(),
            Probe {
                effects,
                calls: Vec::new(),
            },
        );
        Self(path)
    }

    pub fn calls(&self) -> Vec<(Op, Option<io::ErrorKind>)> {
        probes().get(&self.0).expect("live plan").calls.clone()
    }
}

impl Drop for Plan {
    fn drop(&mut self) {
        let probe = probes().remove(&self.0).expect("live plan");
        if !std::thread::panicking() {
            assert!(
                probe.effects.is_empty(),
                "missed fault at {}: {probe:?}",
                self.0.display()
            );
        }
    }
}

pub fn io<T>(
    target: &Path,
    op: Op,
    action: impl FnOnce(Option<Effect>) -> io::Result<T>,
) -> io::Result<T> {
    let (index, effect) = {
        let mut registry = probes();
        let Some(probe) = registry.get_mut(target) else {
            drop(registry);
            return action(None);
        };
        let occurrence = 1 + probe.calls.iter().filter(|(call, _)| *call == op).count();
        let effect = probe
            .effects
            .iter()
            .position(|(call, n, _)| *call == op && *n == occurrence)
            .map(|i| probe.effects.remove(i).2);
        let index = probe.calls.len();
        probe.calls.push((op, None));
        (index, effect)
    };
    let result = match effect {
        Some(Effect::Fail) => Err(io::Error::other("injected write failure")),
        Some(Effect::Replace(text)) => fs::write(target, text).and_then(|()| action(None)),
        Some(Effect::Stop) => {
            println!("checkpoint {op:?}");
            io::stdout().flush()?;
            let mut permission = String::new();
            io::stdin().read_line(&mut permission)?;
            if permission.trim() != "continue" {
                return Err(io::Error::other("missing permission"));
            }
            action(None)
        }
        other => action(other),
    };
    if let Some(call) = probes()
        .get_mut(target)
        .and_then(|probe| probe.calls.get_mut(index))
    {
        call.1 = result.as_ref().err().map(io::Error::kind);
    }
    result
}

pub fn write(target: &Path, file: &mut fs::File, bytes: &[u8]) -> io::Result<()> {
    io(target, Op::Write, |effect| {
        if matches!(effect, Some(Effect::Prefix)) {
            file.write_all(bytes.get(..bytes.len() / 2).expect("half a byte slice"))?;
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                "injected space error",
            ));
        }
        file.write_all(bytes)
    })?;
    io(target, Op::Sync, |_| file.sync_all())
}
