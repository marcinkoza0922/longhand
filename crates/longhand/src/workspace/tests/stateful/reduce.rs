//! Minimize a replay while keeping the same first failed observation.

use super::{Action, Model, State, Trace};

fn valid(trace: &Trace) -> bool {
    use Action::*;
    let mut model = Model::start();
    for &action in &trace.actions {
        let allowed = match action {
            Cancel => model.dialog,
            Copy | Discard => model.dialog && model.missing,
            Keep | Reload => model.state == State::Conflict && !model.missing,
            Delete | Replace => model.disk.is_some(),
            Type(_) => model.editor.is_some(),
            Fail => model.state == State::Pending && model.disk == model.loaded,
            Leave => model.state == State::Failed,
            ExistingFolder => !model.existing,
            Save | Wait(_) | Refresh => true,
        };
        if !allowed || (model.dialog && !matches!(action, Cancel | Copy | Discard)) {
            return false;
        }
        model.apply(action);
    }
    true
}

pub(super) fn reduce(trace: &Trace, mut reproduces: impl FnMut(&Trace) -> bool) -> Trace {
    let mut trace = trace.clone();
    let mut size = trace.actions.len();
    while size > 0 {
        let mut start = 0;
        while start + size <= trace.actions.len() {
            let mut candidate = trace.clone();
            candidate.actions.drain(start..start + size);
            if valid(&candidate) && reproduces(&candidate) {
                trace = candidate;
            } else {
                start += 1;
            }
        }
        size /= 2;
    }
    for index in 0..trace.actions.len() {
        let simpler = match trace.actions[index] {
            Action::Type(_) => Action::Type('a'),
            Action::Wait(ms) if ms > 1 => Action::Wait(1),
            _ => continue,
        };
        let mut candidate = trace.clone();
        candidate.actions[index] = simpler;
        if valid(&candidate) && reproduces(&candidate) {
            trace = candidate;
        }
    }
    trace
}

#[test]
fn stale_copy_is_detected_and_reduced() {
    use Action::*;
    let trace = Trace {
        version: 1,
        seed: 0,
        actions: vec![
            Type('x'),
            Wait(799),
            Delete,
            Refresh,
            Save,
            Cancel,
            Type('y'),
            Wait(800),
            Save,
            Copy,
        ],
    };
    let stale = |trace: &Trace| {
        let mut model = Model::start();
        let mut cached = None;
        for &action in &trace.actions {
            if matches!(action, Cancel) {
                cached = model.editor.clone();
            }
            model.apply(action);
        }
        cached.is_some() && model.copy.is_some() && cached != model.copy
    };
    assert!(stale(&trace));
    let reduced = reduce(&trace, stale);
    assert!(stale(&reduced));
    assert_eq!(reduced.actions.len(), 7);
}
