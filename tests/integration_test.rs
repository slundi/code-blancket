//! Runs the binary on one report of each format.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{env, fs};

use code_blancket::{Counter, Format};

/// Runs the binary in `tests/fixtures`, which has its own `code-blancket.toml`.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_code-blancket"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(args: &[&str]) -> String {
    let output = run(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

const ALL: [&str; 4] = ["web.info", "cobertura.xml", "jacoco.xml", "slipcover.json"];

#[test]
fn test_merge_mixed_formats_unifies_paths() {
    let merged = stdout(&[&["merge"], ALL.as_slice()].concat());
    let report = Format::Lcov.parse(&merged).unwrap();

    let paths: Vec<_> = report.files.keys().map(String::as_str).collect();
    assert_eq!(
        paths,
        ["app/util.py", "java/src/com/acme/Foo.java", "web/main.js"]
    );

    // Cobertura covers line 2 and Slipcover line 3; line 4 is missed by both.
    let util = report.files["app/util.py"].summary();
    assert_eq!(
        util.lines,
        Counter {
            covered: 3,
            total: 4
        }
    );
}

#[test]
fn test_merge_ignores_wrong_lcov_totals() {
    let merged = stdout(&["merge", "web.info"]);
    assert!(merged.contains("LF:3\nLH:2\n"), "{merged}");
}

#[test]
fn test_convert_keeps_totals() {
    let output = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("converted.xml");
    let output = output.to_str().unwrap();
    for input in ALL {
        stdout(&["convert", "--to", "cobertura", "--output", output, input]);
        assert!(fs::read_to_string(output).unwrap().starts_with("<?xml"));
        assert_eq!(
            stdout(&["summary", output]),
            stdout(&["summary", input]),
            "{input}"
        );
    }
}

#[test]
fn test_invalid_report_fails_with_its_name() {
    let output = run(&["merge", "web.info", "code-blancket.toml"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(
        message.starts_with("error: code-blancket.toml: "),
        "{message}"
    );
}

/// Paths of the files left after merging all the fixtures.
fn merged_paths(options: &[&str]) -> Vec<String> {
    let merged = stdout(&[&["merge"], options, ALL.as_slice()].concat());
    let report = Format::Lcov.parse(&merged).unwrap();
    report.files.into_keys().collect()
}

#[test]
fn test_include_and_exclude_match_rewritten_paths() {
    // The JaCoCo report only knows `com/acme`.
    assert_eq!(
        merged_paths(&["--include", "java/src"]),
        ["java/src/com/acme/Foo.java"]
    );
    assert_eq!(
        merged_paths(&["-x", "**/*.java", "-x", "web"]),
        ["app/util.py"]
    );
    assert_eq!(
        merged_paths(&["-i", "app", "-i", "web", "-x", "app"]),
        ["web/main.js"]
    );
}

#[test]
fn test_options_are_added_to_configured_patterns() {
    let config = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("files.toml");
    fs::write(
        &config,
        "[paths]\nstrip = ['/app', 'C:\\ci\\project']\n[files]\nexclude = ['web']\n",
    )
    .unwrap();
    let config = config.to_str().unwrap();
    assert_eq!(
        merged_paths(&["--config", config, "--exclude", "com"]),
        ["app/util.py"]
    );
}

#[test]
fn test_excluding_everything_warns() {
    let output = run(&["summary", "--include", "typo", "web.info"]);
    assert!(output.status.success());
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.starts_with("warning: "), "{message}");
}

#[test]
fn test_empty_pattern_is_rejected() {
    assert!(
        !run(&["summary", "--exclude", "", "web.info"])
            .status
            .success()
    );
}

#[test]
fn test_summary_lists_each_file() {
    let args = |to| [&["summary", "--to", to], ALL.as_slice()].concat();
    let text = stdout(&[&["summary"], ALL.as_slice()].concat());
    assert_eq!(text, stdout(&args("text")));
    for path in ["app/util.py", "java/src/com/acme/Foo.java", "web/main.js"] {
        for output in [&text, &stdout(&args("markdown")), &stdout(&args("json"))] {
            assert!(output.contains(path), "{output}");
        }
    }
}

#[test]
fn test_summary_writes_output_file() {
    let output = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("summary.md");
    let output = output.to_str().unwrap();
    let args = ["summary", "-t", "markdown", "web.info"];
    assert_eq!(stdout(&[&args[..], &["-o", output]].concat()), "");
    assert_eq!(fs::read_to_string(output).unwrap(), stdout(&args));
}

#[test]
fn test_go_profile_is_detected_and_stripped_of_its_module() {
    let config = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("go.toml");
    fs::write(&config, "[paths]\nstrip = ['example.com/app']\n").unwrap();
    let merged = stdout(&["merge", "-c", config.to_str().unwrap(), "cover.out"]);
    let report = Format::Lcov.parse(&merged).unwrap();
    // Lines 5 and 6 are the body of an `if` that was not executed.
    assert_eq!(
        report.files["calc/calc.go"].summary().lines,
        Counter {
            covered: 3,
            total: 5
        }
    );
}
