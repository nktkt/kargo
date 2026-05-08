# kargo fmt and kargo check

New in kargo v0.4: built-in formatting and static analysis for Kotlin
sources, powered by [ktlint](https://pinterest.github.io/ktlint/) and
[detekt](https://detekt.dev/). Both tools are auto-resolved from Maven Central
the first time you invoke them — no manual setup, no Gradle plugins.

## kargo fmt

Formats every Kotlin file under your project's source roots using ktlint.

```bash
kargo fmt
```

By default, `kargo fmt` rewrites files in place. Run it before committing:

```bash
$ kargo fmt
Resolving ktlint 1.5.0 from Maven Central...
Formatting 142 files...
Reformatted 7 files.
```

### Check-only mode

For CI or pre-commit hooks, pass `--check` to make `kargo fmt` read-only.
It will exit with a non-zero status if any file would be reformatted, and
print the offending paths:

```bash
$ kargo fmt --check
Checking 142 files...
src/main/kotlin/com/example/Foo.kt: needs formatting
src/main/kotlin/com/example/Bar.kt: needs formatting
error: 2 files need formatting; run `kargo fmt` to fix
$ echo $?
1
```

## kargo check

Runs detekt against your Kotlin sources and reports findings.

```bash
$ kargo check
Resolving detekt 1.23.7 from Maven Central...
Analyzing 142 files...
src/main/kotlin/com/example/Foo.kt:42:5: MagicNumber - This expression contains a magic number.
src/main/kotlin/com/example/Bar.kt:17:1: LongMethod - The function `process` is too long.
error: detekt reported 2 findings
```

`kargo check` exits with a non-zero status if detekt reports any finding.
There is no warning-only mode in v0.4: every finding fails the run.

## Configuration

kargo pins default tool versions inside its own source — for v0.4:

| Tool   | Default version |
|--------|-----------------|
| ktlint | 1.5.0           |
| detekt | 1.23.7          |

Override either version in your `kargo.toml` under the `[tools]` table:

```toml
[tools]
ktlint = "1.5.0"
detekt = "1.23.7"
```

### Tool-specific config files

- **ktlint** honors `.editorconfig` files anywhere in the tree. Put your
  `indent_size`, `max_line_length`, and ktlint-specific
  `ktlint_*` rules there; kargo passes everything through.
- **detekt** picks up `detekt.yml` at your project root automatically. If
  no file is present, the upstream default ruleset is used.

Example `.editorconfig`:

```ini
root = true

[*.{kt,kts}]
indent_size = 4
max_line_length = 120
ktlint_standard_no-wildcard-imports = enabled
```

## CI usage

The recommended CI snippet is:

```bash
kargo fmt --check && kargo check
```

This fails fast if formatting is off, then runs static analysis. Both
commands share kargo's resolver cache, so the second run does not refetch
JARs.

## Troubleshooting

**"No JDK found"** — kargo needs a JDK on `PATH` (or `JAVA_HOME` set) to
launch ktlint/detekt. Install a JDK 17+ and retry.

**"Failed to fetch ktlint-1.5.0.jar: network timeout"** — kargo downloads
JARs from Maven Central on first use and caches them under
`~/.kargo/cache/tools/`. If your network blocks `repo1.maven.org`, set
`KARGO_MAVEN_MIRROR` to a mirror URL, or pre-populate the cache by copying
the JAR manually.

**Stuck on an old version after editing `kargo.toml`?** — clear the
resolver cache: `rm -rf ~/.kargo/cache/tools/`.

## v0.4 caveats

- **No incremental formatting.** `kargo fmt` walks the entire source
  tree every invocation. On large repos this can take a few seconds even
  when nothing has changed. Incremental mode is planned for v0.5.
- **Detekt runs with default config only.** v0.4 does not expose
  fail-fast / baseline / build-upon-default-config knobs through
  `kargo.toml`. Use a `detekt.yml` at project root for any tuning beyond
  rule toggles.
- **No autocorrect for detekt.** `kargo check` only reports; it never
  rewrites files. Use `kargo fmt` for the cases ktlint can fix.
