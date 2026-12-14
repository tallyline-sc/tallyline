// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Limits for plain Fluent messages and nested variable selectors.

use super::template_issue::TemplateIssue;
use fluent_syntax::ast::{Expression, InlineExpression, Pattern, PatternElement, VariantKey};
use std::collections::BTreeSet;

pub(super) const MAX_BYTES: usize = 64 * 1024;
const MAX_LINES: usize = 2048;
const MAX_LINE_BYTES: usize = 4096;
const MAX_MESSAGES: usize = 512;
const MAX_EXPRESSIONS: usize = 512;
const MAX_DEPTH: usize = 8;

pub(super) fn preflight(source: &str) -> Result<(), TemplateIssue> {
    if source.len() > MAX_BYTES {
        return Err(TemplateIssue::Limit(1));
    }
    let mut depth = 0_usize;
    let mut expressions = 0;
    let mut messages = 0;
    let mut offset = 0;
    for (index, text) in source.split_inclusive('\n').enumerate() {
        let start = offset;
        offset += text.len();
        let text = text.strip_suffix('\n').unwrap_or(text);
        let text = text.strip_suffix('\r').unwrap_or(text);
        let line = index + 1;
        if line > MAX_LINES || text.len() > MAX_LINE_BYTES {
            return Err(TemplateIssue::Limit(line));
        }
        if depth == 0 && text.starts_with('#') {
            continue;
        }
        if text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '-') {
            messages += 1;
            if messages > MAX_MESSAGES {
                return Err(TemplateIssue::Limit(line));
            }
        }
        for (column, token) in text.match_indices(['{', '}']) {
            if token == "}" {
                depth = depth.checked_sub(1).ok_or(TemplateIssue::Syntax(line))?;
                continue;
            }
            expressions += 1;
            depth += 1;
            if depth > MAX_DEPTH || expressions > MAX_EXPRESSIONS {
                return Err(TemplateIssue::Limit(line));
            }
            if !source
                .get(start + column + 1..)
                .is_some_and(|tail| tail.trim_start_matches([' ', '\n', '\r']).starts_with('$'))
            {
                return Err(TemplateIssue::Unsupported(line));
            }
        }
    }
    Ok(())
}

pub(super) fn variables<'a>(pattern: &Pattern<&'a str>) -> Option<BTreeSet<&'a str>> {
    let mut names = BTreeSet::new();
    collect(pattern, &mut names)?;
    Some(names)
}

fn collect<'a>(pattern: &Pattern<&'a str>, names: &mut BTreeSet<&'a str>) -> Option<()> {
    for element in &pattern.elements {
        let PatternElement::Placeable { expression } = element else {
            continue;
        };
        let variable = match expression {
            Expression::Inline(item) => item,
            Expression::Select { selector, variants } => {
                if variants.iter().filter(|variant| variant.default).count() != 1 {
                    return None;
                }
                let mut keys = BTreeSet::new();
                for variant in variants {
                    let key = match variant.key {
                        VariantKey::Identifier { name } => name,
                        VariantKey::NumberLiteral { value } => value,
                    };
                    if !keys.insert(key) {
                        return None;
                    }
                    collect(&variant.value, names)?;
                }
                selector
            }
        };
        let InlineExpression::VariableReference { id } = variable else {
            return None;
        };
        names.insert(id.name);
    }
    Some(())
}
