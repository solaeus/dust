use std::{
    borrow::Cow,
    fmt::{self, Debug, Display, Formatter},
    io::{self},
    ops::Range,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tracing::{error, warn};

#[derive(Debug, Clone)]
pub struct Source<'src> {
    program_name: String,
    files: Vec<SourceFile<'src>>,
}

impl<'src> Source<'src> {
    pub fn new(program_name: String) -> Self {
        Self {
            program_name,
            files: Vec::new(),
        }
    }

    pub fn with_capacity(program_name: String, capacity: usize) -> Self {
        Self {
            program_name,
            files: Vec::with_capacity(capacity),
        }
    }

    pub fn into_program_name(self) -> String {
        self.program_name
    }

    pub fn program_name(&self) -> &String {
        &self.program_name
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn files(&self) -> &[SourceFile<'src>] {
        &self.files
    }

    pub fn add_file(&mut self, file: SourceFile<'src>) -> SourceId {
        let id = SourceId(self.files.len() as u32);

        self.files.push(file);

        id
    }

    pub fn get_file(&self, source_id: SourceId) -> &SourceFile<'src> {
        &self.files[source_id.0 as usize]
    }

    pub fn get_content(&self, position: Position) -> Result<&str, SourceError> {
        self.get_file(position.source_id).get_str(position.span)
    }

    pub fn set_utf8_validated(&mut self, source_id: SourceId) {
        if let Some(code) = self.files.get_mut(source_id.0 as usize) {
            code.set_utf8_validated(true);
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = SourceId> {
        (0..self.files.len() as u32).map(SourceId)
    }

    pub fn iter(&self) -> impl Iterator<Item = (SourceId, &SourceFile<'src>)> {
        self.files
            .iter()
            .enumerate()
            .map(|(index, file)| (SourceId(index as u32), file))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SourceId(u32);

impl SourceId {
    pub const MAIN: Self = SourceId(0);

    pub fn index(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug)]
pub struct SourceFile<'src> {
    code: SourceCode<'src>,
    utf8_validated: bool,
}

impl<'src> SourceFile<'src> {
    pub fn file(path: PathBuf, content: Vec<u8>) -> Self {
        SourceFile {
            code: SourceCode::File { path, content },
            utf8_validated: false,
        }
    }

    pub fn unvalidated(name: &'src str, content: &'src [u8]) -> Self {
        SourceFile {
            code: SourceCode::Borrowed { name, content },
            utf8_validated: false,
        }
    }

    pub fn unvalidated_owned(name: &'src str, content: Vec<u8>) -> Self {
        SourceFile {
            code: SourceCode::Owned { name, content },
            utf8_validated: false,
        }
    }

    pub const fn validated(name: &'src str, content: &'src str) -> Self {
        SourceFile {
            code: SourceCode::Borrowed {
                name,
                content: content.as_bytes(),
            },
            utf8_validated: true,
        }
    }

    pub fn validated_owned(name: &'src str, content: String) -> Self {
        SourceFile {
            code: SourceCode::Owned {
                name,
                content: content.into_bytes(),
            },
            utf8_validated: true,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match &self.code {
            SourceCode::File { path, .. } => Some(path),
            _ => None,
        }
    }

    pub fn file_name(&self) -> &str {
        match &self.code {
            SourceCode::Borrowed { name, .. } | SourceCode::Owned { name, .. } => name,
            SourceCode::File { path, .. } => path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("<invalid file name>"),
        }
    }

    pub fn path_or_name(&self) -> Cow<'_, str> {
        match &self.code {
            SourceCode::Borrowed { name, .. } | SourceCode::Owned { name, .. } => {
                Cow::Borrowed(name)
            }
            SourceCode::File { path, .. } => path.to_string_lossy(),
        }
    }

    pub fn utf8_validated(&self) -> bool {
        self.utf8_validated
    }

    pub fn set_utf8_validated(&mut self, validated: bool) {
        self.utf8_validated = validated;
    }

    pub fn get_bytes(&self, span: Span) -> Result<&[u8], SourceError> {
        let full_source = self.content_as_bytes();
        let range = span.as_usize_range();

        full_source
            .get(range)
            .ok_or(SourceError::FileContentOutOfBounds {
                span,
                length: full_source.len(),
            })
    }

    pub fn get_str(&self, span: Span) -> Result<&str, SourceError> {
        let full_source = self.content_as_str();

        full_source
            .get(span.as_usize_range())
            .ok_or(SourceError::FileContentOutOfBounds {
                span,
                length: full_source.len(),
            })
    }

    pub fn content_as_bytes(&self) -> &[u8] {
        match &self.code {
            SourceCode::Borrowed { content, .. } => content,
            SourceCode::File { content, .. } | SourceCode::Owned { content, .. } => content,
        }
    }

    pub fn content_as_str(&self) -> &str {
        fn handle_utf8_validation<'a>(path_or_name: &str, source_bytes: &'a [u8]) -> &'a str {
            warn!(
                "Source file {path_or_name} is being accessed before UTF-8 validation. Doing \
                immediate validation now. All files should be validated by the lexer before being \
                accessed to avoid this warning.",
            );

            let utf8_bytes = match str::from_utf8(source_bytes) {
                Ok(str) => return str,
                Err(error) => {
                    error!(
                        "Source file {path_or_name} contains invalid UTF-8 at byte index {}.",
                        error.valid_up_to()
                    );

                    &source_bytes[0..error.valid_up_to()]
                }
            };

            unsafe { str::from_utf8_unchecked(utf8_bytes) }
        }

        match &self.code {
            SourceCode::Borrowed { name, content } => {
                if self.utf8_validated {
                    unsafe { str::from_utf8_unchecked(content) }
                } else {
                    handle_utf8_validation(name, content)
                }
            }
            SourceCode::Owned { name, content } => {
                if self.utf8_validated {
                    unsafe { str::from_utf8_unchecked(content) }
                } else {
                    handle_utf8_validation(name, content)
                }
            }
            SourceCode::File { path, content } => {
                if self.utf8_validated {
                    unsafe { str::from_utf8_unchecked(content) }
                } else {
                    handle_utf8_validation(&path.to_string_lossy(), content)
                }
            }
        }
    }
}

impl Debug for SourceCode<'_> {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::File { path, content } => f
                .debug_struct("File")
                .field("path", path)
                .field("content", &format!("{} bytes", content.len()))
                .finish(),
            Self::Borrowed { name, content } => f
                .debug_struct("Borrowed")
                .field("name", name)
                .field("content", &format!("{} bytes", content.len()))
                .finish(),
            Self::Owned { name, content } => f
                .debug_struct("Owned")
                .field("name", name)
                .field("content", &format!("{} bytes", content.len()))
                .finish(),
        }
    }
}

