//! Merges the reports given as arguments and prints the result as LCOV.
//!
//! Run with: `cargo run --example basic -- tests/fixtures/web.info tests/fixtures/jacoco.xml`

use std::error::Error;
use std::{env, fs, io};

use code_blancket::{Format, OutputFormat, Report};

fn main() -> Result<(), Box<dyn Error>> {
    let mut report = Report::default();
    for path in env::args_os().skip(1) {
        report.merge(Format::parse_bytes(&fs::read(path)?, None)?);
    }
    OutputFormat::Lcov.write(&report, &mut io::stdout().lock())?;
    Ok(())
}
