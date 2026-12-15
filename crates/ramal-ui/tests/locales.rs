//! The files of texts (#19): Spanish has the keys of English, no more and
//! no less, with the same gaps, and the code uses keys that exist.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ramal_ui::i18n::messages;

fn texts(locale: &str) -> BTreeMap<String, String> {
    let all: BTreeMap<_, _> = messages(locale).into_iter().collect();
    assert!(!all.is_empty(), "no texts for {locale}");
    all
}

/// The names between `%{` and `}`.
fn gaps(text: &str) -> BTreeSet<&str> {
    text.split("%{")
        .skip(1)
        .map(|rest| rest.split_once('}').expect("a closed gap").0)
        .collect()
}

/// Every string literal of `code` that looks like a key (`area.name`).
fn literals(code: &str) -> impl Iterator<Item = &str> {
    code.split('"').filter(|s| {
        s.contains('.')
            && s.split('.').all(|part| {
                !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            })
    })
}

fn sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else {
            let code = std::fs::read_to_string(path).unwrap();
            for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
}

#[test]
fn spanish_has_the_keys_of_english() {
    let (en, es) = (texts("en"), texts("es"));
    let missing: Vec<_> = en.keys().filter(|k| !es.contains_key(*k)).collect();
    let extra: Vec<_> = es.keys().filter(|k| !en.contains_key(*k)).collect();
    assert!(missing.is_empty(), "missing in es.yml: {missing:?}");
    assert!(extra.is_empty(), "only in es.yml: {extra:?}");
}

#[test]
fn each_text_has_the_same_gaps_in_both_languages() {
    let es = texts("es");
    for (key, text) in texts("en") {
        let other = es.get(&key).unwrap_or(&text);
        assert!(!text.is_empty() && !other.is_empty(), "{key} is empty");
        assert_eq!(gaps(&text), gaps(other), "{key}");
    }
}

#[test]
fn the_code_uses_every_key_and_no_other() {
    let en = texts("en");
    // `t_count!` adds these.
    let base = |k: &str| {
        let k = k.strip_suffix(".one").or(k.strip_suffix(".other"));
        k.map(str::to_string)
    };
    let known: BTreeSet<String> = en
        .keys()
        .map(|k| base(k).unwrap_or_else(|| k.clone()))
        .collect();
    for k in &known {
        if !en.contains_key(k) {
            for form in ["one", "other"] {
                assert!(en.contains_key(&format!("{k}.{form}")), "{k}.{form}");
            }
        }
    }
    let areas: BTreeSet<&str> = known.iter().filter_map(|k| k.split('.').next()).collect();

    let mut code = String::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut code,
    );
    let used: BTreeSet<String> = literals(&code)
        .filter(|k| areas.contains(k.split('.').next().unwrap()))
        .map(str::to_string)
        .collect();
    let unknown: Vec<_> = used.difference(&known).collect();
    let unused: Vec<_> = known.difference(&used).collect();
    assert!(unknown.is_empty(), "not in en.yml: {unknown:?}");
    assert!(unused.is_empty(), "used nowhere: {unused:?}");
}
