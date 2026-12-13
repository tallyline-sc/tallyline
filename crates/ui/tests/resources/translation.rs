// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Independent Fluent expectations for translated controls.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};

pub fn german(source: &str, id: &str, arguments: &[(&str, &str)]) -> Option<String> {
    let resource = FluentResource::try_new(source.to_owned()).ok()?;
    let mut bundle = FluentBundle::new(vec!["de-DE".parse().ok()?]);
    bundle.set_use_isolating(false);
    bundle.add_resource(resource).ok()?;
    let mut args = FluentArgs::new();
    for &(key, value) in arguments {
        args.set(key, value);
    }
    let mut errors = Vec::new();
    let value = bundle.format_pattern(bundle.get_message(id)?.value()?, Some(&args), &mut errors);
    errors.is_empty().then(|| value.into_owned())
}
