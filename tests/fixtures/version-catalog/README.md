# Version Catalog Import Fixture

This fixture exercises kargo v0.4's Gradle version catalog import path.

Given `libs.versions.toml` and a `build.gradle.kts` that references catalog
aliases (e.g. `libs.ktor.server.core`), `kargo import` should produce:

- Three resolved versions: `ktor=2.3.12`, `junit=5.10.2`, `logback=1.4.14`.
- Four library coordinates with `version.ref` resolved to concrete versions:
  - `io.ktor:ktor-server-core:2.3.12` (implementation)
  - `io.ktor:ktor-server-netty:2.3.12` (implementation)
  - `ch.qos.logback:logback-classic:1.4.14` (implementation)
  - `org.junit.jupiter:junit-jupiter:5.10.2` (testImplementation)
- Alias kebab-case (`ktor-server-core`) mapped to dotted Kotlin DSL accessors
  (`libs.ktor.server.core`) when matching catalog entries to build script refs.
- Both `module = "g:a"` and `group = ... name = ...` forms parsed equivalently.
