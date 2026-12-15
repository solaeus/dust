use dust_source::SourceId;

use crate::SyntaxId;

#[derive(Clone, Copy, Debug)]
pub enum SyntaxError {
    MissingTree(SourceId),
    MissingNode(SyntaxId),
    MissingChild {
        missing_index: u32,
        total_children: u32,
    },
}
