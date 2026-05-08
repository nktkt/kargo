# with-snapshot

Demonstrates consuming Maven SNAPSHOT versions with kargo v0.3.

## What is a SNAPSHOT?

A SNAPSHOT version (e.g. `1.0-SNAPSHOT`) is a *mutable* coordinate.
The same string may point to different bytes from one day to the
next, so expect a daily refresh whenever you build against one.

## How kargo v0.3 resolves them

When kargo sees a version ending in `-SNAPSHOT`, it fetches the
artifact's `maven-metadata.xml` and reads the `<snapshot>` block
to resolve it to the latest *timestamped uniqueVersion* (e.g.
`1.0-20260508.123456-7`). That uniqueVersion is what actually
gets downloaded and locked.

## Where to host snapshots

Maven Central does **not** publish snapshots. You must point
kargo at a repository that does, such as Sonatype OSS snapshots
(used here) or your own Nexus/Artifactory snapshot repo.

## Using it

Edit `kargo.toml`, replace `your.org:your-pkg` with a real
coordinate, uncomment the `[dependencies]` block, then run
`kargo build`.
