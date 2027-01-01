# Roadmap

## 1 Project setup

- [x] Change project name in `README.md`, `Cargo.toml`, `justfile`, `Dockerfile`, `.github/workflows/release.yaml`
- [x] Choose licence in `Cargo.toml` and keep the matching `LICENSE-*` at the root
- [x] Update `deny.toml` — adjust the `[licenses] allow` list to match your dependencies
- [x] Update `SECURITY.md` — fill in contact email / reporting instructions
- [x] Update `Cargo.toml` repository URL
- [ ] Set repository description and topics on Codeberg
- [x] Add 5 keywords and up to 5 categories in `Cargo.toml`
- [ ] Set contributing rules in `CONTRIBUTING.md`
- [x] Select and add crates to `[dependencies]`
- [x] Write `AGENT.md` / `CLAUDE.md` to match the project vision
- [ ] Enable Renovate Bot on Codeberg for automated dependency updates (`renovate.json` is ready)

## 2 CLI

- [x] `merge` / `convert` and `summary` commands
- [x] Configuration file: strip and remap paths
- [x] Include / exclude files
- [x] Totals of each file in `summary`, as text, Markdown or JSON
- [ ] Several outputs in one run, such as `-o lcov=merged.info -o markdown=coverage.md`: only if
      parsing the reports several times is too slow, or with an HTML output

## 3 Library

- [x] Intermediate representation and merge
- [x] Path normalization
- [x] Read LCOV, Cobertura, JaCoCo, Slipcover, Go cover profiles
- [ ] Read Clover XML (older PHPUnit, OpenClover): same root element as Cobertura, so detect it with care
- [x] Write LCOV, Cobertura
- [ ] Find the source directory of JaCoCo packages without a `remap` rule
- [ ] Read `.coverage` with rusqlite: needs the sources to be parsed to find the missed lines

## 4 Benchmarks

- [x] Replace placeholder in `benches/bench.rs` with real benchmarks
- [ ] Run with `cargo bench`

## 5 Examples

- [x] Replace placeholder in `examples/basic.rs` with a real usage example
- [x] Run with `cargo run --example basic`
