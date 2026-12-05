#![cfg(not(target_arch = "wasm32"))]

//! The license headers of the registry shaders, and the notices they point to.
//!
//! Line 1 of every registry shader is an SPDX line. Each outside copyright holder
//! that a header names has a `##` heading in THIRD_PARTY_NOTICES.md, and a shader
//! that holds a known outside constant names that constant's holder.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const REGISTRY: &str = "docs/website/public/shaders";
const NOTICES: &str = "THIRD_PARTY_NOTICES.md";
const SPDX: &str = "// SPDX-License-Identifier: ";

/// Holders whose code is FragmentColor's own and needs no notice.
const OWN: [&str; 2] = ["FragmentColor", "Vista Tech & Art"];

/// Constants that mark an outside author's code, all of which a file holds,
/// and the holder its header then names in a copyright line.
const FINGERPRINTS: [(&[&str], &str); 5] = [
    (&["0.1031", "33.33"], "David Hoskins"),
    (&["1.79284291400159"], "Ashima Arts"),
    (&["0.13572138"], "Google LLC"),
    (&["747796405", "277803737"], "Melissa O'Neill"),
    (&["15731", "789221", "1376312589"], "Inigo Quilez"),
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Every `.wgsl` under the registry, at any depth.
fn find_shaders() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![root().join(REGISTRY)];
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(&folder).expect("the registry folder reads");
        for entry in entries {
            let path = entry.expect("a registry entry reads").path();
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "wgsl")
            {
                found.push(path);
            }
        }
    }
    found.sort();
    assert!(!found.is_empty(), "no shaders under {REGISTRY}");
    found
}

fn read_shader(path: &Path) -> String {
    fs::read_to_string(path).expect("a registry shader reads")
}

fn name(path: &Path) -> String {
    let registry = root().join(REGISTRY);
    let relative = path.strip_prefix(&registry).unwrap_or(path);
    relative.to_string_lossy().replace('\\', "/")
}

/// The comment lines a shader opens with.
fn read_header(source: &str) -> impl Iterator<Item = &str> {
    source.lines().take_while(|line| line.starts_with("//"))
}

/// The text after the year of a header's copyright line, which opens with the holder:
/// `// Copyright (c) 2014 David Hoskins. Hash without Sine: <url>` gives
/// `David Hoskins. Hash without Sine: <url>`.
fn read_holder(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("//")?.trim_start();
    let rest = rest.strip_prefix("Copyright")?.trim_start();
    let rest = ["(c)", "(C)", "©"]
        .iter()
        .find_map(|sign| rest.strip_prefix(sign))
        .unwrap_or(rest);
    let rest = rest.trim_start_matches(|character: char| {
        character.is_ascii_digit() || matches!(character, '-' | ',' | ' ')
    });
    (!rest.is_empty()).then_some(rest)
}

fn read_headings() -> Vec<String> {
    let notices = fs::read_to_string(root().join(NOTICES)).expect("THIRD_PARTY_NOTICES.md reads");
    notices
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .map(|heading| heading.trim().to_string())
        .collect()
}

/// The quoted strings of the TOML array `key` opens, with comments left out.
fn read_list(file: &str, key: &str) -> BTreeSet<String> {
    let text = fs::read_to_string(root().join(file)).expect("the TOML file reads");
    let mut list = BTreeSet::new();
    let mut inside = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if !inside {
            inside = line.starts_with(key) && line.contains('[');
            if !inside {
                continue;
            }
        }
        list.extend(line.split('"').skip(1).step_by(2).map(str::to_string));
        if line.contains(']') {
            break;
        }
    }
    assert!(!list.is_empty(), "{file} has no `{key}` list");
    list
}

// Story: every registry shader states its license on line 1, FragmentColor's own included,
// since the crate compiles them into every native build and the website serves each one alone.
#[test]
fn every_shader_opens_with_an_spdx_line() {
    let missing: Vec<String> = find_shaders()
        .iter()
        .filter(|path| {
            let source = read_shader(path);
            let first = source.lines().next().unwrap_or_default();
            first
                .strip_prefix(SPDX)
                .is_none_or(|expression| expression.trim().is_empty())
        })
        .map(|path| name(path))
        .collect();

    assert!(
        missing.is_empty(),
        "line 1 of these registry shaders is not `{SPDX}<expression>`: {missing:#?}"
    );
}

// Story: a header that names an outside copyright holder points to THIRD_PARTY_NOTICES.md,
// so the holder has a section there, with its notice and the files that hold its code.
#[test]
fn every_named_holder_has_a_notice() {
    let headings = read_headings();
    let mut missing = Vec::new();
    for path in find_shaders() {
        let source = read_shader(&path);
        for holder in read_header(&source).filter_map(read_holder) {
            let own = OWN.iter().any(|own| holder.starts_with(own));
            let listed = headings
                .iter()
                .any(|heading| holder.starts_with(heading.as_str()));
            if !own && !listed {
                missing.push(format!("{}: {holder}", name(&path)));
            }
        }
    }

    assert!(
        missing.is_empty(),
        "these copyright holders have no `## <holder>` heading in {NOTICES}: {missing:#?}"
    );
}

// Story: code pasted from an outside author keeps its constants, so a shader that holds
// them carries that author's copyright line even when its header forgot to credit it.
#[test]
fn known_constants_carry_their_holder() {
    let mut missing = Vec::new();
    for path in find_shaders() {
        let source = read_shader(&path);
        for (markers, holder) in FINGERPRINTS {
            if !markers.iter().all(|marker| source.contains(marker)) {
                continue;
            }
            let credited = read_header(&source)
                .filter_map(read_holder)
                .any(|named| named.starts_with(holder));
            if !credited {
                missing.push(format!("{}: {holder}", name(&path)));
            }
        }
    }

    assert!(
        missing.is_empty(),
        "these shaders hold an outside author's constants with no \
         `// Copyright (c) <year> <holder>. <work>: <url>` header line: {missing:#?}"
    );
}

// Story: cargo-about accepts the licenses cargo-deny allows, so a dependency that passes
// the license check on a PR also gets its notice into the binary packages.
#[test]
fn dependency_notices_accept_what_deny_allows() {
    let accepted = read_list("about.toml", "accepted");
    let allowed = read_list("deny.toml", "allow");

    assert_eq!(
        accepted, allowed,
        "about.toml `accepted` and deny.toml `allow` differ"
    );
}
