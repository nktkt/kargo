//! Integration test for `kargo test <pattern>` (v0.3): class-name regex
//! filter (escaped substring) and `--tag` flag. Ignored by default; needs
//! kotlinc + java + network. Run via `-- --ignored`.

use std::process::Command;
use tempfile::tempdir;

fn kargo() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kargo"))
}

fn have_tool(name: &str) -> bool {
    Command::new(name)
        .arg("-version")
        .output()
        .map(|o| o.status.success() || !o.stderr.is_empty() || !o.stdout.is_empty())
        .unwrap_or(false)
}

const FOO_TEST: &str = r#"import org.junit.jupiter.api.Test
import kotlin.test.assertEquals

class FooTest {
    @Test fun foo_passes() { assertEquals(1, 1) }
}
"#;

const BAR_TEST: &str = r#"import org.junit.jupiter.api.Test
import kotlin.test.assertEquals

class BarTest {
    @Test fun bar_passes() { assertEquals(2, 2) }
}
"#;

#[test]
#[ignore = "requires kotlinc + java + network for JUnit"]
fn test_pattern_filters_by_classname_regex() {
    if !have_tool("kotlinc") || !have_tool("java") {
        eprintln!("skipping: kotlinc/java not on PATH");
        return;
    }

    let kargo_home = tempdir().expect("kargo_home tempdir");
    let work = tempdir().expect("work tempdir");

    // 1. Scaffold a project, then add two test classes.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(work.path())
        .args(["new", "app"])
        .output()
        .expect("spawn kargo new");
    assert!(out.status.success(), "kargo new failed");
    let proj = work.path().join("app");

    let test_dir = proj.join("src/test/kotlin");
    std::fs::create_dir_all(&test_dir).expect("mkdir src/test/kotlin");
    std::fs::write(test_dir.join("FooTest.kt"), FOO_TEST).expect("write FooTest.kt");
    std::fs::write(test_dir.join("BarTest.kt"), BAR_TEST).expect("write BarTest.kt");

    // 2. Resolve deps then run all tests; both classes should appear.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .arg("install")
        .output()
        .expect("spawn kargo install");
    assert!(out.status.success(), "kargo install failed");

    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .arg("test")
        .output()
        .expect("spawn kargo test");
    assert!(out.status.success(), "kargo test (all) failed");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(combined.contains("FooTest"), "FooTest missing:\n{combined}");
    assert!(combined.contains("BarTest"), "BarTest missing:\n{combined}");

    // 3. Pattern `Foo` — only FooTest runs.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .args(["test", "Foo"])
        .output()
        .expect("spawn kargo test Foo");
    assert!(out.status.success(), "kargo test Foo failed");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        combined.contains("FooTest"),
        "FooTest missing under pattern `Foo`:\n{combined}"
    );
    assert!(
        !combined.contains("BarTest"),
        "BarTest should be filtered out by pattern `Foo`:\n{combined}"
    );

    // 4. `--tag fast` — no @Tag("fast") tests in fixture, so 0 matches, exit 0.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .args(["test", "--tag", "fast"])
        .output()
        .expect("spawn kargo test --tag fast");
    assert!(out.status.success(), "kargo test --tag fast should exit 0");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        !combined.contains("FooTest") && !combined.contains("BarTest"),
        "no class should run under --tag fast:\n{combined}"
    );
}
