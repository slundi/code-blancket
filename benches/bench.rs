//! Benchmarks of the main steps on a large generated report.

use std::fmt::Write;
use std::hint::black_box;

use code_blancket::{Format, OutputFormat};
use criterion::{Criterion, criterion_group, criterion_main};

/// Generates a tracefile of 200 files of 500 lines.
fn tracefile() -> String {
    let mut out = String::new();
    for file in 0..200 {
        writeln!(out, "SF:/ci/project/src/module_{file}.rs").unwrap();
        for line in 1..=500 {
            writeln!(out, "DA:{line},{}", line % 3).unwrap();
        }
        writeln!(out, "end_of_record").unwrap();
    }
    out
}

fn benchmarks(c: &mut Criterion) {
    let input = tracefile();
    let report = Format::Lcov.parse(&input).unwrap();

    c.bench_function("parse lcov", |b| {
        b.iter(|| Format::Lcov.parse(black_box(&input)))
    });
    c.bench_function("merge", |b| {
        b.iter_batched(
            || (report.clone(), report.clone()),
            |(mut a, b)| {
                a.merge(b);
                a
            },
            criterion::BatchSize::LargeInput,
        );
    });
    c.bench_function("write cobertura", |b| {
        b.iter(|| {
            let mut out = Vec::new();
            OutputFormat::Cobertura
                .write(black_box(&report), &mut out)
                .map(|()| out)
        });
    });
}

criterion_group!(benches, benchmarks);
criterion_main!(benches);
