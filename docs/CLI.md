# Command Line Interface (CLI)

## Commands

| Command             | Description                                                      |
| ------------------- | ---------------------------------------------------------------- |
| `merge REPORT...`   | Merge reports of any format into one (alias: `convert`)          |
| `summary REPORT...` | Print the line, function and branch totals of the merged reports |

| Option                 | Commands | Description                                                     |
| ---------------------- | -------- | --------------------------------------------------------------- |
| `-f`, `--from FORMAT`  | both     | Format of all the inputs, detected from their content if absent |
| `-c`, `--config FILE`  | both     | Configuration, `code-blancket.toml` by default if it exists     |
| `-i`, `--include GLOB` | both     | Keep only the files that match, can be repeated                 |
| `-x`, `--exclude GLOB` | both     | Drop the files that match, can be repeated                      |
| `-t`, `--to FORMAT`    | `merge`  | Output format, `lcov` by default                                |
| `-o`, `--output FILE`  | `merge`  | Output file, standard output by default                         |

## Formats

| Name        | Read | Write | Notes                                                                     |
| ----------- | ---- | ----- | ------------------------------------------------------------------------- |
| `lcov`      | yes  | yes   | Totals (`LF`, `LH`, `BRF`...) are ignored and computed again              |
| `cobertura` | yes  | yes   | `timestamp` is written as 0 to keep the output reproducible               |
| `jacoco`    | yes  | no    | No execution count: covered lines have 1 hit                              |
| `slipcover` | yes  | no    | No execution count: covered lines have 1 hit. Also reads coverage.py JSON |

`.coverage` databases are not supported: they only store the executed lines, not the missed ones.
Use `coverage lcov`, `coverage xml` or `coverage json` first.

## Merge rules

- Hits of lines, functions and identified branches are added.
- Cobertura and JaCoCo only tell how many branches of a line are covered, not which ones. The best
  count is kept, so the result may be lower than the real coverage but never higher.
- Converting such a report to LCOV gives numbers to its branches. Merge reports before converting
  them, otherwise these numbers are taken for real identities.
- Functions are matched by name. Tools name them differently, so a file covered by reports of
  different formats may have its functions counted twice.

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
