//! `language`: spelling and grammar. Harper is a third party reading the
//! writer's prose, so its ranges are checked before the editor uses them.

use std::cell::OnceCell;

use longhand_core::language::Checker;
use longhand_core::manifest::LanguageSettings;

use crate::check;
use crate::input::Input;

thread_local! {
    /// Building one takes a good part of a second.
    static CHECKER: OnceCell<Checker> = const { OnceCell::new() };
}

pub fn run(data: &[u8]) {
    let Some(prose) = Input::new(data).text() else { return };
    let found = CHECKER.with(|c| {
        c.get_or_init(|| Checker::new(&LanguageSettings::default(), ["Mara Voss", "Port Calder"])).check(prose)
    });
    for diagnostic in found {
        check::in_text(prose, &diagnostic.range, &diagnostic.rule);
        for fix in &diagnostic.fixes {
            check::in_text(prose, &fix.range, &diagnostic.rule);
        }
    }
}
