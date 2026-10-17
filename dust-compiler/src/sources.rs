use std::{
    borrow::Cow,
    fmt::{self, Debug, Display, Formatter},
    fs::File,
    io::{self, Read},
    ops::Range,
    path::{Path, PathBuf},
};

use annotate_snippets::{Group, Level, Renderer};
use serde::{Deserialize, Serialize};
use tracing::{error, warn};

use crate::error::DustError;

#[derive(Debug, Clone)]
pub struct Sources<'src> {
    program_name: String,
    code: Vec<Source<'src>>,
}

impl<'src> Sources<'src> {
    pub fn new(program_name: String) -> Self {
        Self {
            program_name,
            code: Vec::new(),
        }
    }

    pub fn with_capacity(program_name: String, capacity: usize) -> Self {
        Self {
            program_name,
            code: Vec::with_capacity(capacity),
        }
    }

    pub fn into_program_name(self) -> String {
        self.program_name
    }

    pub fn program_name(&self) -> &String {
        &self.program_name
    }

    pub fn file_count(&self) -> usize {
        self.code.len()
    }

    pub fn code(&self) -> &[Source<'src>] {
        &self.code
    }

    pub fn add_code(&mut self, file: Source<'src>) -> SourceId {
        let id = SourceId(self.code.len() as u32);

        self.code.push(file);

        id
    }

    pub fn get_code(&self, source_id: SourceId) -> &Source<'src> {
        &self.code[source_id.0 as usize]
    }

    pub fn get_content(&self, position: Position) -> Result<&str, SourceError> {
        self.get_code(position.source_id).get_str(position.span)
    }

    pub fn set_utf8_validated(&mut self, source_id: SourceId) {
        if let Some(code) = self.code.get_mut(source_id.0 as usize) {
            code.set_utf8_validated(true);
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = SourceId> {
        (0..self.code.len() as u32).map(SourceId)
    }

    pub fn iter(&self) -> impl Iterator<Item = (SourceId, &Source<'src>)> {
        self.code
            .iter()
            .enumerate()
            .map(|(index, file)| (SourceId(index as u32), file))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (SourceId, &mut Source<'src>)> {
        self.code
            .iter_mut()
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
pub struct Source<'src> {
    inner: SourceInner<'src>,
    utf8_validated: bool,
}

impl<'src> Source<'src> {
    pub fn file<P: AsRef<Path>>(path: P) -> Result<Self, SourceError> {
        let path = path
            .as_ref()
            .canonicalize()
            .map_err(|error| SourceError::CannotOpen {
                io_error: error.kind(),
            })?;
        let metadata = path.metadata().map_err(|error| SourceError::CannotOpen {
            io_error: error.kind(),
        })?;

        if !metadata.is_file() {
            return Err(SourceError::ExpectedFilePath {
                found: path.display().to_string(),
            });
        }

        let mut content = Vec::with_capacity(metadata.len() as usize);

        File::options()
            .read(true)
            .open(&path)
            .map_err(|error| SourceError::CannotOpen {
                io_error: error.kind(),
            })?
            .read_to_end(&mut content)
            .map_err(|error| SourceError::CannotOpen {
                io_error: error.kind(),
            })?;

        Ok(Source {
            inner: SourceInner::File { path, content },
            utf8_validated: false,
        })
    }

    pub fn unvalidated(name: &'src str, content: &'src [u8]) -> Self {
        Source {
            inner: SourceInner::Borrowed { name, content },
            utf8_validated: false,
        }
    }

    pub fn unvalidated_owned(name: &'src str, content: Vec<u8>) -> Self {
        Source {
            inner: SourceInner::Owned { name, content },
            utf8_validated: false,
        }
    }

    pub const fn validated(name: &'src str, content: &'src str) -> Self {
        Source {
            inner: SourceInner::Borrowed {
                name,
                content: content.as_bytes(),
            },
            utf8_validated: true,
        }
    }

    pub fn validated_owned(name: &'src str, content: String) -> Self {
        Source {
            inner: SourceInner::Owned {
                name,
                content: content.into_bytes(),
            },
            utf8_validated: true,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match &self.inner {
            SourceInner::File { path, .. } => Some(path),
            _ => None,
        }
    }

    pub fn file_name(&self) -> &str {
        match &self.inner {
            SourceInner::Borrowed { name, .. } | SourceInner::Owned { name, .. } => name,
            SourceInner::File { path, .. } => path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("<invalid file name>"),
        }
    }

    pub fn path_or_name(&self) -> Cow<'_, str> {
        match &self.inner {
            SourceInner::Borrowed { name, .. } | SourceInner::Owned { name, .. } => {
                Cow::Borrowed(name)
            }
            SourceInner::File { path, .. } => path.to_string_lossy(),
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
        match &self.inner {
            SourceInner::Borrowed { content, .. } => content,
            SourceInner::File { content, .. } | SourceInner::Owned { content, .. } => content,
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

        match &self.inner {
            SourceInner::Borrowed { name, content } => {
                if self.utf8_validated {
                    unsafe { str::from_utf8_unchecked(content) }
                } else {
                    handle_utf8_validation(name, content)
                }
            }
            SourceInner::Owned { name, content } => {
                if self.utf8_validated {
                    unsafe { str::from_utf8_unchecked(content) }
                } else {
                    handle_utf8_validation(name, content)
                }
            }
            SourceInner::File { path, content } => {
                if self.utf8_validated {
                    unsafe { str::from_utf8_unchecked(content) }
                } else {
                    handle_utf8_validation(&path.to_string_lossy(), content)
                }
            }
        }
    }
}

impl Debug for SourceInner<'_> {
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
pub enum SourceInner<'src> {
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
    pub fn new<T: IntoSpanIndex>(start: T, end: T) -> Self {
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

#[cfg(test)]
impl IntoSpanIndex for i32 {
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

impl Display for SourceError {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let mut groups = Vec::new();

        self.add_report((), &mut groups);

        let renderer = Renderer::styled();
        let report = renderer.render(&groups);

        write!(f, "{report}")
    }
}

impl<'src> DustError<'src> for SourceError {
    type Info = ();

    fn add_report(&self, _: Self::Info, reports: &mut Vec<Group<'src>>) {
        let group = match self {
            SourceError::CannotOpen { io_error } => {
                let title = "Cannot open source file";
                let message = io_error.to_string();

                Group::with_title(Level::ERROR.primary_title(title))
                    .element(Level::ERROR.message(message))
            }
            SourceError::ExpectedFilePath { found } => {
                let title = "Expected file path".to_string();
                let message = format!("\"{found}\" exists but is not a file.");
                let help = if Path::new(found).is_dir() {
                    "You may have meant \"{found}.ds\" or \"{found}/mod.ds\"."
                } else {
                    "Please provide a path to a Dust source file."
                };

                Group::with_title(Level::ERROR.primary_title(title))
                    .element(Level::ERROR.message(message))
                    .element(Level::HELP.message(help))
            }
            SourceError::FileContentOutOfBounds { .. } => {
                self.add_internal_report(reports);

                return;
            }
        };

        reports.push(group);
    }
}
