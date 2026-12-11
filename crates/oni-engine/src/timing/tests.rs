//! The log: a panic written to it, and no private name in it.

use super::*;

const CHILD: &str = "ONI_TIMING_CHILD";
const PRIVATE: &str = "cannot read /Volumes/Archive Perso/Mariage, juin (Julie)/L'été.nef: denied (os 13)";

/// This binary run again on one check, the log at `log`, `how` telling the child what to do.
fn child(how: &str, log: &Path) -> (std::process::Output, String) {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "timing::tests::the_child", "--nocapture", "--test-threads=1"])
        .env(CHILD, how)
        .env("ONI_TIMING_LOG", log)
        .output()
        .unwrap();
    (out, std::fs::read_to_string(log).unwrap_or_default())
}

/// The other half of the checks below; it does nothing in a run of its own.
#[test]
fn the_child() {
    let (Some(how), Some(log)) = (std::env::var_os(CHILD), std::env::var_os("ONI_TIMING_LOG")) else { return };
    open_file(Path::new(&log)).unwrap();
    match how.to_str() {
        Some("hooked") => keep_panics(),
        Some("private") => {
            line(PRIVATE);
            shown("status", &format!("{} connected", oni_i18n::named("Pixel de Jean")));
            line(&format!("{}: not saved", oni_i18n::named("Noces 2025")));
            shown("Open", &format!("Not found: {}", oni_i18n::named("/Volumes/Archive Perso/Noces")));
            flush();
            std::process::exit(0);
        }
        _ => {}
    }
    panic!("the child's own panic");
}

#[test]
fn a_panic_is_written_to_the_log_and_still_said_on_stderr() {
    let dir = std::env::temp_dir().join(format!("oni-timing-panic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (out, log) = child("hooked", &dir.join("hooked.log"));
    assert!(!out.status.success());
    assert!(log.contains("panic on thread timing::tests::the_child") && log.contains("the child's own panic"), "{log}");
    assert!(log.contains("tests.rs:"), "the place is written: {log}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("the child's own panic") || String::from_utf8_lossy(&out.stderr).contains("the child's own panic"));
    // Twin: the same panic with the default hook alone leaves the log without it.
    let (out, log) = child("bare", &dir.join("bare.log"));
    assert!(!out.status.success());
    assert!(!log.contains("the child's own panic"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_log_file_itself_holds_no_path_and_no_marked_name() {
    let dir = std::env::temp_dir().join(format!("oni-timing-private-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (out, log) = child("private", &dir.join("private.log"));
    assert_eq!(out.status.code(), Some(0));
    for leak in ["Archive", "Mariage", "Julie", "été", "Pixel", "Noces"] {
        assert!(!log.contains(leak), "{leak} leaked: {log}");
    }
    for kept in ["cannot read <path>: denied (os 13)", "<name> connected", "<name>: not saved", "Not found: <name>"] {
        assert!(log.contains(kept), "{kept} lost: {log}");
    }
    // Twin: the same line left as it came would hold them all.
    assert!(["Archive", "Mariage", "Julie", "été"].iter().all(|leak| PRIVATE.contains(leak)));
    let _ = std::fs::remove_dir_all(&dir);
}
