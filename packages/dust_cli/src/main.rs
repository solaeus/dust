#![feature(duration_millis_float)]

mod cli;
mod commands;
mod error;

use std::{
    fmt,
    io::{self, Read},
    process::ExitCode,
    time::Instant,
};

use clap::Parser as CliParser;
use dust_source::{Source, SourceFile};
use tracing::{Event, Level, Subscriber, info, level_filters::LevelFilter};
use tracing_subscriber::{
    fmt::{FmtContext, FormatEvent, FormatFields, format::Writer},
    registry::LookupSpan,
};

use crate::{
    cli::{Cli, Command, InputOptions, RunCommand},
    commands::{compile::compile, init::init, parse::parse, run::run},
    error::Error,
};

fn main() -> ExitCode {
    let start_time = Instant::now();
    let Cli {
        command,
        global,
        input,
    } = Cli::parse();

    handle_logging(global.log, start_time);

    let result = match command {
        Some(Command::Run(mut command)) => {
            command = command.join(global, input);

            run(command)
        }
        None => {
            let command = RunCommand { global, input };

            run(command)
        }
        Some(Command::Parse(command)) => parse(command.join(global, input)),
        Some(Command::Compile(command)) => compile(command.join(global, input)),
        Some(Command::Init(command)) => init(command.join(global, input)),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");

            ExitCode::FAILURE
        }
    }
}

fn handle_logging(level: Option<LevelFilter>, start_time: Instant) {
    let level = level.unwrap_or(LevelFilter::OFF);

    tracing_subscriber::fmt()
        .with_env_filter(format!("none,dust={level},dust_lang={level}"))
        .event_format(LogFormatter { start_time })
        .init();

    info!("Finished parsing command arguments and initializing logger");
}

struct LogFormatter {
    start_time: Instant,
}

impl<S, N> FormatEvent<S, N> for LogFormatter
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        context: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        use colored::Colorize;

        let elapsed = self.start_time.elapsed().as_millis_f64();
        let level = event.metadata().level();
        let scopes = context.event_scope().map(|scope| scope.from_root());

        let level = match *level {
            Level::INFO => "INFO".blue().bold(),
            Level::DEBUG => "DEBUG".green().bold(),
            Level::TRACE => "TRACE".magenta().bold(),
            Level::WARN => "WARN".yellow().bold(),
            Level::ERROR => "ERROR".red().bold(),
        };
        let time = format!("{elapsed:.5}ms").dimmed();

        write!(writer, "{level:5} {time} ")?;

        if let Some(scopes) = scopes {
            for (index, span) in scopes.enumerate() {
                let span_name = span.metadata().name().bold();

                if index > 0 {
                    write!(writer, "::")?;
                }

                write!(writer, "{span_name}")?;
            }

            write!(writer, " ")?;
        }

        context.format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

fn build_source<'src>(
    InputOptions {
        eval,
        source,
        stdin,
        path,
    }: InputOptions,
) -> Result<Source<'src>, Error<'src>> {
    let mut sources = Source::new("dust_cli".to_string());

    if let Some(source) = eval {
        let program_string = format!("fn main<T>() -> T {{\n    {source}\n}}");

        sources.add_file(SourceFile::validated_owned("input.ds", program_string));
    } else if let Some(source) = source {
        sources.add_file(SourceFile::validated_owned("input.ds", source));
    } else if stdin {
        let mut buffer = Vec::new();

        io::stdin().read_to_end(&mut buffer)?;

        sources.add_file(SourceFile::unvalidated_owned("stdin.ds", buffer));
    } else if let Some(path) = path
        && path.is_file()
    {
        sources.add_file(SourceFile::file(path)?);
    }

    Ok(sources)
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }
}
