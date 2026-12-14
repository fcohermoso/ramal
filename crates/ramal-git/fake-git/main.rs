//! Test double for the git executable (see Cargo.toml). A copy named
//! `fake-git-X.Y.Z` reports version X.Y.Z.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy().into_owned();
        let stem = name.strip_suffix(".exe").unwrap_or(&name);
        let v = stem.strip_prefix("fake-git-").unwrap_or("2.31.0");
        println!("git version {v}");
        return;
    }
    for key in ["LC_ALL", "LANGUAGE", "GIT_TERMINAL_PROMPT"] {
        match std::env::var(key) {
            Ok(v) => println!("{key}={v}"),
            Err(_) => println!("{key} unset"),
        }
    }
    println!("args={}", args.join(" "));
}
