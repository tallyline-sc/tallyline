// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows-only installer helper admission before protected fixture access.

use crate::hashlist;
use crate::package;
use crate::scratch::Scratch;
use serde_json::{Value, json};
use std::fs;

const HELPER: &str = "installer/tallyline-msi-path.exe";
const WINDOWS: &str = "x86_64-pc-windows-msvc";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const PE: usize = 0x80;
const OPTIONAL: usize = PE + 24;
const IMPORT: usize = 0x240;

fn gui_image(library: &str) -> Vec<u8> {
    let mut image = vec![0; 0x400];
    image[..2].copy_from_slice(b"MZ");
    image[60..64].copy_from_slice(&u32::try_from(PE).expect("fixture offset").to_le_bytes());
    image[PE..PE + 4].copy_from_slice(b"PE\0\0");
    image[PE + 4..PE + 6].copy_from_slice(&0x8664_u16.to_le_bytes());
    image[PE + 6] = 1;
    image[PE + 20] = 240;
    image[PE + 22] = 0x22;
    image[OPTIONAL..OPTIONAL + 2].copy_from_slice(&0x20b_u16.to_le_bytes());
    image[OPTIONAL + 68] = 2;
    image[OPTIONAL + 108] = 16;
    let section = OPTIONAL + 240;
    for (offset, value) in [
        (OPTIONAL + 16, 0x1000_u32),
        (OPTIONAL + 32, 0x1000),
        (OPTIONAL + 36, 0x200),
        (OPTIONAL + 56, 0x2000),
        (OPTIONAL + 60, 0x200),
        (OPTIONAL + 120, 0x1040),
        (OPTIONAL + 124, 40),
        (section + 8, 0x200),
        (section + 12, 0x1000),
        (section + 16, 0x200),
        (section + 20, 0x200),
        (section + 36, 0x6000_0020),
        (IMPORT, 0x1100),
        (IMPORT + 12, 0x1080),
        (IMPORT + 16, 0x1110),
    ] {
        image[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    image[0x280..0x280 + library.len()].copy_from_slice(library.as_bytes());
    image
}

fn record(image: &[u8]) -> Value {
    json!({"path": HELPER, "role": "installer", "mode": 0o755, "sha256": hashlist::sha256_hex(image)})
}

fn refusal(directory: &Scratch, target: &str, files: &[Value]) -> String {
    let manifest = json!({
        "schema_version": 3,
        "target": target,
        "version": "1.2.3",
        "files": files,
        "source_archive": null,
        "build_identity": null,
    });
    let text = manifest.to_string();
    directory.write("package-manifest.json", &text);
    let seal = hashlist::sha256_hex(text.as_bytes());
    let fixture = directory.path().join("absent-fixture");
    let error = package::inject_fixture(directory.path(), &seal, &fixture)
        .expect_err("the deliberately incomplete stage must never reach fixture insertion");
    assert!(
        !directory
            .path()
            .join("payload/tallyline-app-token")
            .exists()
    );
    error.to_string()
}

fn stage() -> Scratch {
    let directory = Scratch::new();
    directory.write("tools/unapproved", "stand-in for the packaging tool");
    directory
}

#[test]
fn r_nf_2_q_installers__only_windows_requires_a_distinct_msi_path_helper() {
    let directory = stage();
    let image = gui_image("KERNEL32.dll");
    let files = [record(&image)];
    let missing = refusal(&directory, WINDOWS, &[]);
    assert!(missing.contains("MSI path helper"), "{missing}");
    let absent = refusal(&directory, WINDOWS, &files);
    assert!(absent.contains("MSI path helper"), "{absent}");
    directory.write(HELPER, "");
    fs::write(directory.path().join(HELPER), &image).expect("write fixture");
    for (target, entries) in [(WINDOWS, &files[..]), (LINUX, &[][..])] {
        let next = refusal(&directory, target, entries);
        assert!(next.contains("approved packaging tool"), "{next}");
    }
    assert!(refusal(&directory, LINUX, &files).contains("invalid sealed file role"));
    let mut wrong_mode = record(&image);
    wrong_mode["mode"] = json!(0o644);
    assert!(refusal(&directory, WINDOWS, &[wrong_mode]).contains("MSI path helper"));
    for (key, value) in [
        ("path", json!("payload/tallyline-msi-path.exe")),
        ("path", json!("installer/other.exe")),
        ("role", json!("helper")),
        ("role", json!("payload")),
    ] {
        let mut wrong = record(&image);
        wrong[key] = value;
        assert!(refusal(&directory, WINDOWS, &[wrong]).contains("invalid sealed file role"));
    }
}

#[test]
fn r_sec_8_r_nf_2_q_installers__msi_path_helper_is_sealed_before_token_access() {
    let directory = stage();
    let image = gui_image("kernel32.dll");
    let mut altered = image.clone();
    altered[0x201] = 1;
    directory.write(HELPER, "");
    fs::write(directory.path().join(HELPER), altered).expect("alter fixture");
    let message = refusal(&directory, WINDOWS, &[record(&image)]);
    assert!(message.contains("MSI path helper"), "{message}");
}

#[test]
fn r_nf_13_r_nf_2_q_installers__msi_path_helper_needs_an_amd64_gui_image_without_crt_imports() {
    let directory = stage();
    directory.write(HELPER, "");
    let reject = |image: &[u8]| {
        fs::write(directory.path().join(HELPER), image).expect("write PE fixture");
        let reason = refusal(&directory, WINDOWS, &[record(image)]);
        assert!(reason.contains("MSI path helper"), "{reason}");
    };
    for library in [
        "VCRUNTIME140.dll",
        "MSVCP140_1.dll",
        "ucrtbase.dll",
        "Api-Ms-Win-Crt-Heap-L1-1-0.dll",
        "api-ms-win-core-synch-l1-2-1.dll",
        "kernel32.dll.other",
        "unapproved.dll",
    ] {
        reject(&gui_image(library));
    }
    for (byte, value) in [
        (63, 0xff),
        (PE + 4, 0xaa),
        (PE + 6, 0),
        (PE + 23, 0x20),
        (OPTIONAL, 0),
        (OPTIONAL + 68, 3),
        (OPTIONAL + 108, 0),
        (OPTIONAL + 120 + 3, 0xff),
        (OPTIONAL + 112 + 13 * 8, 1),
        (OPTIONAL + 240 + 23, 0xff),
        (IMPORT + 12 + 3, 0xff),
        (IMPORT + 20, 1),
    ] {
        let mut image = gui_image("kernel32.dll");
        image[byte] = value;
        reject(&image);
    }
    let mut second_import = gui_image("kernel32.dll");
    second_import[OPTIONAL + 124] = 60;
    second_import.copy_within(IMPORT..IMPORT + 20, IMPORT + 20);
    second_import[IMPORT + 32] = 0xc0;
    second_import[0x2c0..0x2cc].copy_from_slice(b"UCRTBASE.dll");
    reject(&second_import);
    reject(&gui_image("kernel32.dll")[..IMPORT]);
}

#[test]
fn msi_path_helper_accepts_the_system_imports_of_the_static_build() {
    let directory = stage();
    directory.write(HELPER, "");
    for name in [
        "bcryptprimitives.dll",
        "advapi32.dll",
        "kernel32.dll",
        "user32.dll",
        "ktmw32.dll",
        "KERNEL32.dll",
        "ntdll.dll",
        "api-ms-win-core-synch-l1-2-0.dll",
    ] {
        let image = gui_image(name);
        fs::write(directory.path().join(HELPER), &image).expect("write static PE fixture");
        let reason = refusal(&directory, WINDOWS, &[record(&image)]);
        assert!(
            reason.contains("approved packaging tool"),
            "{name}: {reason}"
        );
    }
}

#[cfg(unix)]
#[test]
fn msi_path_helper_refuses_linked_parents_and_files() {
    use std::os::unix::fs::symlink;

    let image = gui_image("kernel32.dll");
    for (source, link) in [
        ("private", "installer"),
        ("private/tallyline-msi-path.exe", HELPER),
    ] {
        let directory = stage();
        let root = directory.path();
        fs::create_dir(root.join("private")).expect("private fixture directory");
        fs::write(root.join("private/tallyline-msi-path.exe"), &image).expect("private fixture");
        let link = root.join(link);
        fs::create_dir_all(link.parent().expect("link parent")).expect("create link parent");
        symlink(root.join(source), link).expect("fixture symlink");
        let message = refusal(&directory, WINDOWS, &[record(&image)]);
        assert!(message.contains("MSI path helper"), "{message}");
    }
}
