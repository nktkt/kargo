# Snapshot Resolution

This document describes how kargo v0.4 resolves Maven `-SNAPSHOT` versions
into the concrete artifact files that actually live on a remote repository.

## The problem

`-SNAPSHOT` versions are mutable by design. When a build publishes
`my-lib:1.0-SNAPSHOT`, the repository does not store a file literally
named `my-lib-1.0-SNAPSHOT.jar`. Instead, the publisher writes a
*uniqueVersion* with a build timestamp and monotonically increasing build
number, e.g.:

    my-lib-1.0-20240115.123045-3.jar
    my-lib-1.0-20240115.123045-3.pom

The mapping from the requested form (`1.0-SNAPSHOT`) to the latest
uniqueVersion (`1.0-20240115.123045-3`) is published as a
`maven-metadata.xml` file inside the version directory:

    <base>/<group-with-slashes>/<artifact>/<version>/maven-metadata.xml

Any client that wants to fetch a snapshot artifact must read this file
first, otherwise it will request a URL that does not exist on the server.

## kargo v0.4's approach

When a `Coord`'s version string ends in `-SNAPSHOT`, the resolver:

1. Constructs the metadata URL
   `<base>/<group>/<artifact>/<version>/maven-metadata.xml`, where
   `<group>` is the group id with `.` replaced by `/`.
2. Fetches that file via the same HTTP client used for artifact downloads
   (so auth, proxy, and TLS settings all apply).
3. Parses the document with `quick-xml`, walking down to
   `<versioning><snapshotVersions>` and selecting the `<snapshotVersion>`
   entry whose `<extension>` matches the artifact extension being fetched
   (typically `jar` or `pom`). The `<value>` element gives the resolved
   uniqueVersion string.
4. Substitutes that resolved version into both the JAR and POM URLs
   before issuing the actual artifact GET.
5. Caches the resolved value, keyed by the requested SNAPSHOT coord, in
   the in-memory resolver state. A single `kargo install` therefore
   performs at most one metadata fetch per snapshot coord, even when
   several dependents reference the same artifact.

## What the lockfile records

The lockfile entry for a snapshot dependency keeps three pieces of
information:

- `version = "1.0-SNAPSHOT"` — the requested form, exactly as it appears
  in `kargo.toml`. This is what users edit and what gets diffed.
- `sha256 = "..."` — the digest of the bytes that were actually fetched.
  This is what makes the build reproducible: even though the SNAPSHOT
  label is mutable upstream, the lockfile pins the exact contents.
- `url = ".../my-lib-1.0-20240115.123045-3.jar"` — the *resolved*,
  timestamped URL. On replay, kargo fetches this URL directly and
  bypasses metadata resolution entirely, so a frozen lockfile produces
  byte-identical builds even after the upstream `maven-metadata.xml` has
  rolled forward.

## Maven Central rejects snapshots

`repo1.maven.org` (and the `central` mirror) refuses to host SNAPSHOT
artifacts as a matter of policy. If a coord with a `-SNAPSHOT` version
resolves against a repository whose host matches `repo1.maven.org` or
`*.maven.org`'s release endpoints, kargo errors out before issuing any
HTTP request. The error names both the coord and the offending
repository so the user can either correct the version or point the
dependency at a snapshot-enabled repo.

## Best-effort fallback

Some private repositories (older Artifactory and Nexus deployments,
internal mirrors) publish snapshots under the literal
`<artifact>-<version>-SNAPSHOT.jar` filename and do *not* generate
`maven-metadata.xml`. To accommodate these, when the metadata fetch
returns HTTP 404 (and only 404 — other errors propagate), kargo falls
back to the literal URL form. A 5xx, a TLS failure, or a parse error on
a present-but-malformed metadata file is treated as a hard failure.

## Refresh policy

v0.4 does **not** auto-refresh snapshot metadata between runs. Once a
SNAPSHOT has been resolved and written to the lockfile, subsequent
`kargo install` invocations replay the locked URL. To pick up newer
snapshot publications:

    kargo clean && kargo install

`kargo clean` deletes both the artifact cache and the resolved-metadata
cache, forcing the next install to re-fetch `maven-metadata.xml` and
re-resolve every snapshot coord. This is a deliberate v0.4 choice: it
keeps `kargo install` deterministic and offline-safe by default.

## Schema

The repository entry has accepted a `snapshots` flag since v0.3:

```toml
[[repositories]]
name = "sonatype-snapshots"
url = "https://s01.oss.sonatype.org/content/repositories/snapshots/"
snapshots = true
```

Only repositories with `snapshots = true` are consulted when resolving a
SNAPSHOT coord. Release-only repositories are skipped silently during
the snapshot phase, which avoids a 404 round-trip against every
configured mirror.

## v0.5 plans

Two improvements are scheduled for v0.5:

- **Configurable refresh policy.** A `[snapshots] refresh = "daily" |
  "always" | "never"` block (modeled on Maven's `updatePolicy`) so users
  can opt into automatic re-resolution without `kargo clean`.
- **mtime-based metadata cache invalidation.** Persist the
  `Last-Modified` header from each `maven-metadata.xml` response and use
  conditional `If-Modified-Since` requests on refresh, so the common
  "nothing changed" path costs one 304 instead of a full re-download.
