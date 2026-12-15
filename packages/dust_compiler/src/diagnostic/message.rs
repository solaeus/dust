use annotate_snippets::{Group, Level};

pub struct DiagnosticMessage<'a>(Group<'a>);

impl<'a> DiagnosticMessage<'a> {
    pub fn new(level: Level<'a>, title: &'a str) -> Self {
        Self(Group::with_title(level.primary_title(title)))
    }

    pub fn into_inner(self) -> Group<'a> {
        self.0
    }
}
