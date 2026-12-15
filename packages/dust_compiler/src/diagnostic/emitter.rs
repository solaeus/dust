use std::io::{Write, stdout};

use crate::{context::Context, diagnostic::Diagnostic};

pub enum DiagnosticEmitter {
    Stdout(DiagnosticFormat),
    Stderr(DiagnosticFormat),
    Vec(Vec<Diagnostic>),
}

impl DiagnosticEmitter {
    pub fn emit(&mut self, diagnostic: Diagnostic, context: &Context) {
        match self {
            DiagnosticEmitter::Stdout(format) => {
                let mut stdout = stdout();
                let output = diagnostic.render(context, format);
                let _ = stdout.write_all(output.as_bytes());
            }
            DiagnosticEmitter::Stderr(format) => {
                let mut stderr = std::io::stderr();
                let output = diagnostic.render(context, format);
                let _ = stderr.write_all(output.as_bytes());
            }
            DiagnosticEmitter::Vec(diagnostics) => {
                diagnostics.push(diagnostic);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DiagnosticFormat {
    Debug,
    HumanReadable {
        plain: bool,
        terminal_width: usize,
        unicode: bool,
    },
}
