# Agent Context: code-blancket

## Project Identity

**code-blancket** is a cross-platform CLI tool written in Rust that merges and converts code
coverage reports (LCOV, Cobertura, JaCoCo, Slipcover, Go).

- **Primary target**: Linux (x86_64, aarch64); Windows and macOS supported via CI
- **Type**: CLI + library
- **Crates.io**: not published yet (`publish = false`)

---

## Project Structure

```
.
├── src/
│   ├── main.rs          # Binary entry point — keep thin, delegate to lib
│   ├── lib.rs           # Library root — public API surface
│   └── ...              # Add modules here (see Code Organisation below)
├── tests/               # Integration tests (black-box, use the public API)
├── benches/             # Criterion benchmarks
├── examples/            # Runnable usage examples (`cargo run --example <name>`)
├── docs/                # Project documentation (Roadmap.md, CLI.md, Nix.md)
├── .cargo/config.toml   # Cargo aliases
├── .forgejo/            # Issue/PR templates for Codeberg
├── .github/workflows/   # Forgejo Actions: CI (rust.yaml), audit; manual macOS release (release.yaml)
├── .woodpecker.yml      # Woodpecker CI (mirrors Forgejo Actions CI jobs)
├── Cargo.toml           # Package manifest — dependencies, profiles, metadata
├── deny.toml            # cargo-deny: licence, advisory, and ban rules
├── cliff.toml           # git-cliff: changelog generation from conventional commits
├── bacon.toml           # bacon: background check/clippy/test jobs
├── justfile             # Task runner — always use `just <recipe>` over raw cargo
├── release.just         # Release recipes imported by the justfile (same file in every project)
├── flake.nix            # Nix devShell (all tools) + packages.default (nix build/run)
└── shell.nix            # Thin shim delegating to flake.nix (for nix-shell users)
```

---

## Available Commands

Always use `just` recipes rather than raw `cargo` commands.

### Daily development

| Command           | Description                                                |
| ----------------- | ---------------------------------------------------------- |
| `just build`      | Debug build                                                |
| `just run [ARGS]` | Run the binary                                             |
| `just test`       | Run tests with cargo-nextest                               |
| `just lint`       | `cargo clippy --all-targets --all-features -- -D warnings` |
| `just fmt`        | `cargo fmt --all`                                          |
| `just watch`      | Rebuild on file changes                                    |

### Quality

| Command               | Description                                                    |
| --------------------- | -------------------------------------------------------------- |
| `just ci`             | Quick pipeline: fmt + lint + test                              |
| `just ci-all`         | Full pipeline: fmt + lint + test + health-check + scan-secrets |
| `just ci-local`       | Full pipeline via `nix develop` (no prior shell entry needed)  |
| `just health-check`   | `cargo deny check` + `cargo machete`                           |
| `just outdated`       | List direct dependencies with newer releases (never fails)     |
| `just coverage-check` | Run llvm-cov and fail if line coverage < 80%                   |
| `just scan-secrets`   | gitleaks secret scan                                           |

### Dependency audit

Recipes enter the audit shell (`nix develop .#audit`) on their own.

| Command            | Description                                                                     |
| ------------------ | ------------------------------------------------------------------------------- |
| `just audit-lock`  | `osv-scanner` over every lockfile in the tree (runs in CI on push/PR)           |
| `just audit-flake` | `flake-checker`: fail if nixpkgs in `flake.lock` is outdated / unsupported      |
| `just audit-nix`   | `vulnxscan` over the package's Nix closure; report only, CSV in `target/audit/` |
| `just audit`       | All three, then fails if any failed (slow; scheduled in CI)                     |

### Release

Recipes that cross-compile enter the release shell (`nix develop .#release`) on their own.

| Command                           | Description                                                        |
| --------------------------------- | ------------------------------------------------------------------ |
| `just changelog`                  | Regenerate `CHANGELOG.md` from conventional commits                |
| `just changelog-unreleased`       | Preview unreleased entries                                         |
| `just build-release`              | Native release binary                                              |
| `just build-release-cross TARGET` | Cross-compile via `cargo zigbuild`                                 |
| `just package-all v1.2.3`         | Build all release targets + .debs into `dist/` with SHA256SUMS     |
| `just release v1.2.3`             | Build, tag, publish to Codeberg + GitHub, push image to Docker Hub |
| `just tag v1.2.3`                 | Tag HEAD and push to every release remote (no build)               |

---

## Technical Standards

### Language and edition

- Rust edition **2024** (requires ≥ 1.85)
- Stable toolchain only — no nightly features

### Safety

- **No `unsafe` code** without explicit written justification in a comment
- **No `unwrap()` or `expect()`** in library code — propagate errors with `?`
- `unwrap()` is acceptable only in tests and in `main()` for unrecoverable setup errors

### Error handling

