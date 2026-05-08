# SNAPSHOT Version Handling Fixtures

These fixtures simulate a Maven repository serving a SNAPSHOT artifact for
`com.example:foo:1.0-SNAPSHOT`, used by kargo v0.2 tests.

- `maven-metadata.xml`: repository metadata pointing `1.0-SNAPSHOT` at the
  timestamped build `1.0-20240115.123045-3` (jar, pom, sources classifier).
- `foo-1.0-SNAPSHOT.pom`: the logical SNAPSHOT POM as a client might request it.
- `foo-1.0-20240115.123045-3.pom`: the resolved timestamped POM that the
  repository actually serves after metadata resolution.

Tests exercise the metadata parse, snapshot-to-timestamp resolution, and that
both POM forms yield the same dependency graph.
