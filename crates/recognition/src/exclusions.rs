// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Excluded output samples for remeasurement after rectification.

use std::fmt;

const BITS: usize = u8::BITS as usize;

#[derive(PartialEq)]
pub(crate) struct Exclusions(Vec<u8>);

impl Exclusions {
    pub(crate) fn new(pixels: usize) -> Option<Self> {
        let count = pixels.div_ceil(BITS);
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(count).ok()?;
        bytes.resize(count, 0);
        Some(Self(bytes))
    }

    pub(crate) fn exclude(&mut self, index: usize) -> Option<()> {
        *self.0.get_mut(index / BITS)? |= 1 << (index % BITS);
        Some(())
    }

    pub(crate) fn eligible(&self, index: usize) -> bool {
        self.0
            .get(index / BITS)
            .is_some_and(|byte| byte & (1 << (index % BITS)) == 0)
    }
}

impl fmt::Debug for Exclusions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exclusions").finish_non_exhaustive()
    }
}