#[derive(Clone)]
enum SourceCode<'src> {
    File {
        path: PathBuf,
        content: Vec<u8>,
    },
    Borrowed {
        name: &'src str,
        content: &'src [u8],
    },
    Owned {
        name: &'src str,
        content: Vec<u8>,
    },
}

/// Represents a slice of a file's content.
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Position {
    pub source_id: SourceId,
    pub span: Span,
}

impl Position {
    pub fn new(source_id: SourceId, span: Span) -> Self {
        Self { source_id, span }
    }

    pub fn shrink(self, offset: u32) -> Position {
        Position {
            source_id: self.source_id,
            span: self.span.shrink(offset),
        }
    }
}

/// Half-open range of byte indices in a source file.
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Span(u32, u32);

impl Span {
    pub fn new(start: u32, end: u32) -> Self {
        let start = start.into_span_index();
        let end = end.into_span_index();

        debug_assert!(start <= end);

        Self(start, end)
    }

    pub fn empty() -> Self {
        Self(0, 0)
    }

    pub fn as_usize_range(&self) -> Range<usize> {
        (self.0 as usize)..(self.1 as usize)
    }

    pub fn start(&self) -> u32 {
        self.0
    }

    pub fn end(&self) -> u32 {
        self.1
    }

    pub fn length(&self) -> u32 {
        self.1 - self.0
    }

    pub fn shrink(self, offset: u32) -> Span {
        let new_start = self.0.saturating_add(offset);
        let new_end = self.1.saturating_sub(offset).max(new_start);

        Span(new_start, new_end)
    }
}

impl Display for Span {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "{}..{}", self.0, self.1)
    }
}

pub trait IntoSpanIndex {
    fn into_span_index(self) -> u32;
}

impl IntoSpanIndex for u32 {
    fn into_span_index(self) -> u32 {
        self
    }
}

impl IntoSpanIndex for usize {
    fn into_span_index(self) -> u32 {
        self as u32
    }
}

#[derive(Clone, Debug)]
pub enum SourceError {
    // User errors
    CannotOpen { io_error: io::ErrorKind },
    ExpectedFilePath { found: String },

    // Internal errors
    FileContentOutOfBounds { span: Span, length: usize },
}
