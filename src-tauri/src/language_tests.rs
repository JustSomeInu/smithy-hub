//! Every text of the app has a German entry in `frontend/de.js`, with the same
//! placeholders, and no entry is left over.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;

fn read(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn find(pattern: &str, text: &str) -> Vec<String> {
    Regex::new(pattern).unwrap().captures_iter(text).map(|c| c[1].to_string()).collect()
}

fn dictionary() -> BTreeMap<String, String> {
    let text = read("../frontend/de.js");
    let entry = Regex::new(r#"(?m)^  "([^"]*)": "([^"]*)",$"#).unwrap();
    let map: BTreeMap<_, _> = entry.captures_iter(&text).map(|c| (c[1].to_string(), c[2].to_string())).collect();
    assert_eq!(map.len(), text.lines().filter(|l| l.starts_with("  \"")).count(), "an entry is written differently or twice");
    map
}

/// Names of placeholders differ between Rust and JavaScript.
fn shape(text: &str) -> String {
    Regex::new(r"\{[^{}]*\}").unwrap().replace_all(text, "{}").into_owned()
}

fn used() -> BTreeSet<String> {
    let mut found = find(r#"\b[tN]\("([^"]*)""#, &read("../frontend/app.js"));
    let page = read("../frontend/index.html");
    let body = page.split_once("<body>").unwrap().1.replace("smithy<span class=\"dim\">/</span>hub", "");
    // Languages are named in themselves.
    let body = body.replace(">English<", "><").replace(">Deutsch<", "><");
    found.extend(find(r#"(?:title|aria-label)="([^"]+)""#, &body));
    found.extend(find(r">([^<>]*\p{L}[^<>]*)<", &body));
    // All systems, not only the one this runs on.
    for file in ["apps", "backup", "commands", "desktop", "error", "releases", "linux", "macos", "windows"] {
        let code = read(&format!("src/{file}.rs"));
        let code = code.split("#[cfg(test)]").next().unwrap().split("#[cfg(all(test").next().unwrap();
        found.extend(find(r#"Error::new\((?:format!\()?"([^"]*)""#, code));
    }
    found.iter().map(|s| shape(s.trim())).collect()
}

#[test]
fn german_is_complete() {
    let de = dictionary();
    let known: BTreeSet<String> = de.keys().map(|k| shape(k)).collect();
    let used = used();
    assert!(used.len() > 40);
    assert_eq!(used.difference(&known).collect::<Vec<_>>(), Vec::<&String>::new(), "without a German entry");
    assert_eq!(known.difference(&used).collect::<Vec<_>>(), Vec::<&String>::new(), "not used any more");
    let names = |s: &str| find(r"\{(\w+)\}", s).into_iter().collect::<BTreeSet<_>>();
    for (key, text) in de {
        assert_eq!(names(&key), names(&text), "{key}");
    }
}
