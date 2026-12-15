pub mod emitter;
mod message;

use std::{
    fmt::Debug,
    io::{self},
};

use annotate_snippets::{Level, Renderer, renderer::DecorStyle};
use dust_source::Position;

use crate::{
    context::{Context, types::TypeId},
    diagnostic::{emitter::DiagnosticFormat, message::DiagnosticMessage},
};

#[derive(Debug, Clone, Copy)]
pub enum Diagnostic {
    CannotOpenFile {
        io_error: io::ErrorKind,
    },
    TypeConflict {
        expected: TypeId,
        expected_position: Position,
        found: TypeId,
        found_position: Position,
    },
}

impl Diagnostic {
    fn create_message(&self, context: &Context) -> DiagnosticMessage {
        match self {
            Diagnostic::CannotOpenFile { io_error } => {
                DiagnosticMessage::new(Level::ERROR, "Cannot open file")
            }
            Diagnostic::TypeConflict {
                expected,
                expected_position,
                found,
                found_position,
            } => DiagnosticMessage::new(Level::ERROR, "Type conflict"),
        }
    }

    fn render(&self, context: &Context, format: &DiagnosticFormat) -> String {
        let report = self.create_message(context).into_inner();

        match format {
            DiagnosticFormat::Debug => format!("{report:?}"),
            DiagnosticFormat::HumanReadable {
                plain,
                terminal_width,
                unicode,
            } => {
                let renderer = if *plain {
                    Renderer::plain()
                } else {
                    Renderer::styled()
                };
                let decor_style = if *unicode {
                    DecorStyle::Unicode
                } else {
                    DecorStyle::Ascii
                };

                renderer
                    .term_width(*terminal_width)
                    .decor_style(decor_style)
                    .render(&[report])
            }
        }
    }
}
