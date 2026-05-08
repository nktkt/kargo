# kargo-greeter-lib

A minimal Kotlin library example built with [kargo](../../).

## Overview

This example demonstrates building a Kotlin library with kargo. Running
`kargo build` produces a JAR file that can be consumed from any Maven or
Gradle project, the same as any other JVM-targeted artifact.

## Building

```sh
kargo build
```

The resulting JAR is written to `target/`.

## Consuming the JAR

The produced JAR is a standard JVM archive and can be added as a local
dependency in Maven or Gradle:

### Gradle (Kotlin DSL)

```kotlin
dependencies {
    implementation(files("path/to/kargo-greeter-lib-0.1.0.jar"))
}
```

### Maven

```xml
<dependency>
    <groupId>local</groupId>
    <artifactId>kargo-greeter-lib</artifactId>
    <version>0.1.0</version>
    <scope>system</scope>
    <systemPath>${project.basedir}/path/to/kargo-greeter-lib-0.1.0.jar</systemPath>
</dependency>
```

Then use it:

```kotlin
val greeter = Greeter()
println(greeter.greet("world"))
```

## v0.1 Limitation

In kargo v0.1, every build invokes the Kotlin compiler with
`-include-runtime`, which bundles the Kotlin standard library into the
output JAR. This is convenient for executable applications but is **not
ideal for libraries**, because:

- The JAR is significantly larger than necessary.
- Consumers that already pull in `kotlin-stdlib` will have it duplicated
  on the classpath, which can cause version conflicts.

A proper library build should produce a thin JAR and declare
`kotlin-stdlib` as a transitive dependency for downstream consumers.

This will be addressed in **kargo v0.2** with a dedicated `[lib]` table
in `kargo.toml`, which will let you opt out of `-include-runtime` and
emit a library-style JAR with the standard library declared as a
runtime dependency rather than bundled.
