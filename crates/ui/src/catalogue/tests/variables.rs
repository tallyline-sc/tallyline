// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fluent parameter contracts for bundled translations and source comments.

use super::super::template_syntax;
use super::{Message, pack};
use fluent_syntax::ast::Entry;
use std::collections::{BTreeMap, BTreeSet};

type Variables = BTreeSet<&'static str>;

#[test]
fn each_translation_takes_the_parameters_documented_by_the_source() {
    let english = parameters("en-GB", pack::ENGLISH);
    let german = parameters("de-DE", pack::GERMAN);
    for &message in Message::ALL {
        let id = message.id();
        assert_eq!(english[id], german[id], "parameter mismatch for {id}");
        assert_eq!(message.dynamic(), !english[id].is_empty(), "{id}");
    }
}

fn parameters(tag: &str, sources: &[&'static str]) -> BTreeMap<&'static str, Variables> {
    let mut result = BTreeMap::new();
    for &source in sources {
        let resource = fluent_syntax::parser::parse(source).expect("bundled Fluent syntax");
        for entry in resource.body {
            let Entry::Message(message) = entry else {
                continue;
            };
            let id = message.id.name;
            let variables =
                template_syntax::variables(message.value.as_ref().expect("message value"))
                    .expect("supported variable syntax");
            if tag == "en-GB" {
                let comment = message.comment.expect("translator guidance");
                assert!(
                    comment.content.iter().any(|line| !line.trim().is_empty()),
                    "{id}"
                );
                let documented: Variables = comment
                    .content
                    .into_iter()
                    .flat_map(|line| {
                        line.split(|c: char| {
                            !c.is_ascii_alphanumeric() && !matches!(c, '$' | '_' | '-')
                        })
                    })
                    .filter_map(|word| word.strip_prefix('$'))
                    .collect();
                assert_eq!(documented, variables, "translator guidance for {id}");
            }
            assert!(
                result.insert(id, variables).is_none(),
                "{tag} duplicate {id}"
            );
        }
    }
    result
}
