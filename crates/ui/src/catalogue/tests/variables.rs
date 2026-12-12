// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fluent parameter contracts for bundled translations and source comments.

use super::{Message, pack};
use fluent_syntax::ast::{
    CallArguments, Entry, Expression, InlineExpression, Pattern, PatternElement,
};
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
            let mut variables = Variables::new();
            pattern(
                message.value.as_ref().expect("message value"),
                &mut variables,
            );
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

fn pattern(value: &Pattern<&'static str>, variables: &mut Variables) {
    for element in &value.elements {
        if let PatternElement::Placeable { expression } = element {
            expression_variables(expression, variables);
        }
    }
}

fn expression_variables(value: &Expression<&'static str>, variables: &mut Variables) {
    match value {
        Expression::Inline(item) => inline(item, variables),
        Expression::Select { selector, variants } => {
            inline(selector, variables);
            for variant in variants {
                pattern(&variant.value, variables);
            }
        }
    }
}

fn inline(item: &InlineExpression<&'static str>, variables: &mut Variables) {
    match item {
        InlineExpression::VariableReference { id } => {
            variables.insert(id.name);
        }
        InlineExpression::Placeable { expression } => expression_variables(expression, variables),
        InlineExpression::FunctionReference { arguments, .. }
        | InlineExpression::TermReference {
            arguments: Some(arguments),
            ..
        } => {
            argument_variables(arguments, variables);
        }
        InlineExpression::StringLiteral { .. }
        | InlineExpression::NumberLiteral { .. }
        | InlineExpression::MessageReference { .. }
        | InlineExpression::TermReference {
            arguments: None, ..
        } => {}
    }
}

fn argument_variables(arguments: &CallArguments<&'static str>, variables: &mut Variables) {
    for item in &arguments.positional {
        inline(item, variables);
    }
    for named in &arguments.named {
        inline(&named.value, variables);
    }
}
