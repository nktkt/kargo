# hello-world

A minimal kargo example that prints a greeting from a Kotlin `main` function.

## Project layout

- `kargo.toml` — package manifest (name, version, Kotlin/JVM target, edition).
- `src/main/kotlin/Main.kt` — entry point with `fun main()`.

## Build

From this directory, compile the project:

    kargo build

Compiled artifacts are written to `./target`.

## Run

To build and execute the program in one step:

    kargo run

Expected output:

    Hello from kargo!
