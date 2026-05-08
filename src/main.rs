// v0.1: some structs hold fields that aren't yet read by code paths shipping in this
// release (e.g. ManagedDep::exclusions) but are populated for v0.2 wiring. Loosening
// the lint at the crate level keeps the public API forward-compatible.
#![allow(dead_code)]

use anyhow::Result;
use clap::{Parser, Subcommand};

mod cache;
mod commands;
mod coord;
mod kotlinc;
mod lockfile;
mod manifest;
mod pom;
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
        /// Optional filter on test names
        filter: Option<String>,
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
    Fmt,
    /// Lint sources
    Check,
    /// Publish the package to a registry
    Publish {
        /// Registry name configured in kargo.toml
        #[arg(long, default_value = "central")]
        registry: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::New { name, lib } => commands::new::run(&name, lib),
        Command::Init { lib } => commands::init::run(lib),
        Command::Build { release, watch } => {
            if watch {
                commands::watch::run(commands::watch::WatchAction::Build)
            } else {
                commands::build::run(release)
            }
        }
        Command::Run { args, watch } => {
            if watch {
                commands::watch::run(commands::watch::WatchAction::Run)
            } else {
                commands::run::run(&args)
            }
        }
        Command::Test { filter, watch } => {
            if watch {
                commands::watch::run(commands::watch::WatchAction::Test)
            } else {
                commands::test::run(filter.as_deref())
            }
        }
        Command::Add { coord, dev } => commands::add::run(&coord, dev),
        Command::Remove { coord } => commands::remove::run(&coord),
        Command::Install => commands::install::run(),
        Command::Clean => commands::clean::run(),
        Command::Fmt => commands::fmt::run(),
        Command::Check => commands::check::run(),
        Command::Publish { registry } => commands::publish::run(&registry),
    }
}
