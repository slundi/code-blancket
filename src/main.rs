//! Command line interface.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use bpaf::{OptionParser, Parser, construct, long, positional};
use code_blancket::{Config, Counter, Format, OutputFormat, Report, Summary, normalize};

const CONFIG_FILE: &str = "code-blancket.toml";

struct Input {
    config: Option<PathBuf>,
    from: Option<Format>,
    include: Vec<String>,
    exclude: Vec<String>,
    files: Vec<PathBuf>,
}

enum Command {
    Merge {
        to: OutputFormat,
        output: Option<PathBuf>,
        input: Input,
    },
    Summary {
        input: Input,
    },
}

fn pattern(name: &'static str, short: char, help: &'static str) -> impl Parser<Vec<String>> {
    long(name)
        .short(short)
        .help(help)
        .argument::<String>("GLOB")
        .guard(
            |pattern| !normalize(pattern).is_empty(),
            "a pattern must name a file or a directory",
        )
        .many()
}

fn input() -> impl Parser<Input> {
    let config = long("config")
        .short('c')
        .help("Configuration file [default: code-blancket.toml if it exists]")
        .argument::<PathBuf>("FILE")
        .optional();
    let from = long("from")
        .short('f')
        .help("Format of the inputs: lcov, cobertura, jacoco or slipcover [default: detected]")
        .argument::<Format>("FORMAT")
        .optional();
    let include = pattern(
        "include",
        'i',
        "Keep only the files that match; can be repeated",
    );
    let exclude = pattern("exclude", 'x', "Drop the files that match; can be repeated");
    let files = positional::<PathBuf>("REPORT")
        .help("Coverage reports")
        .some("at least one report is required");
    construct!(Input {
        config,
        from,
        include,
        exclude,
        files
    })
}

fn options() -> OptionParser<Command> {
    let to = long("to")
        .short('t')
        .help("Format of the output: lcov or cobertura [default: lcov]")
        .argument::<OutputFormat>("FORMAT")
        .fallback(OutputFormat::Lcov);
    let output = long("output")
        .short('o')
        .help("Output file [default: standard output]")
        .argument::<PathBuf>("FILE")
        .optional();
    let input_ = input();
    let merge = construct!(Command::Merge { to, output, input(input_) })
        .to_options()
        .descr("Merge reports of any format into one; with a single report, convert it")
        .command("merge")
        .long("convert");

    let input_ = input();
    let summary = construct!(Command::Summary { input(input_) })
        .to_options()
        .descr("Print the totals of the merged reports")
        .command("summary");

    construct!([merge, summary])
        .to_options()
        .version(env!("CARGO_PKG_VERSION"))
        .descr("Merge and convert code coverage reports")
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn load_config(path: Option<&Path>) -> Result<Config, String> {
    let default = Path::new(CONFIG_FILE);
    let path = match path {
        Some(path) => path,
        None if default.exists() => default,
        None => return Ok(Config::default()),
    };
    let content = String::from_utf8(read(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    Config::parse(&content).map_err(|e| format!("{}: {e}", path.display()))
}

fn load(input: &Input) -> Result<Report, String> {
    let Config {
        mut paths,
        files: mut filter,
    } = load_config(input.config.as_deref())?;
    for pattern in &input.include {
        filter.include(pattern);
    }
    for pattern in &input.exclude {
        filter.exclude(pattern);
    }
    let root = env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    paths.strip(&root.to_string_lossy());

    let mut report = Report::default();
    for file in &input.files {
        let parsed = Format::parse_bytes(&read(file)?, input.from)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        report.merge(parsed.map_paths(|path| paths.apply(path)));
    }

    let was_empty = report.files.is_empty();
    report.files.retain(|path, _| filter.keeps(path));
    if report.files.is_empty() && !was_empty {
        eprintln!("warning: every file is excluded, check the include and exclude patterns");
    }
    Ok(report)
}

fn format_summary(summary: &Summary) -> String {
    let line = |name: &str, counter: Counter| {
        let percent = counter
            .ratio()
            .map_or_else(|| "-".to_owned(), |r| format!("{:.2}%", r * 100.0));
        format!(
            "{name:<10}{percent:>8} ({}/{})\n",
            counter.covered, counter.total
        )
    };
    line("lines", summary.lines)
        + &line("functions", summary.functions)
        + &line("branches", summary.branches)
}

fn run(command: Command) -> Result<(), String> {
    let (content, output) = match command {
        Command::Merge { to, output, input } => {
            let mut content = Vec::new();
            to.write(&load(&input)?, &mut content)
                .map_err(|e| e.to_string())?;
            (content, output)
        }
        Command::Summary { input } => (format_summary(&load(&input)?.summary()).into_bytes(), None),
    };
    match output {
        Some(path) => fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display())),
        None => io::stdout()
            .write_all(&content)
            .map_err(|e| format!("standard output: {e}")),
    }
}

fn main() -> ExitCode {
    match run(options().run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_options_are_consistent() {
        options().check_invariants(true);
    }
}
