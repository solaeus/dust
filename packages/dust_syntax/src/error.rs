use annotate_snippets::Group;
use dust_error::DustError;
use dust_source::SourceId;

use crate::SyntaxId;

#[derive(Clone, Debug)]
pub enum SyntaxError {
    MissingTree(SourceId),
    MissingNode(SyntaxId),
    MissingChild {
        missing_index: u32,
        total_children: u32,
    },
}

impl<'a> DustError<'a> for SyntaxError {
    type Info = ();

    fn add_report(&self, _: Self::Info, groups: &mut Vec<Group<'a>>) {
        self.add_internal_report(groups);
    }
}
