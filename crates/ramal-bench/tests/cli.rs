use std::process::Command;

const BENCH: &str = env!("CARGO_BIN_EXE_ramal-bench");

#[test]
fn reports_times_and_model_memory_and_passes_within_budget() {
    let out = Command::new(BENCH)
        .args(["--commits", "3000"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for needle in [
        "| commits | 3000 |",
        "primera página",
        "historial completo",
        "memoria del modelo",
        "presupuesto",
        "dentro del presupuesto",
    ] {
        assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
    }
}

#[test]
fn fails_when_the_model_exceeds_the_budget() {
    let out = Command::new(BENCH)
        .args(["--commits", "500", "--budget-bytes", "1000"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("supera el presupuesto"), "{text}");
}
