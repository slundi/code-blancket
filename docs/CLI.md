# Command Line Interface (CLI)

## Commands

| Command             | Description                                                      |
| ------------------- | ---------------------------------------------------------------- |
| `merge REPORT...`   | Merge reports of any format into one (alias: `convert`)          |
| `summary REPORT...` | Print the line, function and branch totals of the merged reports |

| Option                | Commands | Description                                                     |
| --------------------- | -------- | --------------------------------------------------------------- |
| `-f`, `--from FORMAT` | both     | Format of all the inputs, detected from their content if absent |
| `-c`, `--config FILE` | both     | Configuration, `code-blancket.toml` by default if it exists     |
| `-t`, `--to FORMAT`   | `merge`  | Output format, `lcov` by default                                |
| `-o`, `--output FILE` | `merge`  | Output file, standard output by default                         |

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
