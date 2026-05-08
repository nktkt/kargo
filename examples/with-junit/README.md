# with-junit

A minimal kargo example demonstrating JUnit 5 (Jupiter) testing in Kotlin.

## Running tests

From this directory, run:

```sh
kargo test
```

This compiles the sources under `src/main/kotlin` and the tests under
`src/test/kotlin`, then executes the JUnit 5 test suite. The `junit-jupiter`
dependency is declared under `[dev-dependencies]` in `kargo.toml`, so it is
only on the test classpath.
