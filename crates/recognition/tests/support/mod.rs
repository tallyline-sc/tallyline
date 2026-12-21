// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded, deterministic property checks with no persistence.

use proptest::test_runner::{Config, RngAlgorithm, RngSeed, TestRng, TestRunner};

pub(super) fn property_runner() -> TestRunner {
    const SEED: [u8; 16] = [0x90, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    let config = Config {
        cases: 256,
        max_local_rejects: 1024,
        max_global_rejects: 1024,
        max_flat_map_regens: 1024,
        failure_persistence: None,
        source_file: None,
        test_name: None,
        max_shrink_time: 1000,
        max_shrink_iters: 1024,
        max_default_size_range: 100,
        result_cache: proptest::test_runner::noop_result_cache,
        verbose: 0,
        rng_algorithm: RngAlgorithm::XorShift,
        rng_seed: RngSeed::Fixed(144),
        ..Config::default()
    };
    TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::XorShift, &SEED))
}
