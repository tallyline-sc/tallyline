// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Coverage of the bundled areas and typed message uses in the desktop sources.

use super::{Message, pack};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

#[test]
fn every_fluent_area_is_bundled_once() -> io::Result<()> {
    let languages = Path::new(env!("CARGO_MANIFEST_DIR")).join("languages");
    for (tag, bundled) in [("en-GB", pack::ENGLISH), ("de-DE", pack::GERMAN)] {
        let mut files = Vec::new();
        for entry in fs::read_dir(languages.join(tag))? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "ftl") {
                files.push(fs::read_to_string(path)?);
            }
        }
        let mut included = bundled.to_vec();
        included.sort_unstable();
        files.sort_unstable();
        assert!(
            files == included,
            "{tag} Fluent files differ from the bundle"
        );
    }
    Ok(())
}

#[test]
fn every_id_has_a_typed_use_outside_the_contract_and_tests() -> io::Result<()> {
    let mut used = BTreeSet::new();
    consumers(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut used,
    )?;
    let unused: Vec<_> = Message::ALL
        .iter()
        .filter(|message| !used.contains(&format!("{message:?}")))
        .map(|message| message.id())
        .collect();
    assert!(unused.is_empty(), "unused messages: {unused:?}");
    Ok(())
}

fn consumers(directory: &Path, used: &mut BTreeSet<String>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path.file_stem().is_some_and(|stem| stem == "tests") {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            consumers(&path, used)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            typed_uses(&fs::read_to_string(path)?, used);
        }
    }
    Ok(())
}

// The compiler checks each qualified variant. The generated ALL list alone also
// constructs every variant, so the dead-code lint cannot identify unused labels.
fn typed_uses(source: &str, used: &mut BTreeSet<String>) {
    let mut alias = false;
    for line in source.lines().map(str::trim) {
        if line.starts_with("mod tests {") {
            break;
        }
        alias |= line == "use Message as M;";
        for code in line.split('"').step_by(2) {
            let (code, comment) = code
                .split_once("//")
                .map_or((code, false), |(code, _)| (code, true));
            for token in
                code.split(|ch: char| !ch.is_ascii_alphanumeric() && !matches!(ch, '_' | ':'))
            {
                let Some((name, variant)) = token.rsplit_once("::") else {
                    continue;
                };
                if name == "Message" || (alias && name == "M") {
                    used.insert(variant.to_owned());
                }
            }
            if comment {
                break;
            }
        }
    }
}

#[test]
fn declarations_comments_strings_and_test_only_mentions_are_not_consumers() {
    let mut used = BTreeSet::new();
    typed_uses(
        r#"
        Unused => "unused",
        // Message::Comment
        call("Message::String", Message::Visible);
        use Message as M;
        call(M::Alias); // Message::Trailing
        #[cfg(test)]
        mod tests {
            call(Message::Fixture);
        }
        "#,
        &mut used,
    );
    assert_eq!(
        used,
        BTreeSet::from(["Visible".to_owned(), "Alias".to_owned()])
    );
}
