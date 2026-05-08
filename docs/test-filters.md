# Test Filters

Kargo v0.3 introduces enhanced filtering for `kargo test`, letting you select
which tests to run by class-name pattern, JUnit tags, or exact method. All
filters are translated to flags on the JUnit Platform `ConsoleLauncher`, so
behavior matches what you would get from a hand-rolled invocation.

## Positional pattern

```
kargo test foo
```

Runs every test class whose simple or fully qualified name contains the
substring `foo`. Matching is **case-sensitive**, and the pattern is
regex-escaped before being passed through, so dots, brackets, and other
metacharacters are treated literally.

Internally this becomes:

```
--include-classname=.*foo.*
```

## Tag flag

```
kargo test --tag fast
```

Runs tests annotated with `@Tag("fast")`. The flag may be repeated; multiple
`--tag` values are OR'd together.

```
kargo test --tag fast --tag smoke
```

Maps to `--include-tag=fast --include-tag=smoke`.

## Exclude tag

```
kargo test --exclude-tag slow
```

Skips any test annotated `@Tag("slow")`. Maps to `--exclude-tag=slow`. May be
combined freely with `--tag`.

## Method flag

```
kargo test --method com.example.MyTest#testFoo
```

Selects exactly one method by fully qualified class name and method name,
separated by `#`. Maps to `--select-method=com.example.MyTest#testFoo`. When
`--method` is supplied, the default classpath scan is suppressed.

## Combined filters

Filters compose. For example:

```
kargo test foo --tag fast
```

runs classes matching `.*foo.*` (such as `FooBarTest`, `FooServiceTest`)
**and** that carry `@Tag("fast")`. Pattern, `--tag`, and `--exclude-tag` are
all AND'd at the JUnit Platform level.

## ConsoleLauncher mapping

| Kargo flag           | ConsoleLauncher argument                   |
| -------------------- | ------------------------------------------ |
| positional `<pat>`   | `--include-classname=.*<escaped-pat>.*`    |
| `--tag <t>`          | `--include-tag=<t>`                        |
| `--exclude-tag <t>`  | `--exclude-tag=<t>`                        |
| `--method <fqcn#m>`  | `--select-method=<fqcn>#<m>`               |
| (no filters)         | `--scan-class-path`                        |

When no filters are given, Kargo falls back to a full classpath scan.

## Examples

```
kargo test                                          # run everything
kargo test User                                     # all classes containing "User"
kargo test --tag fast                               # only @Tag("fast")
kargo test --tag fast --tag smoke                   # fast OR smoke
kargo test --exclude-tag slow                       # skip @Tag("slow")
kargo test Repo --tag integration --exclude-tag db  # combined
kargo test --method com.example.UserTest#login      # one method
```

## Limitations

- The positional pattern matches **class names only**. To target a single
  method, use `--method` with the fully qualified `class#method` form.
- Substring matching against method names is not supported in v0.3; v0.4 may
  add a `--method-pattern` (or extend the positional argument) to cover this.
- Patterns are regex-escaped, so you cannot pass raw regex through the
  positional argument. If you need regex, drop down to `ConsoleLauncher`
  directly.
