use anyhow::{Context, Result};
use notify::RecursiveMode;
use notify_debouncer_mini::new_debouncer;
use std::env;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use crate::status;

#[derive(Debug, Clone, Copy)]
pub enum WatchAction {
    Build,
    Run,
    Test,
}

pub fn run(action: WatchAction) -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest_path = cwd.join("kargo.toml");
    if !manifest_path.exists() {
        anyhow::bail!("not inside a kargo package (no kargo.toml)");
    }

    let building = Arc::new(AtomicBool::new(false));

    // Initial build.
    building.store(true, Ordering::SeqCst);
    if let Err(e) = run_action(action) {
        status::error(format!("{e:#}"));
    }
    building.store(false, Ordering::SeqCst);

    status::line(
        "Watching",
        console::Color::Cyan,
        "for changes (Ctrl-C to stop)",
    );

    let (tx, rx) = mpsc::channel();
    let mut debouncer =
        new_debouncer(Duration::from_millis(300), tx).context("creating file watcher")?;

    let mut watch_paths: Vec<PathBuf> = Vec::new();
    for sub in ["src/main/kotlin", "src/test/kotlin"] {
        let p = cwd.join(sub);
        if p.exists() {
            debouncer
                .watcher()
                .watch(&p, RecursiveMode::Recursive)
                .with_context(|| format!("watching {}", p.display()))?;
            watch_paths.push(p);
        }
    }
    // Watch only kargo.toml — kargo.lock is rewritten by `install` itself,
    // which would create an infinite watch→build→install→watch loop.
    debouncer
        .watcher()
        .watch(&manifest_path, RecursiveMode::NonRecursive)
        .ok();

    for events in rx.iter() {
        // Skip events that arrived during a previous build.
        if building.load(Ordering::SeqCst) {
            continue;
        }
        match events {
            Ok(_batch) => {
                building.store(true, Ordering::SeqCst);
                if let Err(e) = run_action(action) {
                    status::error(format!("{e:#}"));
                }
                // Drain self-induced events (.kotlin_module files, lockfile rewrites
                // by install) before re-arming the watcher.
                while rx.try_recv().is_ok() {}
                building.store(false, Ordering::SeqCst);

                status::line(
                    "Watching",
                    console::Color::Cyan,
                    "for changes (Ctrl-C to stop)",
                );
            }
            Err(e) => {
                status::warn(format!("watcher error: {e:?}"));
            }
        }
    }
    Ok(())
}

fn run_action(action: WatchAction) -> Result<()> {
    match action {
        WatchAction::Build => super::build::run(false),
        WatchAction::Run => super::run::run(&[]),
        WatchAction::Test => super::test::run_filtered(None, &[], &[], &[]),
    }
}
