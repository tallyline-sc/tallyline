// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compare edited messages to one embedded British English resource without rendering them.

use super::template_issue::TemplateIssue;
use super::{Message, template_syntax};
use fluent_syntax::ast::{Entry, Pattern, Resource};
use fluent_syntax::parser;
use std::collections::{BTreeMap, BTreeSet};

/// One trusted template filename and its English message contract.
#[derive(Clone, Copy)]
pub struct TemplateArea {
    pub(super) name: &'static str,
    pub(super) source: &'static str,
}

impl TemplateArea {
    /// Maximum UTF-8 bytes accepted for one resource.
    pub const MAX_BYTES: u64 = template_syntax::MAX_BYTES as u64;

    /// Returns the filename from the embedded catalogue.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Checks the complete set of messages for this area without installing a translation.
    ///
    /// # Errors
    /// Reports the first invalid line, or the end of the file for absent messages.
    pub fn check(&self, source: &str) -> Result<(), TemplateIssue> {
        let expected = contract(self.source)?;
        let actual = messages(source)?;
        let mut seen = BTreeSet::new();
        for entry in actual.body {
            let item = match entry {
                Entry::Message(item) => item,
                Entry::Term(term) => {
                    return Err(TemplateIssue::Unsupported(line_of(source, term.id.name)));
                }
                Entry::Comment(_) | Entry::GroupComment(_) | Entry::ResourceComment(_) => continue,
                Entry::Junk { content } => {
                    return Err(TemplateIssue::Syntax(line_of(source, content)));
                }
            };
            let name = item.id.name;
            let position = || line_of(source, name);
            if !seen.insert(name) {
                return Err(TemplateIssue::Duplicate(position()));
            }
            let original = expected
                .get(name)
                .ok_or_else(|| TemplateIssue::Unknown(position()))?;
            if !item.attributes.is_empty() {
                return Err(TemplateIssue::Unsupported(position()));
            }
            let value = item
                .value
                .ok_or_else(|| TemplateIssue::Syntax(position()))?;
            if protected(name) && original != &value {
                return Err(TemplateIssue::Protected(position()));
            }
            let names = template_syntax::variables(&value)
                .ok_or_else(|| TemplateIssue::Unsupported(position()))?;
            if Some(names) != template_syntax::variables(original) {
                return Err(TemplateIssue::Variables(position()));
            }
        }
        let notices = [Message::FanKitTrademark.id(), Message::FanKitAgreement.id()];
        if let Some(&name) = expected
            .keys()
            .find(|&&name| !seen.contains(name) && !notices.contains(&name))
        {
            return Err(TemplateIssue::Missing(source.lines().count().max(1), name));
        }
        Ok(())
    }
}

fn protected(name: &str) -> bool {
    Message::ALL
        .iter()
        .any(|id| id.protected() && id.id() == name)
}

fn line_of(source: &str, name: &str) -> usize {
    let offset = name.as_ptr().addr().saturating_sub(source.as_ptr().addr());
    line_at(source, offset)
}

fn line_at(source: &str, offset: usize) -> usize {
    source.bytes().take(offset).filter(|&b| b == b'\n').count() + 1
}

fn messages(source: &str) -> Result<Resource<&str>, TemplateIssue> {
    template_syntax::preflight(source)?;
    parser::parse(source).map_err(|(_, errors)| {
        TemplateIssue::Syntax(
            errors
                .first()
                .map_or(1, |error| line_at(source, error.pos.start)),
        )
    })
}

fn contract(
    source: &'static str,
) -> Result<BTreeMap<&'static str, Pattern<&'static str>>, TemplateIssue> {
    let mut expected = BTreeMap::new();
    for entry in messages(source)?.body {
        let Entry::Message(item) = entry else {
            return Err(TemplateIssue::Unsupported(1));
        };
        let value = item.value.ok_or(TemplateIssue::Syntax(1))?;
        expected.insert(item.id.name, value);
    }
    Ok(expected)
}
