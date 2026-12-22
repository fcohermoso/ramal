//! PROTOTYPE ONLY (#157, branch proto/msix): never merged.
//!
//! `ramal --diag-package <report>` writes to `<report>` what the packaged
//! copy sees: its package identity, where its writes under AppData land,
//! whether a child (itself and git, started like Ramal starts git) keeps the
//! identity, and whether git reaches the network from inside the package.
//! `ramal --diag-child <report>` is the child half.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const FLAG: &str = "--diag-package";
pub const CHILD: &str = "--diag-child";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentPackageFullName(len: *mut u32, name: *mut u16) -> i32;
    fn GetCurrentPackageFamilyName(len: *mut u32, name: *mut u16) -> i32;
}

type Getter = unsafe extern "system" fn(*mut u32, *mut u16) -> i32;

fn call(f: Getter) -> String {
    let mut len = 0u32;
    // SAFETY: a null buffer with length 0 only asks for the length.
    let rc = unsafe { f(&mut len, std::ptr::null_mut()) };
    if rc != 122 {
        // 15700 = APPMODEL_ERROR_NO_PACKAGE
        return format!("error {rc}");
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: buf holds len u16s, as the first call asked.
    let rc = unsafe { f(&mut len, buf.as_mut_ptr()) };
    if rc != 0 {
        return format!("error {rc}");
    }
    String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize])
}

fn identity(out: &mut String, who: &str) {
    let _ = writeln!(out, "[{who}] exe = {:?}", std::env::current_exe().ok());
    let _ = writeln!(out, "[{who}] package_full_name = {}", call(GetCurrentPackageFullName));
    let _ = writeln!(out, "[{who}] package_family_name = {}", call(GetCurrentPackageFamilyName));
    let _ = writeln!(out, "[{who}] APPDATA = {:?}", std::env::var_os("APPDATA"));
    let _ = writeln!(out, "[{who}] LOCALAPPDATA = {:?}", std::env::var_os("LOCALAPPDATA"));
}

fn ramal_dir() -> PathBuf {
    ramal_core::settings::SettingsFile::default_location()
        .map(|s| s.path().parent().unwrap().to_path_buf())
        .unwrap_or_default()
}

fn write_new(out: &mut String, who: &str, path: &Path, text: &str) {
    let r = std::fs::create_dir_all(path.parent().unwrap()).and_then(|()| std::fs::write(path, text));
    let _ = writeln!(out, "[{who}] write new {} -> {r:?}", path.display());
}

/// Like `SettingsFile::save`: a new `.tmp`, renamed over the file.
fn save_like_settings(out: &mut String, path: &Path, text: &str) {
    let tmp = path.with_extension("txt.tmp");
    let r = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path));
    let _ = writeln!(out, "[main] tmp+rename {} -> {r:?}", path.display());
    let back = std::fs::read_to_string(path);
    let _ = writeln!(out, "[main] read back {} = {back:?}", path.display());
}

fn finish(report: &Path, out: &str) -> i32 {
    match std::fs::File::create(report).and_then(|mut f| f.write_all(out.as_bytes())) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

pub fn run_child(report: &Path) -> i32 {
    let mut out = String::new();
    identity(&mut out, "child-ramal");
    write_new(&mut out, "child-ramal", &ramal_dir().join("diag-child-ramal.txt"), "child");
    finish(report, &out)
}

pub fn run(report: &Path) -> i32 {
    let mut out = String::new();
    identity(&mut out, "main");
    let dir = ramal_dir();
    let _ = writeln!(out, "[main] config dir = {}", dir.display());
    let existing = dir.join("diag-existing.txt");
    let _ = writeln!(out, "[main] existing before = {:?}", std::fs::read_to_string(&existing));
    write_new(&mut out, "main", &dir.join("diag-new.txt"), "new from package");
    save_like_settings(&mut out, &existing, "renamed from package");

    // A child: Ramal itself, started with std::process::Command.
    let child_report = report.with_extension("child.txt");
    let r = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg(CHILD)
            .arg(&child_report)
            .status()
    });
    let _ = writeln!(out, "[main] child ramal status = {r:?}");
    let _ = writeln!(out, "{}", std::fs::read_to_string(&child_report).unwrap_or_default());

    // Integrity level of this process (whoami is a child; it inherits the token).
    let r = std::process::Command::new("whoami").args(["/groups", "/fo", "list"]).output();
    if let Ok(o) = r {
        let text = String::from_utf8_lossy(&o.stdout);
        for l in text.lines().filter(|l| l.contains("Mandatory Label")) {
            let _ = writeln!(out, "[main] integrity: {}", l.trim());
        }
    }
    // A child that is not in the package: does it get the identity?
    let ps = "try { [Windows.ApplicationModel.Package,Windows.ApplicationModel,ContentType=WindowsRuntime]::Current.Id.FullName } catch { 'sin paquete: ' + $_.Exception.Message }";
    let r = std::process::Command::new("powershell").args(["-NoProfile", "-Command", ps]).output();
    let _ = writeln!(out, "[child-powershell] package = {:?}", r.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()));

    // git, started like Ramal starts it.
    match ramal_git::Git::locate(None) {
        Err(e) => {
            let _ = writeln!(out, "[git] locate failed: {e}");
        }
        Ok(git) => {
            let _ = writeln!(out, "[git] path = {} version = {:?}", git.path().display(), git.version());
            let mut run = |label: &str, args: &[&str]| {
                let mut cmd = git.command(None);
                cmd.args(args);
                let r = cmd.output();
                match r {
                    Ok(o) => {
                        let _ = writeln!(
                            out,
                            "[git] {label}: {} stdout={:?} stderr={:?}",
                            o.status,
                            String::from_utf8_lossy(&o.stdout).trim(),
                            String::from_utf8_lossy(&o.stderr).trim()
                        );
                    }
                    Err(e) => {
                        let _ = writeln!(out, "[git] {label}: spawn error {e}");
                    }
                }
            };
            let cfg = dir.join("diag-child-git.txt");
            let cfg = cfg.to_string_lossy().into_owned();
            run("config --file (new file in AppData\\Ramal)", &["config", "--file", &cfg, "diag.x", "1"]);
            run("credential-manager --version", &["credential-manager", "--version"]);
            run("ls-remote https", &["ls-remote", "https://github.com/fcohermoso/ramal.git", "HEAD"]);
            run("config --show-origin credential.helper", &["config", "--show-origin", "--get-all", "credential.helper"]);
            // git's own child: an alias runs a shell that writes a new file.
            let sh_target = dir.join("diag-grandchild-sh.txt");
            let sh_target = sh_target.to_string_lossy().replace('\\', "/");
            let alias = format!("alias.diagsh=!echo grandchild > '{sh_target}'");
            run("alias !sh writes AppData", &["-c", &alias, "diagsh"]);
        }
    }

    let _ = writeln!(out, "[main] after: dir listing (as the package sees it):");
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let _ = writeln!(out, "  {}", e.file_name().to_string_lossy());
        }
    }
    finish(report, &out)
}
