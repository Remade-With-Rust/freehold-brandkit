//! Freehold (written by brandkit): Settings ▸ Scripting & Expressions ▸ "What runs on its own".
//!
//! The switches live in `effectcraft_project::freehold::run`, and each choice in a file of its own
//! in the settings folder. The three settings rows mirror them: a person's change in Settings is
//! saved as their choice ([`sync_choices`]); when settings load, the rows show what is in force
//! ([`reflect`]), whatever a settings file says. Scripts can't change them
//! (`Scripting::same_permissions`).

use effectcraft_project::freehold::run::{self, Switch};

use crate::prefs::Prefs;

fn rows(p: &Prefs) -> [(Switch, bool); 3] {
    [
        (Switch::Expressions, p.scripting.run_expressions),
        (Switch::Plugins, p.scripting.load_plugins),
        (Switch::Scripts, p.scripting.run_startup_scripts),
    ]
}

/// The rows show what is in force now.
pub(crate) fn reflect(p: &mut Prefs) {
    p.scripting.run_expressions = run::allowed(Switch::Expressions);
    p.scripting.load_plugins = run::allowed(Switch::Plugins);
    p.scripting.run_startup_scripts = run::allowed(Switch::Scripts);
}

/// A row a person changed (`before` → `after`) becomes their choice.
pub(crate) fn sync_choices(before: &Prefs, after: &Prefs) {
    for ((switch, was), (_, now)) in rows(before).into_iter().zip(rows(after)) {
        if was != now
            && let Err(e) = run::choose(switch, now)
        {
            log::warn!("{}: the choice holds for this run but wasn't saved: {e}", switch.file_name());
        }
    }
}
