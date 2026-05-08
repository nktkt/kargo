# Publish Preparation (v0.4)

kargo v0.4 lays the groundwork for publishing your library to Maven
Central. It does *not* upload anything yet — that arrives in v0.5 — but
once you fill in a `[publish]` table and run `kargo build --release`,
you get the three artifacts Sonatype OSSRH expects, named the way they
expect, in `target/release/`. You can ship those by hand today with
`mvn deploy:deploy-file` or `curl`; v0.5 will wrap that step.

This guide covers the schema, the SPDX license mapping, what gets
produced, what is deliberately deferred, and how to push the artifacts
manually if you can't wait.

## 1. The `[publish]` table

`[publish]` is a new top-level table in `kargo.toml`. It is **optional**
— a manifest without `[publish]` builds and tests exactly as before; the
table only matters when you run `--release`.

| Field        | Type             | Required | Description                                                |
| ------------ | ---------------- | -------- | ---------------------------------------------------------- |
| `description`| string           | yes      | One-line summary. Becomes `<description>` in the POM.      |
| `url`        | string           | yes      | Project homepage. Becomes `<url>`.                         |
| `license`    | string           | yes      | SPDX identifier (see section 2).                           |
| `scm`        | string           | yes      | Source-control URL, typically `https://github.com/o/r`.    |
| `developers` | array of tables  | yes      | At least one developer entry; see below.                   |

Each `[[publish.developers]]` entry has:

| Field   | Type   | Required | Description                                |
| ------- | ------ | -------- | ------------------------------------------ |
| `id`    | string | yes      | Maven `<id>` — typically a username.       |
| `name`  | string | yes      | Human-readable name.                       |
| `email` | string | no       | Contact email.                             |

All five top-level fields are required by Maven Central's metadata
rules. kargo validates them up front so you don't discover at upload
time that Sonatype rejects the bundle.

## 2. SPDX licenses

`license` takes an SPDX identifier — the same string `Cargo.toml` uses.
v0.4 recognises five and maps them to the canonical Maven `<licenses>`
block:

| SPDX           | POM `<name>`                          | POM `<url>`                                                         |
| -------------- | ------------------------------------- | ------------------------------------------------------------------- |
| `Apache-2.0`   | `Apache License, Version 2.0`         | `https://www.apache.org/licenses/LICENSE-2.0.txt`                   |
| `MIT`          | `MIT License`                         | `https://opensource.org/licenses/MIT`                               |
| `BSD-3-Clause` | `BSD 3-Clause License`                | `https://opensource.org/licenses/BSD-3-Clause`                      |
| `GPL-3.0`      | `GNU General Public License, v3.0`    | `https://www.gnu.org/licenses/gpl-3.0.html`                         |
| `MPL-2.0`      | `Mozilla Public License, Version 2.0` | `https://www.mozilla.org/en-US/MPL/2.0/`                            |

Anything outside that list is a hard error in v0.4. SPDX expressions
(`Apache-2.0 OR MIT`, dual-licensing, `LicenseRef-…`) are tracked for
v0.5 — they require either multiple `<license>` entries in the POM or a
custom `<comments>` block, and we'd rather get the simple case right
first.

## 3. What `kargo build --release` produces

With `[publish]` populated, `kargo build --release` writes three files
to `target/release/` using the Maven Central naming convention:

```
target/release/
  <name>-<version>.jar          # the main artifact (compiled classes + META-INF)
  <name>-<version>-sources.jar  # all .kt files under src/main, packaged as -sources
  <name>-<version>.pom          # generated POM; Central's gatekeeper reads this
```

`<name>` and `<version>` come from `[package]`, so a manifest with
`name = "kotlin-fizz"` and `version = "0.4.1"` produces
`kotlin-fizz-0.4.1.jar`, `kotlin-fizz-0.4.1-sources.jar`, and
`kotlin-fizz-0.4.1.pom`.

The generated POM includes:

- `<groupId>` / `<artifactId>` / `<version>` — from `[package]`. (kargo
  splits `name` into a default `groupId` if it contains a dot; otherwise
  it falls back to `org.kargo.local`. Override via `[publish].group` if
  you need a specific Sonatype-approved coordinate. v0.4 emits a warning
  when defaulting.)
