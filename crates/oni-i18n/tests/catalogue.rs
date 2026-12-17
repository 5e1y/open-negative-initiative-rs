//! The catalogues hold every text the app shows, in every language it speaks: each `tr`, `tr!`, `trc`, `trn` and
//! `marked` of the Rust that words the window. `scripts/i18n` adds the new ones.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const LANGUAGES: [&str; 2] = ["fr", "es"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

/// A quoted literal starting at `at` (on its opening quote): its text, its escapes read, and where it ends.
fn literal(source: &str, at: usize) -> Option<(String, usize)> {
    let bytes = source.as_bytes();
    if bytes.get(at) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = source[at + 1..].char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, at + 1 + i + 1)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                // A line's end escaped, as Rust reads it: the next line's leading spaces go with it.
                '\n' => {
                    while chars.clone().next().is_some_and(|(_, c)| c.is_whitespace()) {
                        chars.next();
                    }
                }
                'u' => {
                    let hex: String = chars.by_ref().map(|(_, c)| c).skip(1).take_while(|c| *c != '}').collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

fn skip_space(source: &str, mut at: usize) -> usize {
    while source[at..].starts_with(char::is_whitespace) {
        at += source[at..].chars().next().map_or(1, char::len_utf8);
    }
    at
}

/// One text and, for a plural, its English plural.
type Text = (String, Option<String>);

/// Every text a call named `call` gives, in order: `tr("…")`, `tr!("…"`, `trc("…", "…")`, `trn("…", "…"` and
/// `marked("…")`.
fn texts(source: &str, call: &str) -> Vec<Text> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = source[from..].find(call) {
        let start = from + found;
        from = start + call.len();
        // `tr(` must not end a longer name or a method, as `attr(` or `x.tr(` do.
        let before = source[..start].chars().last();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            continue;
        }
        let at = skip_space(source, from);
        let Some((one, end)) = literal(source, at) else { continue };
        let after = skip_space(source, end);
        // `trc("context", "text")`: the text keyed under its context, as the catalogue reads it.
        let next = || source[after..].strip_prefix(',').and_then(|rest| literal(source, skip_space(source, source.len() - rest.len())));
        let (one, many) = match call {
            "trc(" => (next().map_or(one.clone(), |(text, _)| format!("{one}{}{text}", po::CONTEXT)), None),
            "trn(" => (one, next().map(|(m, _)| m)),
            _ => (one, None),
        };
        out.push((one, many));
    }
    out
}

/// The source without its test items: each `#[cfg(test)]` and the item it marks, a module of checks or a helper only
/// they call, every other line kept.
fn untested(source: &str) -> String {
    const MARK: &str = "#[cfg(test)]";
    let (mut out, mut at, mut kept) = (String::new(), 0, 0);
    while at < source.len() {
        if source[at..].starts_with(MARK) {
            out.push_str(&source[kept..at]);
            at = item_end(source, at + MARK.len());
            kept = at;
        } else {
            at = past(source, at);
        }
    }
    out + &source[kept..]
}

/// Where the item from `at` ends: past its `;` or the brace closing its first, read through its brackets and literals;
/// at the brace closing what holds it, for an item last in a block.
fn item_end(source: &str, mut at: usize) -> usize {
    let mut depth = 0usize;
    while at < source.len() {
        match source.as_bytes()[at] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b'}' if depth <= 1 => return at + depth,
            b'}' => depth -= 1,
            b';' if depth == 0 => return at + 1,
            _ => {}
        }
        at = past(source, at);
    }
    source.len()
}

/// Where the code goes on from `at`: past a whole comment, string or character starting there, else past one character.
fn past(source: &str, at: usize) -> usize {
    let rest = &source[at..];
    let end = |from: usize, close: &str| source[from..].find(close).map_or(source.len(), |n| from + n + close.len());
    if rest.starts_with("//") {
        return end(at, "\n");
    }
    if rest.starts_with("/*") {
        return end(at + 2, "*/");
    }
    let unprefixed = rest.strip_prefix('b').unwrap_or(rest);
    if let Some(raw) = unprefixed.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        if raw[hashes..].starts_with('"') {
            return end(source.len() - raw.len() + hashes + 1, &format!("\"{}", "#".repeat(hashes)));
        }
    }
    let mut chars = rest.char_indices().skip(1);
    match rest.chars().next() {
        Some('"') => {
            while let Some((i, c)) = chars.next() {
                match c {
                    '\\' => _ = chars.next(),
                    '"' => return at + i + 1,
                    _ => {}
                }
            }
            source.len()
        }
        // A character, its escape read whole; else a lifetime's mark.
        Some('\'') => match (chars.next(), chars.next()) {
            (Some((_, '\\')), Some((i, _))) => end(at + i + 1, "'"),
            (Some((_, _)), Some((i, '\''))) => at + i + 1,
            _ => at + 1,
        },
        Some(c) => at + c.len_utf8(),
        None => source.len(),
    }
}

