//! Top-level error for the Dust language API that can create detailed reports with source code
//! annotations.
use annotate_snippets::{Group, Level};

use std::fmt::Debug;

pub trait DustError<'a>: Sized + Debug {
    type Info;

    fn add_report(&self, context: Self::Info, groups: &mut Vec<Group<'a>>);

    fn add_internal_report(&self, groups: &mut Vec<Group<'a>>)
    where
        Self: Debug,
    {
        let group = Group::with_title(Level::ERROR.primary_title("Internal error"))
            .element(Level::ERROR.message(format!("{self:?}")))
            .element(Level::NOTE.message(
                "Woops! This is a bug. 🐛 If this is a released version of Dust, please report this to the developers.",
            ));

        groups.push(group);
    }
}
