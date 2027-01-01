# Command Line Interface (CLI)

## Commands

| Command             | Description                                                                       |
| ------------------- | --------------------------------------------------------------------------------- |
| `merge REPORT...`   | Merge reports of any format into one (alias: `convert`)                           |
| `summary REPORT...` | Print the line, function and branch totals of each file and of the merged reports |

| Option                 | Commands | Description                                                     |
| ---------------------- | -------- | --------------------------------------------------------------- |
| `-f`, `--from FORMAT`  | both     | Format of all the inputs, detected from their content if absent |
| `-c`, `--config FILE`  | both     | Configuration, `code-blancket.toml` by default if it exists     |
| `-i`, `--include GLOB` | both     | Keep only the files that match, can be repeated                 |
| `-x`, `--exclude GLOB` | both     | Drop the files that match, can be repeated                      |
| `-t`, `--to FORMAT`    | both     | Output format, see below                                        |
| `-o`, `--output FILE`  | both     | Output file, standard output by default                         |

`merge` writes `lcov` (default) or `cobertura`. `summary` writes `text` (default), `markdown` or
`json`, see [Summary](#summary).

## Formats

| Name        | Read | Write | Notes                                                                     |
| ----------- | ---- | ----- | ------------------------------------------------------------------------- |
| `lcov`      | yes  | yes   | Totals (`LF`, `LH`, `BRF`...) are ignored and computed again              |
| `cobertura` | yes  | yes   | `timestamp` is written as 0 to keep the output reproducible               |
| `jacoco`    | yes  | no    | No execution count: covered lines have 1 hit                              |
| `slipcover` | yes  | no    | No execution count: covered lines have 1 hit. Also reads coverage.py JSON |
| `go`        | yes  | no    | Lines only, see [Go](#go)                                                 |

`.coverage` databases are not supported: they only store the executed lines, not the missed ones.
Use `coverage lcov`, `coverage xml` or `coverage json` first.

### Go

- Go counts blocks of statements, which are converted to lines: the percentage differs a little from
  the one of `go tool cover`. Blank lines and comments inside a block count as lines.
- A line shared by several blocks has the hits of the most executed one.
- Paths start with the name of the module. Add it to `strip` to get the paths of the project:

```toml
[paths]
strip = ["github.com/acme/app"]
```

## Merge rules

- Hits of lines, functions and identified branches are added.
- Cobertura and JaCoCo only tell how many branches of a line are covered, not which ones. The best
  count is kept, so the result may be lower than the real coverage but never higher.
- Converting such a report to LCOV gives numbers to its branches. Merge reports before converting
  them, otherwise these numbers are taken for real identities.
- Functions are matched by name. Tools name them differently, so a file covered by reports of
  different formats may have its functions counted twice.

## Several outputs

Run the command once per output, always from the original reports:

```sh
code-blancket merge -o merged.info reports/*
code-blancket merge --to cobertura -o cobertura.xml reports/*
code-blancket summary --to markdown -o coverage.md reports/*
```

Do not make the other outputs from `merged.info`: its branches may have invented numbers, as
explained in [Merge rules](#merge-rules). Put the paths and the patterns in `code-blancket.toml`
rather than repeating them, and write the outputs outside of `reports/`, otherwise the next run reads
them too.

## Paths

Paths are rewritten in this order:

1. `\` becomes `/`, and `.` and `..` are resolved. A path of a Cobertura report is joined to its
   `<source>` when there is only one.
2. The longest matching directory among `strip` and the current directory is removed.
3. The first matching `remap` rule is applied.

```toml
# code-blancket.toml
[paths]
# Where the project was on the machines that made the reports
strip = ["/app", 'C:\ci\project']
# JaCoCo only knows packages, not source directories
remap = [{ from = "com/acme", to = "src/main/java/com/acme" }]
```

## Files

Files can be selected with glob patterns, in the configuration or with `--include` and `--exclude`.
Patterns of the command line are added to those of the configuration.

```toml
# code-blancket.toml
[files]
# Everything is included by default
include = ["src", "web"]
# Wins over include
exclude = ["web/vendor", "**/*_test.py"]
```

| Pattern | Matches                              |
| ------- | ------------------------------------ |
| `*`     | Any characters except `/`            |
| `?`     | One character except `/`             |
| `**`    | Any number of directories, even none |

- Patterns apply to the rewritten paths, the ones found in the output.
- They start at the root of the project: `*.py` does not match `src/a.py`, but `**/*.py` does.
- A pattern that matches a directory selects all its content, so `src/*` also selects `src/a/b.py`.
- Case matters, and any other character is literal, including `[` and `{`.
- Quote patterns in a shell, otherwise it may expand them itself.
- A warning is printed when no file is left.

## Summary

Files are sorted by path and followed by the total. `-` means that there is nothing to cover, or that
the report does not have this information.

`--to markdown` writes a table, for instance for a comment on a pull request. `--to json` is meant
for scripts:

```json
{
  "total": {
    "lines": { "covered": 2, "total": 3, "percent": 66.66666666666667 },
    "functions": { "covered": 1, "total": 1, "percent": 100.0 },
    "branches": { "covered": 0, "total": 0, "percent": null }
  },
  "files": {
    "src/a.rs": {
      "lines": { "covered": 2, "total": 3, "percent": 66.66666666666667 },
      "functions": { "covered": 1, "total": 1, "percent": 100.0 },
      "branches": { "covered": 0, "total": 0, "percent": null }
    }
  }
}
```

`percent` is not rounded, and is `null` when `total` is 0.