/// Every text of the sources, each once, in the order first met, with the files that use it.
fn sources() -> Vec<(Text, BTreeSet<String>)> {
    let root = root();
    let mut found: Vec<(Text, BTreeSet<String>)> = Vec::new();
    let mut add = |text: Text, file: &Path| {
        let name = file.strip_prefix(&root).unwrap_or(file).to_string_lossy().replace('\\', "/");
        match found.iter_mut().find(|(t, _)| t.0 == text.0) {
            Some((_, files)) => {
                files.insert(name);
            }
            None => found.push((text, BTreeSet::from([name]))),
        }
    };
    let mut rust = Vec::new();
    for dir in ["crates/oni-engine/src", "crates/oni-core/src", "crates/oni-library/src", "crates/oni-export/src", "crates/oni-params/src", "crates/oni-studio/src", "crates/oni-mobile-ffi/src"] {
        files(&root.join(dir), "rs", &mut rust);
    }
    for file in &rust {
        // A module's checks hold no text the app shows, but what follows a test-only item still does.
        let source = untested(&std::fs::read_to_string(file).unwrap());
        for call in ["tr(", "tr!(", "trc(", "trn(", "marked("] {
            texts(&source, call).into_iter().for_each(|t| add(t, file));
        }
    }
    found
}

/// The `{…}` places of a text, which its translation keeps.
fn places(text: &str) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        *out.entry(rest[open..open + close + 1].to_string()).or_default() += 1;
        rest = &rest[open + close + 1..];
    }
    out
}

fn quoted(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t");
    format!("\"{escaped}\"")
}

fn catalogue_path(language: &str) -> PathBuf {
    root().join(format!("crates/oni-i18n/lang/{language}/LC_MESSAGES/oni-ui.po"))
}

/// The catalogue rewritten on the sources: their texts in order, each translation kept, new ones empty.
fn written(texts: &[(Text, BTreeSet<String>)], old: &str) -> String {
    let header: String = old.split("\n\n").next().unwrap_or_default().to_string();
    let kept = entries(old);
    let mut out = header;
    out.push('\n');
    for ((one, many), files) in texts {
        out.push('\n');
        out.push_str(&format!("#: {}\n", files.iter().cloned().collect::<Vec<_>>().join(" ")));
        let (context, id) = one.split_once(po::CONTEXT).map_or((None, one.as_str()), |(c, t)| (Some(c), t));
        if let Some(context) = context {
            out.push_str(&format!("msgctxt {}\n", quoted(context)));
        }
        out.push_str(&format!("msgid {}\n", quoted(id)));
        let forms = kept.get(one).cloned().unwrap_or_default();
        match many {
            Some(many) => {
                out.push_str(&format!("msgid_plural {}\n", quoted(many)));
                for i in 0..2 {
                    out.push_str(&format!("msgstr[{i}] {}\n", quoted(forms.get(i).map_or("", String::as_str))));
                }
            }
            None => out.push_str(&format!("msgstr {}\n", quoted(forms.first().map_or("", String::as_str)))),
        }
    }
    out
}

#[path = "../src/po.rs"]
mod po;

/// A catalogue's entries as the app reads them.
fn entries(po: &str) -> BTreeMap<String, Vec<String>> {
    po::parse(po).into_iter().collect()
}