- Library errors are variants of `Error` (`src/error.rs`), derived with `thiserror`
- The binary turns them into messages prefixed with the file name
- Always use `?` to propagate; never silently discard errors with `let _ =`

### Dependencies

- Add with `cargo add <crate>` — do not edit `Cargo.toml` manually for deps
- Check licence compatibility against `deny.toml` before adding; update `[licenses] allow` if needed
- Prefer crates with: recent activity, `no_std` support where relevant, minimal transitive deps
- **Ask before adding** any new dependency — prefer solving with `std` first

### Performance

- Avoid unnecessary allocations in hot paths
- Prefer iterators over index loops
- Profile before optimising — do not guess

---

## Code Organisation

### File size

- If a file exceeds **~500 lines**, split it:
  - Move related functions into a new `mod` (e.g. `src/parser.rs` or `src/parser/mod.rs`)
  - If tests make up > 70% of the file, move them to `tests/<module>_test.rs`

### Module structure

```
src/
├── lib.rs           # re-exports only; no logic here
├── main.rs          # command line (bpaf)
├── config.rs        # code-blancket.toml (toml-span)
├── error.rs         # error type (thiserror)
├── filter.rs        # selection of files by glob patterns
├── model.rs         # intermediate representation: Report, FileCoverage, merge, totals
├── path.rs          # path normalization
├── summary.rs       # SummaryFormat: totals as text, Markdown or JSON
└── format/
    ├── mod.rs       # Format / OutputFormat: detection and dispatch
    ├── xml.rs       # helpers shared by the XML formats (quick-xml)
    └── *.rs         # one module per format: parse() and, if supported, write()
```

To add a format: create its module, then extend `Format` (and `OutputFormat`) in `format/mod.rs`.

### Tests

- **Unit tests**: `#[cfg(test)]` module at the bottom of the file they test
- **Integration tests**: `tests/<name>.rs` — test the public API only, no `use crate::internal`
- **Benchmarks**: `benches/bench.rs` using criterion
- Every public function should have at least one unit test
- Test names: `test_<what>_<expected_outcome>` (e.g. `test_parse_empty_input_returns_error`)

### Documentation

- Every public item (`pub fn`, `pub struct`, etc.) must have a `///` doc comment
- Include an `# Examples` section for non-trivial public functions
- At the top of each file, add a one-line `//!` module doc describing its purpose

---

## Development Workflow

After every change:

1. **Write or update tests** for any new or modified behaviour
2. **Format and lint**: `just fmt && just lint` — fix all warnings before proceeding
3. **Run tests**: `just test`
4. **Full pipeline** (before opening a MR): `just ci-all`
5. **Suggest a commit message** following [Conventional Commits](https://www.conventionalcommits.org/):
   - `feat(scope): add X` — new feature
   - `fix(scope): correct Y` — bug fix
   - `refactor(scope): simplify Z` — no behaviour change
   - `test(scope): add tests for W` — tests only
   - `docs(scope): update readme` — documentation only
   - `chore(scope): bump deps` — maintenance
6. **Update `docs/Roadmap.md`**: mark completed items with `[x]`

---

## Do Not

- **Do not** add dependencies without being asked
- **Do not** use `unsafe`
- **Do not** commit directly — suggest commit messages; the human commits
- **Do not** modify CI configuration (`.woodpecker.yml`, `.github/workflows/`) unless explicitly asked
- **Do not** modify `flake.nix` or `Cargo.toml` profiles without being asked
- **Do not** create files outside the established structure without asking
- **Do not** remove or alter existing tests — add new ones instead
- **Do not** use `eprintln!` or `println!` for logging in library code — use the `log` crate facade
- **Do not** leave `TODO` or `FIXME` comments in committed code — resolve them or open an issue

---

## CI and Release

### CI (runs on every push and pull request)

- **Woodpecker** (`.woodpecker.yml`): lint → test → security → coverage
- **Forgejo Actions** (`.github/workflows/rust.yaml`): mirrors the same jobs

Both call `just` recipes, so local and CI behaviour are identical.

### Release process

```sh
just changelog            # update CHANGELOG.md
git add CHANGELOG.md
git commit -m "chore(release): prepare for vX.Y.Z"
just release vX.Y.Z       # build, tag, publish (Codeberg, GitHub, Docker Hub)
```

`just release` cross-compiles Linux (static musl) and Windows locally with
`cargo zigbuild`. macOS binaries are added afterwards by running the manual
`Release (macOS)` workflow (`.github/workflows/release.yaml`) on the GitHub mirror.

---

## Knowledge Base

- Totals found in reports are never trusted: always compute them with `summary()`.
- `LineBranches` keeps identified and counted branches apart. Do not merge them: inventing
  identities for counts overestimates coverage and makes the result depend on the merge order.
- Options, path rules and limits of each format: `docs/CLI.md`
