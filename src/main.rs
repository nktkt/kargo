// v0.1: some structs hold fields that aren't yet read by code paths shipping in this
// release (e.g. ManagedDep::exclusions) but are populated for v0.2 wiring. Loosening
// the lint at the crate level keeps the public API forward-compatible.
#![allow(dead_code)]

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::process::ExitCode;

mod cache;
mod commands;
mod coord;
mod kotlinc;
mod lockfile;
mod manifest;
mod pom;
mod publish;
mod registry;
mod resolver;
mod status;
mod version;

#[derive(Parser)]
#[command(
    name = "kargo",
    version,
    about = "A fast, modern build tool and package manager for Kotlin",
    long_about = "kargo — Cargo-style ergonomics and Bun-style speed for Kotlin.\n\
                  Run `kargo <command> --help` for details."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new kargo project in a new directory
    New {
        /// Project name (also the directory name)
        name: String,
        /// Create a library instead of a binary
        #[arg(long)]
        lib: bool,
    },
    /// Initialize a kargo project in the current directory
    Init {
        /// Create a library instead of a binary
        #[arg(long)]
        lib: bool,
    },
    /// Compile the project
    Build {
        /// Build with optimizations
        #[arg(long)]
        release: bool,
        /// Re-run on every source change
        #[arg(long)]
        watch: bool,
        /// Force recompilation even if sources are unchanged
        #[arg(short = 'f', long)]
        force: bool,
    },
    /// Build and run the binary target
    Run {
        /// Re-run on every source change
        #[arg(long)]
        watch: bool,
        /// Arguments forwarded to the program
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Run all tests
    Test {
        /// Substring pattern matched against class FQCN (regex-escaped)
        filter: Option<String>,
        /// Run only tests with the given JUnit @Tag (repeatable)
        #[arg(long, value_name = "TAG")]
        tag: Vec<String>,
        /// Skip tests with the given JUnit @Tag (repeatable)
        #[arg(long = "exclude-tag", value_name = "TAG")]
        exclude_tag: Vec<String>,
        /// Run an exact test method, FQCN#method (repeatable)
        #[arg(long, value_name = "FQCN#METHOD")]
        method: Vec<String>,
        /// Re-run on every source change
        #[arg(long)]
        watch: bool,
    },
    /// Add a dependency to kargo.toml
    Add {
        /// Maven coordinate, e.g. "io.ktor:ktor-server-core:2.3.12"
        coord: String,
        /// Add to the dev (test) scope
        #[arg(long)]
        dev: bool,
    },
    /// Remove a dependency from kargo.toml
    Remove {
        /// Group:artifact (version omitted)
        coord: String,
    },
    /// Resolve and download all dependencies
    Install,
    /// Remove build artifacts
    Clean,
    /// Format Kotlin sources via ktlint/ktfmt
    Fmt {
        /// Check formatting without modifying files; exit non-zero if any file would change
        #[arg(long)]
        check: bool,
    },
    /// Lint sources via detekt
    Check {
        /// Treat detekt findings as errors (--build-upon-default-config --fail-fast)
        #[arg(short = 'W', long = "warnings-as-errors")]
        warnings_as_errors: bool,
    },
    /// Import a Gradle build.gradle.kts and produce a kargo.toml
    Import {
        /// Path to build.gradle.kts (defaults to ./build.gradle.kts)
        path: Option<String>,
        /// Overwrite an existing kargo.toml
        #[arg(long)]
        force: bool,
    },
    /// Publish the package to a registry
    Publish {
        /// Registry name configured in kargo.toml
        #[arg(long, default_value = "central")]
        registry: String,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // If the failure originated from a malformed kargo.toml, render
            // the miette `ManifestParseError` directly so the user gets a
            // Cargo-style diagnostic with file:line info and a source span,
            // not anyhow's plain "Caused by:" chain.
            for cause in e.chain() {
                if let Some(parse_err) = cause.downcast_ref::<manifest::ManifestParseError>() {
                    let report = miette::Report::new(parse_err.clone());
                    eprintln!("{report:?}");
                    return ExitCode::FAILURE;
                }
            }
            eprintln!("Error: {e:?}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::New { name, lib } => commands::new::run(&name, lib),
        Command::Init { lib } => commands::init::run(lib),
        Command::Build {
            release,
            watch,
            force,
        } => {
            if watch {
                commands::watch::run(commands::watch::WatchAction::Build)
            } else {
                commands::build::run_with(release, force)
            }
        }
        Command::Run { args, watch } => {
            if watch {
                commands::watch::run(commands::watch::WatchAction::Run)
            } else {
                commands::run::run(&args)
            }
        }
        Command::Test {
            filter,
            tag,
            exclude_tag,
            method,
            watch,
        } => {
            if watch {
                commands::watch::run(commands::watch::WatchAction::Test)
            } else {
                commands::test::run_filtered(filter.as_deref(), &tag, &exclude_tag, &method)
            }
        }
        Command::Add { coord, dev } => commands::add::run(&coord, dev),
        Command::Remove { coord } => commands::remove::run(&coord),
        Command::Install => commands::install::run(),
        Command::Clean => commands::clean::run(),
        Command::Fmt { check } => commands::fmt::run(check),
        Command::Check { warnings_as_errors } => commands::check::run(warnings_as_errors),
        Command::Import { path, force } => commands::import::run(path.as_deref(), force),
        Command::Publish { registry } => commands::publish::run(&registry),
    }
}
