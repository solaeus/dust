use dust_source::{Position, SourceId};

use crate::{
    SyntaxId,
    components::SyntaxComponent,
    error::SyntaxError,
    node::{SyntaxChildrenKind, SyntaxKind, SyntaxNode},
    tree::SyntaxTree,
};

#[derive(Clone, Copy, Debug)]
pub struct SyntaxReader<'a> {
    pub id: SyntaxId,
    pub node: SyntaxNode,
    tree: &'a SyntaxTree,
}

impl<'a> SyntaxReader<'a> {
    pub fn new(id: SyntaxId, node: SyntaxNode, tree: &'a SyntaxTree) -> Self {
        Self { id, node, tree }
    }

    pub fn source_id(&self) -> SourceId {
        self.tree.source_id
    }

    pub fn position(&self) -> Position {
        Position::new(self.tree.source_id, self.node.span)
    }

    pub fn child_count(&self) -> usize {
        match self.node.children_kind {
            SyntaxChildrenKind::None => 0,
            SyntaxChildrenKind::Single => 1,
            SyntaxChildrenKind::Binary => 2,
            SyntaxChildrenKind::Many => {
                (self.node.children.right - self.node.children.left) as usize
            }
        }
    }

    pub fn has_children(&self) -> bool {
        self.node.children_kind != SyntaxChildrenKind::None
    }

    pub fn has_left_child(&self) -> bool {
        matches!(
            self.node.children_kind,
            SyntaxChildrenKind::Single | SyntaxChildrenKind::Binary | SyntaxChildrenKind::Many
        )
    }

    pub fn has_right_child(&self) -> bool {
        matches!(
            self.node.children_kind,
            SyntaxChildrenKind::Binary | SyntaxChildrenKind::Many
        )
    }

    pub fn single_child(&self) -> Result<Self, SyntaxError> {
        debug_assert!(self.node.children_kind == SyntaxChildrenKind::Single);

        let left_id = self.node.children.left_id();
        let left = self.tree.read_node(left_id)?;

        Ok(left)
    }

    pub fn binary_children(&self) -> Result<(Self, Self), SyntaxError> {
        debug_assert!(self.node.children_kind == SyntaxChildrenKind::Binary);

        let left_id = self.node.children.left_id();
        let right_id = self.node.children.right_id();

        let left_child = self.tree.read_node(left_id)?;
        let right_child = self.tree.read_node(right_id)?;

        Ok((left_child, right_child))
    }

    pub fn last_child(&self) -> Result<Option<Self>, SyntaxError> {
        if !self.has_children() {
            return Ok(None);
        }

        match self.node.children_kind {
            SyntaxChildrenKind::None => Ok(None),
            SyntaxChildrenKind::Single => {
                let id = self.node.children.left_id();

                self.tree.read_node(id).map(Some)
            }
            SyntaxChildrenKind::Binary => {
                let id = self.node.children.right_id();

                self.tree.read_node(id).map(Some)
            }
            SyntaxChildrenKind::Many => {
                let last_index = self.node.children.right as usize - 1;
                let id = self.tree.children[last_index];

                self.tree.read_node(id).map(Some)
            }
        }
    }

