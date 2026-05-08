# Gradle Fixtures for `kargo import` (v0.3)

This directory contains realistic but minimal `build.gradle.kts` fixtures used to
test the `kargo import` command's Gradle parsing path. Each fixture targets a
specific shape of dependency declaration that the v0.3 importer must handle.

## Fixtures

### `simple-jvm-app.gradle.kts`
A baseline Kotlin/JVM application script.

- **Plugins:** `kotlin("jvm") version "2.0.20"`, `application`
- **Coordinates:** `group = "com.example"`, `version = "0.1.0"`
- **Toolchain:** `kotlin { jvmToolchain(17) }`

`kargo import` should extract:
- `io.ktor:ktor-server-core:2.3.12` (scope: `implementation`)
- `org.junit.jupiter:junit-jupiter:5.10.2` (scope: `testImplementation`)

Plus the project's own `group:name:version` (`com.example:simple-jvm-app:0.1.0`,
where `name` is the script/dir name) and the JVM target (`17`).

### `library.gradle.kts`
A Kotlin library script exercising the three non-`implementation` scopes the
v0.3 importer must understand.

`kargo import` should extract:
- `org.jetbrains.kotlinx:kotlinx-serialization-json:1.6.3` (scope: `api`)
- `org.slf4j:slf4j-api:2.0.13` (scope: `implementation`)
- `org.jetbrains:annotations:24.1.0` (scope: `compileOnly`)
- `org.junit.jupiter:junit-jupiter:5.10.2` (scope: `testImplementation`)

### `with-version-catalog.gradle.kts`
A script that references the Gradle version catalog (`libs.x.y.z`). v0.3 does
**not** resolve catalog accessors — this fixture exists so the importer can
recognize and gracefully skip / warn on `libs.*` references rather than
crashing.

`kargo import` should:
- Detect at least one `libs.*` accessor.
- Emit a warning per unresolved coordinate (e.g. `libs.ktor.server.core`,
  `libs.ktor.server.netty`, `libs.kotlinx.coroutines.core`,
  `libs.junit.jupiter`).
- Produce no resolved dependencies from this file.

### `with-tripled-args.gradle.kts`
Uses the three-argument form `implementation("group", "name", "version")`
instead of the colon-delimited GAV string.

`kargo import` should extract the same coordinates as if they had been written
as `"group:name:version"`:
- `io.ktor:ktor-server-core:2.3.12` (`implementation`)
- `io.ktor:ktor-server-netty:2.3.12` (`implementation`)
- `org.jetbrains.kotlinx:kotlinx-serialization-json:1.6.3` (`api`)
- `org.junit.jupiter:junit-jupiter:5.10.2` (`testImplementation`)

### `mixed-comments.gradle.kts`
Scatters `//` line comments and `/* ... */` block comments throughout the
script, including:
- A trailing `//` after a real dependency.
- A `/* ... */` block on its own line.
- A commented-out `// implementation(...)` line that must **not** be parsed.
- An inline `/* ... */` between the call and its trailing `//` comment.

`kargo import` should extract exactly:
- `io.ktor:ktor-server-core:2.3.12` (`implementation`)
- `io.ktor:ktor-server-netty:2.3.12` (`implementation`)
- `org.jetbrains.kotlinx:kotlinx-serialization-json:1.6.3` (`api`)
- `org.junit.jupiter:junit-jupiter:5.10.2` (`testImplementation`)

The commented-out `ktor-server-cio` line must be ignored.

## Notes

These fixtures are intentionally minimal — they do not include `settings.gradle.kts`,
`gradle.properties`, or a `libs.versions.toml`. v0.3 of the importer reads only
the single `build.gradle.kts` file passed to it.