- `<name>`, `<description>`, `<url>` — from `[publish]`.
- `<licenses>` — from the SPDX mapping in section 2.
- `<scm><url>` and `<scm><connection>` — derived from `[publish].scm`.
- `<developers>` — one `<developer>` per `[[publish.developers]]`.
- `<dependencies>` — every entry in `[dependencies]` rewritten as a
  `<dependency>` with `<scope>compile</scope>`. `[dev-dependencies]`
  are scoped `test`.

Without `[publish]`, `--release` still produces `<name>-<version>.jar`
but skips the sources jar and the POM. You get a release-optimised
build, just not a publishable bundle.

## 4. What v0.4 does not do

Three deliberate gaps. Each is a v0.5 milestone:

- **No GPG signing.** Maven Central requires every artifact to be
  accompanied by a `.asc` signature. v0.4 emits no `.asc` files and
  has no `[publish.signing]` table. v0.5 will integrate `gpg` (or
  `sequoia-sq`) and produce signatures alongside each artifact.
- **No upload.** There is no `kargo publish` command. The Sonatype
  OSSRH staging API, the `central-publishing-maven-plugin` workflow,
  and the closing/release dance all land in v0.5.
- **No javadoc JAR.** Central requires a `-javadoc.jar` in addition
  to `-sources.jar`. Generating one for Kotlin needs Dokka, which
  needs a working compiler-plugin pipeline; v0.5 ships both.

If you publish today you will need to provide all three out of band.
That's a hassle, but it's a hassle you only do once per release; the
lower-bar `kargo publish` end-to-end command is firmly the v0.5 story.

## 5. A complete `[publish]` example

```toml
[package]
name    = "com.acme.fizz"
version = "0.4.1"
kotlin  = "2.0.20"

[dependencies]
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"

[publish]
description = "A small library for fizzing things in Kotlin."
url         = "https://github.com/acme/fizz"
license     = "Apache-2.0"
scm         = "https://github.com/acme/fizz"

[[publish.developers]]
id    = "alice"
name  = "Alice Example"
email = "alice@acme.example"

[[publish.developers]]
id   = "bob"
name = "Bob Example"
```

`kargo build --release` in that project writes `com.acme.fizz-0.4.1.jar`,
`com.acme.fizz-0.4.1-sources.jar`, and `com.acme.fizz-0.4.1.pom` to
`target/release/`.

## 6. Manual upload (if you want to ship today)

You will need: a Sonatype OSSRH account with a verified `groupId`, a
GPG key registered with a public keyserver, and patience.

1. **Sign each artifact** with `gpg --armor --detach-sign`:

   ```
   $ cd target/release
   $ for f in *.jar *.pom; do gpg --armor --detach-sign "$f"; done
   ```

   That produces a `.asc` file beside each artifact. (You'll also need
   a `-javadoc.jar`; an empty stub jar is acceptable as a placeholder
   while you wait for v0.5's Dokka integration, but most users will
   want to generate one with Dokka or the `kotlin-dokka` Gradle plugin
   on the side.)

2. **Upload via `mvn deploy:deploy-file`** (one invocation per
   artifact, or use the bundle workflow):

   ```
   $ mvn deploy:deploy-file \
       -DrepositoryId=ossrh \
       -Durl=https://s01.oss.sonatype.org/service/local/staging/deploy/maven2/ \
       -DpomFile=com.acme.fizz-0.4.1.pom \
       -Dfile=com.acme.fizz-0.4.1.jar \
       -Dfiles=com.acme.fizz-0.4.1-sources.jar,com.acme.fizz-0.4.1-javadoc.jar \
       -Dclassifiers=sources,javadoc \
       -Dtypes=jar,jar
   ```

3. **Or `curl`** straight to the staging URL if you'd rather not pull
   in Maven; the OSSRH REST API accepts `PUT` per file. See Sonatype's
   "Manual Staging Bundle Upload" docs for the exact path layout.

4. **Close and release the staging repository** in the OSSRH web UI
   (or via the REST API). Once released, the artifacts propagate to
   Maven Central within roughly 30 minutes.

v0.5 will collapse all of this into `kargo publish`.

## See also

- `docs/auth.md` — credentials for *consuming* private registries.
  Publishing credentials (the OSSRH side) follow the same `env:` /
  `basic:` scheme and will be wired up in v0.5.
- `docs/v0.4-features.md` — the full v0.4 release notes, including
  the daemon, snapshot routing, and auth header injection that ship
  alongside `[publish]` in this release.
