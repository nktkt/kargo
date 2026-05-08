# with-publish

Demonstrates the `[publish]` table in `kargo.toml`, which provides the
metadata needed to generate a Maven `pom.xml` alongside your artifact.

## The `[publish]` schema

| Field         | Type   | Description                                            |
| ------------- | ------ | ------------------------------------------------------ |
| `description` | string | Human-readable summary of the library.                 |
| `url`         | string | Project homepage URL.                                  |
| `license`     | string | SPDX license identifier (e.g. `Apache-2.0`, `MIT`).    |
| `scm`         | string | Source-control URL (typically the Git repository URL). |
| `developers`  | array  | List of `{ name, email }` tables for project authors.  |

## Building for release

Run `kargo build --release` from this directory. The release build produces
three artifacts under `target/release/`:

- `kargo-greeter-0.1.0.jar` — the compiled library.
- `kargo-greeter-0.1.0-sources.jar` — the bundled source files.
- `pom.xml` — Maven POM populated from `[package]` and `[publish]`.

kargo v0.4 generates these artifacts locally only; uploading to Maven Central is not yet supported.
