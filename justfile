# --- Release settings (used by release.just) ---
binary_name := "code-blancket" # Change this to your project name: main binary + Docker entrypoint
owner := "slundi"

# Prefix of the release archives and image name
release_name := binary_name

# Binaries shipped in every archive (workspaces: list all of them)
binaries := binary_name

# Cargo packages packaged as .deb ("" = no .deb)
deb_packages := binary_name

# Arguments each binary is run with to smoke-test it ("" = don't run)
smoke_args := "--version"

# Codeberg release config (publishing needs CODEBERG_TOKEN)
codeberg_api := "https://codeberg.org/api/v1"
codeberg_repo := owner + "/" + binary_name

# GitHub release config (publishing needs `gh auth login` and a `Github` remote)
github_repo := owner + "/" + binary_name

# Remotes a release tag is pushed to (origin = Codeberg)
release_remotes := "origin Github"

# Targets cross-built locally via `cargo zigbuild` for releases (zig is the C
# compiler + linker for every target, no containers needed). Each one must also
# be listed in `releaseToolchain` in flake.nix. Darwin targets can't be
# cross-built from Linux: run the manual GitHub release workflow.
release_targets := "x86_64-unknown-linux-musl aarch64-unknown-linux-musl i686-unknown-linux-musl armv7-unknown-linux-musleabihf arm-unknown-linux-musleabihf x86_64-pc-windows-gnu"

# Linux targets also packaged as .deb. ARMv6 (arm-unknown-linux-musleabihf) is
# left out: its .deb would clash with the armv7 one (both are Debian `armhf`).
deb_targets := "x86_64-unknown-linux-musl aarch64-unknown-linux-musl i686-unknown-linux-musl armv7-unknown-linux-musleabihf"

# Docker Hub image ("" = no image; publishing needs `podman login docker.io`).
# Image names must be lowercase.
docker_image := "docker.io/" + owner + "/" + lowercase(binary_name)

# Image platforms as `docker-platform=rust-target`. Each target must also be in
# `release_targets`. linux/386 is left out: distroless has no 386 base image.
docker_platforms := "linux/amd64=x86_64-unknown-linux-musl linux/arm64=aarch64-unknown-linux-musl linux/arm/v7=armv7-unknown-linux-musleabihf"

# Prefix that runs a command inside the audit devShell (osv-scanner,
# flake-checker, vulnxscan), unless we are already in it.
audit_shell := if env("IN_NIX_AUDIT_SHELL", "") == "1" { "" } else { "nix develop " + justfile_directory() + "#audit --command" }

# --- Development ---

# Build the project in debug mode
build:
    cargo build

# Run the project
run *args:
    cargo run -- {{args}}

# Watch for changes and run (requires cargo-watch)
watch:
    cargo watch -x run

# --- Quality Control ---

# Run all tests
test:
    cargo nextest run

# Run a full health check (Vulnerabilities, Unmaintained crates, Licenses, Unused Deps)
health-check:
    cargo deny check
    cargo machete

# --- Dependency audit (scanners live in the `.#audit` devShell) ---

# Scan every lockfile in the tree (Cargo.lock and any other ecosystem) against OSV.dev
audit-lock:
    {{audit_shell}} osv-scanner scan source --recursive .

# Fail when flake.lock's nixpkgs is outdated (>30 days), not from NixOS, or on an unsupported branch
audit-flake:
    {{audit_shell}} flake-checker --no-telemetry --fail-mode

# Report vulnerabilities in the runtime Nix closure of the flake package (vulnix + grype + OSV).
# Report only: vulnxscan always exits 0 (even when a scanner fails) and its CPE matching is noisy,
# so read target/audit/vulns.csv (written only when something is found). Runs from target/audit/
# because vulnxscan drops an HTTP cache in the working directory.
audit-nix TARGET=(justfile_directory() + "#default"):
    mkdir -p target/audit
    cd target/audit && {{audit_shell}} vulnxscan --out vulns.csv {{TARGET}}

# Run every dependency audit, then fail if any failed (slow: builds the package, downloads the NVD database)
audit:
    #!/usr/bin/env bash
    set -u
    status=0
    {{just_executable()}} audit-lock || status=1
    {{just_executable()}} audit-flake || status=1
    {{just_executable()}} audit-nix || status=1
    exit "$status"

# Report direct dependencies with a newer release available (informational, never fails)
outdated:
    cargo outdated --root-deps-only --exit-code 0

# Run clippy with strict warnings
lint:
    cargo clippy --all-targets --all-features -- -D warnings

# Format all code
fmt:
    cargo fmt --all
    dprint fmt
    find . -name '*.nix' -not -path './target/*' | xargs --no-run-if-empty nixfmt
    yamlfmt -exclude "target/**" .

# Run all pre-commit hooks manually on all files
check:
    prek run --all-files

# Force update hooks
update-hooks:
    prek autoupdate

# Run gitleaks to scan for secrets
scan-secrets:
    gitleaks detect --verbose --redact

# Generate lcov.info for editor coverage display (vscode-coverage-gutters)
coverage:
    cargo llvm-cov --lcov --output-path lcov.info

# Check that overall line coverage meets the 80% threshold
# BASE is accepted for interface compatibility with CI (e.g.: just coverage-check master)
[doc("Check that overall line coverage meets the 80% threshold")]
coverage-check BASE="master":
    cargo llvm-cov --lcov --output-path lcov.info
    cargo llvm-cov report --fail-under-lines 80

# --- Cleanup ---

# Clean build artifacts
clean:
    cargo clean

# --- CI ---

# Run the complete CI pipeline (use this when already inside `nix develop`)
ci-all: fmt lint test health-check scan-secrets

# Run the complete CI pipeline via Nix devshell — no docker/podman needed
# Equivalent to what Woodpecker and Forgejo Actions run in containers
[doc("Run the complete CI pipeline via the Nix devshell")]
ci-local:
    nix develop --command just fmt
    nix develop --command just lint
    nix develop --command just test
    nix develop --command just health-check
    nix develop --command just scan-secrets
    @echo "All CI checks passed!"

# Run a quick subset (format + lint + test) — fast feedback loop
ci: fmt lint test
    @echo "Quick checks passed!"

# --- Changelog ---

# Generate or update CHANGELOG.md from conventional commits
changelog:
    git cliff -o CHANGELOG.md
    @echo "CHANGELOG.md updated — commit it before tagging"

# Preview changelog entries for commits not yet in a release
changelog-unreleased:
    git cliff --unreleased


# --- Release ---
# tag, package, deb, package-all, release, docker-* (see release.just)
import 'release.just'
