# `kargo import` (v0.3)

`kargo import` is a one-shot conversion tool that reads an existing
Gradle Kotlin DSL build script (`build.gradle.kts`) and emits an
equivalent `kargo.toml` manifest. It is intended to bootstrap Kargo
projects from existing Gradle codebases — not to keep them in sync.

## Usage

```sh
# Look for ./build.gradle.kts in the current directory.
kargo import

# Import a specific file.
kargo import path/to/build.gradle.kts

# Overwrite an existing kargo.toml.
kargo import --force
```

The output manifest is always written to `./kargo.toml` (the current
working directory). The project `name` field is taken from the
**directory name**, not from Gradle's `group` or `rootProject.name`.

If `kargo.toml` already exists, the command refuses to run unless
`--force` is passed.

## What gets extracted

| Gradle DSL                                  | `kargo.toml` field            |
| ------------------------------------------- | ----------------------------- |
| `plugins { kotlin("jvm") version "X" }`     | `[package].kotlin = "X"`      |
| `kotlin { jvmToolchain(N) }`                | `[package].jvm_target = "N"`  |
| `version = "..."`                           | `[package].version`           |
| `group = "..."`                             | *(ignored)*                   |
| `dependencies { implementation(...) }`      | `[dependencies]`              |
| `dependencies { api(...) }`                 | `[dependencies]`              |
| `dependencies { compileOnly(...) }`         | `[dependencies]`              |
| `dependencies { runtimeOnly(...) }`         | `[dependencies]` *(folded in)*|
| `dependencies { testImplementation(...) }`  | `[dev-dependencies]`          |

Kargo does not model `runtimeOnly` separately, so those entries are
folded into `[dependencies]`.

## Supported coordinate syntax

```kotlin
implementation("com.squareup.okhttp3:okhttp:4.12.0")   // OK
implementation("com.squareup.okhttp3", "okhttp", "4.12.0") // OK
implementation(kotlin("stdlib"))                       // rewritten
implementation(libs.okhttp)                            // WARN (skipped)
```

- The single-string `"group:artifact:version"` form is the canonical
  shape and always works.
- The three-argument `("group", "artifact", "version")` form is
  recognized when all three arguments are string literals.
- `kotlin("stdlib")` is rewritten to
  `org.jetbrains.kotlin:kotlin-stdlib` at the project's Kotlin
  version (the same `X` extracted from the `plugins` block). The
  same applies to `kotlin("reflect")`, `kotlin("test")`, etc.
- Version catalog references (`libs.foo`, `libs.versions.bar`) are
  **not supported in v0.3**. Each occurrence prints a warning to
  stderr and is omitted from the manifest. The user must add the
  entry by hand.

## What v0.3 does NOT handle

The importer is deliberately narrow. It will skip (with a warning)
or refuse to translate:

- **Multi-module builds.** Only the top-level `build.gradle.kts` is
  read. Subproject scripts under `:foo/build.gradle.kts` are
  ignored.
- **`subprojects { ... }` and `allprojects { ... }` blocks.** Their
  contents are not flattened; a warning is printed.
- **Custom dependency configurations** beyond `implementation`,
  `api`, `compileOnly`, `runtimeOnly`, and `testImplementation`.
  Anything else (e.g. `ksp(...)`, `kapt(...)`, `annotationProcessor`)
  is skipped with a warning.
- **Plugins beyond `kotlin("jvm")`.** Plugins such as
  `application`, `kotlin("plugin.serialization")`, or
  `id("com.github.johnrengelman.shadow")` are noted in a warning
  but not translated.
- **`repositories { ... }` blocks.** Kargo always uses Maven Central
  by default; additional repositories must be added manually as
  `[[repositories]]` entries.
- **`buildscript {}`, `pluginManagement {}`, `settings.gradle.kts`,
  and Groovy DSL (`build.gradle`).**

## Example

**Before — `build.gradle.kts`:**

```kotlin
plugins {
    kotlin("jvm") version "2.0.20"
}

group = "com.example"
version = "0.3.1"

kotlin {
    jvmToolchain(21)
}

dependencies {
    implementation(kotlin("stdlib"))
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.8.1")
    implementation("com.squareup.okhttp3", "okhttp", "4.12.0")
    runtimeOnly("ch.qos.logback:logback-classic:1.5.6")
    testImplementation("org.jetbrains.kotlin:kotlin-test:2.0.20")
    testImplementation("io.kotest:kotest-runner-junit5:5.9.1")
}
```

**After — `kargo.toml` (in directory `hello/`):**

```toml
[package]
name       = "hello"
version    = "0.3.1"
kotlin     = "2.0.20"
jvm_target = "21"

[dependencies]
"ch.qos.logback:logback-classic"                = "1.5.6"
"com.squareup.okhttp3:okhttp"                   = "4.12.0"
"org.jetbrains.kotlin:kotlin-stdlib"            = "2.0.20"
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"

[dev-dependencies]
"io.kotest:kotest-runner-junit5"   = "5.9.1"
"org.jetbrains.kotlin:kotlin-test" = "2.0.20"
```

Note that `group = "com.example"` was dropped, `runtimeOnly` was
folded into `[dependencies]`, and `kotlin("stdlib")` was expanded
to `org.jetbrains.kotlin:kotlin-stdlib` at the project's Kotlin
version.

## Limitations

`kargo import` is a **one-time conversion**. After it runs, Kargo
has no link back to the source `build.gradle.kts` — subsequent
edits to either file are not reconciled. The recommended workflow
is:

1. Run `kargo import` once.
2. Review the generated `kargo.toml` and resolve any warnings
   (version catalog entries, custom configurations, extra
   plugins).
3. Delete or archive the original `build.gradle.kts`.
4. From this point on, treat `kargo.toml` as the source of truth.

If you need to re-import after upstream changes to the Gradle
script, delete `kargo.toml` (or pass `--force`) and run the
command again — but be aware that any manual edits you made to
`kargo.toml` will be lost.