    pub fn children(self) -> SyntaxIterator<'a> {
        SyntaxIterator {
            parent: self,
            current_index: 0,
        }
    }

    pub fn child_pairs(self) -> SyntaxPairIterator<'a> {
        SyntaxPairIterator {
            parent: self,
            current_index: 0,
        }
    }

    pub fn as_component<T: SyntaxComponent<'a>>(&'a self) -> Result<T, SyntaxError> {
        T::from_reader(self)
    }

    pub fn draw_text_tree(&self, buffer: &mut String) {
        let mut ancestors = Vec::new();

        self.draw_text_tree_line(buffer, &mut ancestors, true);
    }

    fn draw_text_tree_line(&self, buffer: &mut String, ancestors: &mut Vec<bool>, is_last: bool) {
        for ancestor_is_last in &*ancestors {
            let indent = if *ancestor_is_last { "    " } else { "│   " };

            buffer.push_str(indent);
        }

        let connector = if self.node.kind == SyntaxKind::Root {
            "•"
        } else if is_last {
            "└─ "
        } else {
            "├─ "
        };

        buffer.push_str(connector);
        buffer.push_str(self.node.kind.as_str());

        if let Some(info) = self.node.flags.info(self.node.kind) {
            buffer.push_str(" (");
            buffer.push_str(info);
            buffer.push(')');
        }

        buffer.push('\n');

        let child_count = self.child_count();

        ancestors.push(is_last);

        if child_count == 0 {
            ancestors.pop();

            return;
        }

        let mut children = self.children().collect::<Vec<SyntaxReader>>();

        children.sort_by_key(|child| child.node.span);

        for (index, child) in children.into_iter().enumerate() {
            let child_is_last = index == child_count.saturating_sub(1);

            child.draw_text_tree_line(buffer, ancestors, child_is_last);
        }

        ancestors.pop();
    }
}

#[derive(Debug)]
pub struct SyntaxIterator<'a> {
    parent: SyntaxReader<'a>,
    current_index: usize,
}

impl<'a> SyntaxIterator<'a> {
    pub fn expect_next(&mut self) -> Result<SyntaxReader<'a>, SyntaxError> {
        self.next().ok_or_else(|| SyntaxError::MissingChild {
            missing_index: self.current_index as u32,
            total_children: self.parent.child_count() as u32,
        })
    }
}

impl<'a> Iterator for SyntaxIterator<'a> {
    type Item = SyntaxReader<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let id = match self.parent.node.children_kind {
            SyntaxChildrenKind::Single | SyntaxChildrenKind::Binary if self.current_index == 0 => {
                self.parent.node.children.left_id()
            }
            SyntaxChildrenKind::Binary if self.current_index == 1 => {
                self.parent.node.children.right_id()
            }
            SyntaxChildrenKind::Many => {
                let start = self.parent.node.children.left as usize;
                let end = self.parent.node.children.right as usize;
                let index = start + self.current_index;

                if index >= end {
                    return None;
                }

                self.parent.tree.children[index]
            }
            _ => return None,
        };
        let node = self.parent.tree.nodes[id.0 as usize];

        self.current_index += 1;

        Some(SyntaxReader::new(id, node, self.parent.tree))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let start_length = self.parent.child_count();
        let remaining = start_length.saturating_sub(self.current_index);

        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for SyntaxIterator<'_> {}

pub struct SyntaxPairIterator<'a> {
    parent: SyntaxReader<'a>,
    current_index: usize,
}

impl<'a> Iterator for SyntaxPairIterator<'a> {
    type Item = (SyntaxReader<'a>, SyntaxReader<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let (left_id, right_id) = match self.parent.node.children_kind {
            SyntaxChildrenKind::Binary if self.current_index == 0 => (
                self.parent.node.children.left_id(),
                self.parent.node.children.right_id(),
            ),
            SyntaxChildrenKind::Many => {
                let start = self.parent.node.children.left as usize;
                let left_index = start + self.current_index;
                let right_index = left_index + 1;

                if right_index >= self.parent.node.children.right as usize {
                    return None;
                }

                (
                    self.parent.tree.children[left_index],
                    self.parent.tree.children[right_index],
                )
            }
            _ => return None,
        };
        let left_node = self.parent.tree.nodes[left_id.0 as usize];
        let right_node = self.parent.tree.nodes[right_id.0 as usize];

        self.current_index += 2;

        Some((
            SyntaxReader::new(left_id, left_node, self.parent.tree),
            SyntaxReader::new(right_id, right_node, self.parent.tree),
        ))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let start_length = self.parent.child_count() / 2;
        let remaining = start_length.saturating_sub(self.current_index / 2);

        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for SyntaxPairIterator<'_> {}
