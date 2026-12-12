# .cargo

`config.toml` defines `cargo xtask` with `--locked`. Cargo forces `AWS_LC_SYS_USE_SYSTEM=0` both globally and under the two supported AMD64 target suffixes. The AWS-LC builder checks the target setting first. Both use the vendored library (ADR-0006). `rust-toolchain.toml` pins the toolchain. The root `Cargo.toml` and `clippy.toml` define lints.
