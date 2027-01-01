# code-blancket

[![CI](https://ci.codeberg.org/api/badges/slundi/code-blancket/status.svg)](https://ci.codeberg.org/slundi/code-blancket)

<!-- [![crates.io](https://img.shields.io/crates/v/code-blancket.svg)](https://crates.io/crates/code-blancket) -->
<!-- [![docs.rs](https://docs.rs/code-blancket/badge.svg)](https://docs.rs/code-blancket) -->

[![License](https://img.shields.io/badge/license-Apache--2.0%20OR%20MIT-blue.svg)](#license)

Merge and convert code coverage reports (LCOV, Cobertura, JaCoCo, Slipcover, Go).

## Table of Contents

- [Features](#features)
- [Supported languages](#supported-languages)
- [Installation](#installation)
- [Usage](#usage)
- [Contributing](#contributing)
- [Roadmap](#roadmap)
- [License](#license)

## Features

- Reads LCOV, Cobertura, JaCoCo and Slipcover reports, the JSON of coverage.py and Go cover profiles,
  detecting the format
- Writes LCOV and Cobertura
- Merges reports of different formats and languages into one
- Normalizes paths, so that a file has the same name whatever the tool or the machine
- Includes or excludes files with glob patterns
- Prints the totals of each file as text, Markdown or JSON
- Computes totals from the detailed records instead of trusting the ones in the reports

## Supported languages

Any tool that writes one of the formats above works. For instance:

| Language               | Tool                  | Report                                             |
| ---------------------- | --------------------- | -------------------------------------------------- |
| C, C++                 | gcovr                 | `gcovr --cobertura cobertura.xml`                  |
| C, C++, Swift          | LLVM                  | `llvm-cov export -format=lcov`                     |
| C# and other .NET      | Coverlet              | Cobertura or LCOV output format                    |
| Dart, Flutter          | Flutter               | `flutter test --coverage`                          |
| Go                     | go                    | `go test -coverprofile=cover.out ./...`            |
| Java, Kotlin           | JaCoCo, Kover         | XML report                                         |
| JavaScript, TypeScript | Jest, Vitest, nyc, c8 | `lcov` or `cobertura` reporter                     |
| PHP                    | PHPUnit               | `phpunit --coverage-cobertura cobertura.xml`       |
| Python                 | coverage.py           | `coverage lcov`, `coverage xml` or `coverage json` |
| Python                 | Slipcover             | `slipcover --json --out slipcover.json`            |
| Ruby                   | SimpleCov             | LCOV or Cobertura, with a formatter gem            |
| Rust                   | cargo-llvm-cov        | `cargo llvm-cov --lcov --output-path lcov.info`    |

Clover is not supported yet: with PHPUnit, use Cobertura instead.

## Installation

### Pre-built binaries

Download the latest binary for your platform from the
[releases page](https://codeberg.org/slundi/code-blancket/releases).

### From crates.io

```sh
cargo install code-blancket
```

### With Nix

```sh
nix run codeberg:slundi/code-blancket
```

Or add it permanently to your NixOS configuration or home-manager:

```nix
inputs.code-blancket.url = "git+https://codeberg.org/slundi/code-blancket.git";
```

### From source

```sh
git clone https://codeberg.org/slundi/code-blancket.git
cd code-blancket
cargo install --path .
```

## Usage

```sh
# Merge reports into one LCOV file
code-blancket merge -o merged.info lcov.info target/site/jacoco/jacoco.xml slipcover.json

# Convert a report
code-blancket convert --to cobertura -o cobertura.xml lcov.info

# Print the totals of each file, as text or as a Markdown table
code-blancket summary lcov.info
code-blancket summary --to markdown -o coverage.md lcov.info

# Leave some files out
code-blancket merge --exclude vendor --exclude '**/*_test.py' -o merged.info lcov.info
```

See [docs/CLI.md](docs/CLI.md) for the options, the configuration file and the limits of each format.

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) for
guidelines on submitting issues, feature requests, and merge requests.

To get started locally:

```sh
nix develop        # enter the dev shell (all tools included)
just ci-all        # run the full pipeline before opening a MR
```

No Nix? You need Rust (via [rustup](https://rustup.rs/)) and the tools listed
in `flake.nix`, then `just ci-all` works the same way.

## Roadmap

See [docs/Roadmap.md](docs/Roadmap.md).

## License

Licensed under either of:

- [Apache License, Version 2.0](LICENSE-Apache-2.0)
- [MIT License](LICENSE-MIT)

at your option.
