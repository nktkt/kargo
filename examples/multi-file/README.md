# multi-file

Three Kotlin source files exercising kargo's incremental-rebuild logic (v0.2).

```bash
kargo run     # compiles all three .kt files, prints "Hello, Alice!"
kargo build   # second invocation -> "Fresh" line, no kotlinc
touch src/main/kotlin/Greet.kt
kargo build   # source mtime > JAR mtime -> recompiles
```

Once v0.3's per-source fingerprint lands, only the changed file should
recompile; today's mtime check is whole-package.
