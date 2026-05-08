# ktor-server

A minimal [Ktor](https://ktor.io/) HTTP server example built with **kargo**.

It starts an embedded Netty server on port `8080` and responds to `GET /` with a
plain-text greeting.

## Running

From this directory:

```sh
kargo install
kargo run
```

> **Heads up:** Ktor pulls in roughly ~100 transitive dependencies (Netty,
> kotlinx-coroutines, SLF4J, Logback, Jackson, etc.). The first
> `kargo install` will resolve and download them all from Maven Central,
> which typically takes **30-60 seconds** depending on your network. Subsequent
> runs are served from the local cache and start almost instantly.

Once the server is running you should see Logback output similar to:

```
[main] INFO  Application - Application started in 0.123 seconds.
[main] INFO  Application - Responding at http://0.0.0.0:8080
```

## Trying it out

In another terminal:

```sh
curl http://localhost:8080/
```

Expected output:

```
Hello from kargo + Ktor!
```

Press `Ctrl+C` in the server terminal to stop it.

## Port

The server listens on **`8080`**. Edit `src/main/kotlin/Main.kt` and change the
`port = 8080` argument to `embeddedServer(Netty, port = ...)` if that conflicts
with another service on your machine.

## What this example demonstrates

- Using kargo with real-world Maven Central dependencies
- Multiple JVM-classifier artifacts (`*-jvm`)
- Transitive dependency resolution at scale
- A runnable Kotlin/JVM application produced entirely by kargo
