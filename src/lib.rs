//! Read, merge and convert code coverage reports.
//!
//! Every input format is parsed into the same intermediate representation, [`Report`].
//! Reports are then merged, have their paths normalized, and are written to an output format.
//! Totals are always computed from the detailed records, never copied from the input.
//!
//! # Examples
//!
//! ```
//! use code_blancket::{Format, OutputFormat};
//!
//! let mut report = Format::Lcov.parse("SF:a.rs\nDA:1,1\nDA:2,0\nend_of_record\n")?;
//! report.merge(Format::Lcov.parse("SF:a.rs\nDA:2,3\nend_of_record\n")?);
//!
//! assert_eq!(report.summary().lines.covered, 2);
//! OutputFormat::Cobertura.write(&report, &mut std::io::stdout())?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod config;
mod error;
mod filter;
mod format;
mod model;
mod path;
mod summary;

pub use config::Config;
pub use error::Error;
pub use filter::PathFilter;
pub use format::{Format, OutputFormat};
pub use model::{
    BranchCounts, BranchId, Counter, FileCoverage, Function, LineBranches, Report, Summary,
};
pub use path::{PathNormalizer, normalize};
pub use summary::SummaryFormat;