#[test]
fn every_text_is_in_every_catalogue_and_keeps_its_places() {
    let texts = sources();
    assert!(texts.len() > 300, "the sources give {} texts: the extraction lost its calls", texts.len());
    let write = std::env::var_os("ONI_I18N_WRITE").is_some();
    let mut problems = Vec::new();
    for language in LANGUAGES {
        let path = catalogue_path(language);
        let old = std::fs::read_to_string(&path).unwrap();
        if write {
            std::fs::write(&path, written(&texts, &old)).unwrap();
        }
        let po = std::fs::read_to_string(&path).unwrap();
        let entries = entries(&po);
        let mut missing = 0;
        for ((one, many), _) in &texts {
            let forms = entries.get(one).cloned().unwrap_or_default();
            let wanted = if many.is_some() { 2 } else { 1 };
            if forms.len() < wanted || forms.iter().take(wanted).any(String::is_empty) {
                missing += 1;
                if missing <= 10 {
                    problems.push(format!("{language}: no translation for {one:?}"));
                }
                continue;
            }
            for (i, form) in forms.iter().take(wanted).enumerate() {
                let source = if i == 0 { one } else { many.as_ref().unwrap() };
                // A plural's singular may name its count in words, as "une photo" does.
                if places(form) != places(source) && !(many.is_some() && places(form).is_empty()) {
                    problems.push(format!("{language}: {form:?} does not keep the places of {source:?}"));
                }
            }
        }
        if missing > 10 {
            problems.push(format!("{language}: {missing} texts untranslated in all"));
        }
        let known: BTreeSet<&String> = texts.iter().map(|((one, _), _)| one).collect();
        let stale: Vec<&String> = entries.keys().filter(|k| !known.contains(k)).collect();
        if !stale.is_empty() {
            problems.push(format!("{language}: {} entries no source uses, first {:?}; run scripts/i18n", stale.len(), stale[0]));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_extraction_reads_rust_calls_and_skips_longer_names() {
    let rust = "trc(\"appearance\", \"Light\") tr(\"Light\")";
    assert_eq!(texts(rust, "trc("), vec![("appearance\u{4}Light".to_string(), None)], "Rust's context keys its text apart");
    assert_eq!(texts(rust, "tr("), vec![("Light".to_string(), None)], "a plain call takes no context");
    let written = written(&[(("appearance\u{4}Light".to_string(), None), BTreeSet::new())], "header\n\n");
    assert_eq!(entries(&written.replace("msgstr \"\"", "msgstr \"Clair\"")).get("appearance\u{4}Light"), Some(&vec!["Clair".to_string()]));
    let rust = r#"say(tr("Saved \u{2014} done")); let s = attr("no"); trn("{n} roll", "{n} rolls", n); x.str("no");"#;
    assert_eq!(texts(rust, "tr("), vec![("Saved \u{2014} done".to_string(), None)]);
    assert_eq!(texts(rust, "trn("), vec![("{n} roll".to_string(), Some("{n} rolls".to_string()))]);
    // Twin: a reader blind to the name before the call would take `attr("no")` as a text.
    assert!(!texts(rust, "tr(").iter().any(|(t, _)| t == "no"));
}

#[test]
fn a_test_item_is_skipped_alone_and_what_follows_it_is_read() {
    let rust = r##"
#[cfg(test)]
pub(crate) fn later(at: Vec<[u8; 2]>) -> &'static str { if at.is_empty() { "{" } else { '}'.to_string(); r#"}"# } }

pub fn write() { tr!("{file} cannot be read", file = f); }

#[cfg(test)]
mod tests;

fn shown() { trn("{n} roll", "{n} rolls", n); }

#[cfg(test)]
mod checks {
    fn check() { tr("Checked"); let s = "}"; }
}
"##;
    let read = untested(rust);
    assert_eq!(texts(&read, "tr!("), vec![("{file} cannot be read".to_string(), None)], "a text after a test helper is read:\n{read}");
    assert_eq!(texts(&read, "trn("), vec![("{n} roll".to_string(), Some("{n} rolls".to_string()))], "and one after a test module declared");
    assert!(texts(&read, "tr(").is_empty(), "a check's own text is not read: {read}");
    // Twin: the whole source past its first test mark, as a split there reads it, loses the helper's neighbours.
    let split = rust.split("#[cfg(test)]").next().unwrap_or_default();
    assert!(texts(split, "tr!(").is_empty(), "a reader stopping at the first mark misses the text after it");
    let last = "fn a() {\n    #[cfg(test)]\n    fn b() {}\n}\nfn c() { tr(\"After\"); }";
    assert_eq!(texts(&untested(last), "tr("), vec![("After".to_string(), None)], "an item last in a block ends with it");
}

#[test]
fn a_translation_must_keep_the_places_of_its_text() {
    assert_eq!(places("{n} photos in {roll}"), places("{roll} : {n} photos"));
    assert_ne!(places("{} photos"), places("photos"), "twin: a dropped place is seen");
}

#[test]
fn an_ellipsis_is_one_character() {
    let three = |text: &str| text.contains("...");
    let mut wrong: Vec<String> = sources().into_iter().filter(|((one, many), _)| three(one) || many.as_deref().is_some_and(three)).map(|((one, _), _)| one).collect();
    for language in LANGUAGES {
        let po = std::fs::read_to_string(catalogue_path(language)).unwrap();
        wrong.extend(entries(&po).into_values().flatten().filter(|t| three(t)).map(|t| format!("{language}: {t}")));
    }
    assert!(wrong.is_empty(), "three periods where the ellipsis belongs: {wrong:?}");
    // Twin: three periods are seen, the one character is not.
    assert!(three("Export...") && !three("Export…"));
}
