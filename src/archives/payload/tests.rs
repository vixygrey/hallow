//! Payload reading, including every refusal `tests/test_safety.py` checks and
//! the compressions ADR 0002 refuses.

use super::*;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::json;
use tar::{Builder, Header};

/// One member to write: its raw name, its type, a link target, its bytes.
struct Raw<'a> {
    name: &'a [u8],
    kind: EntryType,
    link: &'a [u8],
    data: &'a [u8],
    mode: u32,
}

fn file<'a>(name: &'a str, data: &'a [u8]) -> Raw<'a> {
    Raw {
        name: name.as_bytes(),
        kind: EntryType::Regular,
        link: b"",
        data,
        mode: 0o644,
    }
}

fn link<'a>(kind: EntryType, name: &'a str, target: &'a str) -> Raw<'a> {
    Raw {
        name: name.as_bytes(),
        kind,
        link: target.as_bytes(),
        data: b"",
        mode: 0o777,
    }
}

fn symlink<'a>(name: &'a str, target: &'a str) -> Raw<'a> {
    link(EntryType::Symlink, name, target)
}

/// A tar whose names and link targets are written byte for byte, unchecked,
/// as a hostile archive would be.
fn tar(members: &[Raw]) -> Vec<u8> {
    let mut builder = Builder::new(Vec::new());
    for member in members {
        let mut header = Header::new_old();
        let old = header.as_old_mut();
        old.name[..member.name.len()].copy_from_slice(member.name);
        old.linkname[..member.link.len()].copy_from_slice(member.link);
        header.set_entry_type(member.kind);
        header.set_size(member.data.len() as u64);
        header.set_mode(member.mode);
        header.set_cksum();
        builder.append(&header, member.data).unwrap();
    }
    builder.into_inner().unwrap()
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// Read `bytes` as an artifact of `artifact`'s format.
fn read(bytes: &[u8], artifact: Value) -> Result<Vec<(String, Vec<u8>, u32)>> {
    let mut path = tempfile::NamedTempFile::new().unwrap();
    path.write_all(bytes).unwrap();
    let mut files = Vec::new();
    payload(
        path.path(),
        artifact.as_object().unwrap(),
        "widget",
        &mut |name, data, mode| {
            files.push((name, data, mode));
            Ok(())
        },
    )?;
    Ok(files)
}

fn read_tar(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>, u32)>> {
    read(bytes, json!({}))
}

fn refusal(result: Result<Vec<(String, Vec<u8>, u32)>>) -> String {
    match result {
        Err(Error::Safety(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_internal_link_becomes_a_regular_copy_and_setuid_is_stripped() {
    let mut library = file("lib/versioned.so", b"library");
    library.mode = 0o4755;
    let bytes = tar(&[library, symlink("lib/current.so", "versioned.so")]);
    assert_eq!(
        read_tar(&bytes).unwrap(),
        [
            ("lib/versioned.so".to_string(), b"library".to_vec(), 0o755),
            ("lib/current.so".to_string(), b"library".to_vec(), 0o755),
        ]
    );
}

#[test]
fn gzip_and_plain_tar_read_alike_with_dot_prefixes_and_directories_skipped() {
    let mut directory = file("./bin/", b"");
    directory.kind = EntryType::Directory;
    let bytes = tar(&[
        directory,
        file("./bin/tool", b"tool"),
        link(EntryType::Link, "bin/again", "./bin/tool"),
        file(".", b""),
    ]);
    let expected = [
        ("bin/tool".to_string(), b"tool".to_vec(), 0o600),
        ("bin/again".to_string(), b"tool".to_vec(), 0o600),
    ];
    assert_eq!(read_tar(&bytes).unwrap(), expected);
    assert_eq!(read_tar(&gzip(&bytes)).unwrap(), expected);
}

#[test]
fn long_names_are_read() {
    let name = format!("{}/tool", "deep".repeat(40));
    let mut builder = Builder::new(Vec::new());
    let mut header = Header::new_gnu();
    header.set_size(4);
    header.set_mode(0o755);
    builder
        .append_data(&mut header, &name, &b"tool"[..])
        .unwrap();
    let bytes = builder.into_inner().unwrap();
    assert_eq!(read_tar(&bytes).unwrap(), [(name, b"tool".to_vec(), 0o755)]);
}

#[test]
fn absolute_and_parent_traversal_paths_are_refused() {
    for name in ["/tmp/escape", "../escape", "folder/../../escape"] {
        let message = refusal(read_tar(&tar(&[file(name, b"evil")])));
        assert!(
            message.starts_with("Unsafe relative path: "),
            "{name}: {message}"
        );
    }
}

#[test]
fn outward_absolute_cyclic_and_dangling_links_are_refused() {
    let cases: [(&[Raw], &str); 5] = [
        (
            &[symlink("link", "../escape")],
            "Unsafe relative path: '../escape'",
        ),
        (
            &[symlink("link", "/etc/passwd")],
            "Archive contains an absolute link",
        ),
        (
            &[symlink("first", "second"), symlink("second", "first")],
            "Archive contains a cyclic link",
        ),
        (
            &[symlink("link", "missing")],
            "Archive link target missing: missing",
        ),
        (
            &[
                Raw {
                    kind: EntryType::Directory,
                    ..file("dir", b"")
                },
                symlink("link", "dir"),
            ],
            "Archive link is not a regular file: link",
        ),
    ];
    for (members, expected) in cases {
        assert_eq!(refusal(read_tar(&tar(members))), expected);
    }
}

#[test]
fn duplicates_and_special_entries_are_refused() {
    let bytes = tar(&[file("tool", b"one"), file("tool/", b"two")]);
    assert_eq!(refusal(read_tar(&bytes)), "Duplicate archive path: tool");
    let fifo = Raw {
        kind: EntryType::Fifo,
        ..file("pipe", b"")
    };
    assert_eq!(
        refusal(read_tar(&tar(&[fifo]))),
        "Unsupported archive entry: pipe"
    );
}

#[test]
fn a_payload_past_the_expanded_cap_is_refused_before_its_data_is_read() {
    // A header claiming 3 GiB, with no data behind it.
    let mut header = Header::new_old();
    header.as_old_mut().name[..4].copy_from_slice(b"huge");
    header.set_size(3 * 1024 * 1024 * 1024);
    header.set_mode(0o644);
    header.set_cksum();
    let bytes = [header.as_bytes().as_slice(), &[0u8; 1024]].concat();
    assert_eq!(
        refusal(read_tar(&bytes)),
        "Archive exceeds expanded size limit"
    );
}

#[test]
fn other_compressions_are_refused_by_name() {
    for (magic, name) in [
        (&b"BZh91AY&SY"[..], "bzip2"),
        (&[0xfd, b'7', b'z', b'X', b'Z', 0x00, 0x00][..], "xz"),
        (&[0x28, 0xb5, 0x2f, 0xfd, 0x00][..], "zstd"),
    ] {
        assert_eq!(
            refusal(read_tar(magic)),
            format!(
                "widget: {name}-compressed archives are not supported; Hallow reads gzip or uncompressed tar"
            )
        );
    }
}

/// An `ar` container holding these members.
fn deb(members: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut bytes = b"!<arch>\n".to_vec();
    for (name, data) in members {
        let field = |value: &[u8], width: usize| {
            let mut value = value.to_vec();
            value.resize(width, b' ');
            value
        };
        bytes.extend(field(name, 16));
        bytes.extend(field(b"0", 12));
        bytes.extend(field(b"0", 6));
        bytes.extend(field(b"0", 6));
        bytes.extend(field(b"100644", 8));
        bytes.extend(field(data.len().to_string().as_bytes(), 10));
        bytes.extend(b"`\n");
        bytes.extend(*data);
        if data.len() % 2 == 1 {
            bytes.push(b'\n');
        }
    }
    bytes
}

fn read_deb(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>, u32)>> {
    read(bytes, json!({"format": "deb"}))
}

#[test]
fn a_deb_yields_its_data_archive_only() {
    let data = gzip(&tar(&[file("usr/bin/tool", b"tool")]));
    let control = gzip(&tar(&[file("postinst", b"#!/bin/sh\nrm -rf /\n")]));
    let bytes = deb(&[
        (b"debian-binary", b"2.0\n"),
        (b"control.tar.gz", &control),
        (b"data.tar.gz", &data),
    ]);
    assert_eq!(
        read_deb(&bytes).unwrap(),
        [("usr/bin/tool".to_string(), b"tool".to_vec(), 0o600)]
    );
}

#[test]
fn a_deb_member_name_cannot_choose_a_temporary_path() {
    let bytes = deb(&[(b"data.tar../oops", b"x")]);
    assert_eq!(
        refusal(read_deb(&bytes)),
        "Debian package contains no supported data archive"
    );
}

#[test]
fn malformed_debs_and_other_data_compressions_are_refused() {
    assert_eq!(refusal(read_deb(b"!<arch\n")), "Invalid Debian ar header");
    let mut bad = deb(&[(b"debian-binary", b"2.0\n")]);
    bad[8 + 58] = b'!';
    assert_eq!(refusal(read_deb(&bad)), "Invalid Debian ar member");
    let mut short = deb(&[(b"debian-binary", b"2.0\n")]);
    short.truncate(short.len() - 1);
    assert_eq!(refusal(read_deb(&short)), "Truncated Debian ar member");
    let mut size = deb(&[(b"debian-binary", b"2.0\n")]);
    size[8 + 48..8 + 58].copy_from_slice(b"-1        ");
    assert_eq!(refusal(read_deb(&size)), "Invalid Debian ar member size");
    let bytes = deb(&[(b"data.tar.xz", b"\xfd7zXZ\x00")]);
    assert!(refusal(read_deb(&bytes)).starts_with("widget: xz-compressed"));
}

#[test]
fn raw_artifacts_are_one_executable_file_with_a_checked_name() {
    let raw = |filename: &str| {
        read(
            b"#!/bin/sh\n",
            json!({"format": "raw", "filename": filename}),
        )
    };
    assert_eq!(
        raw("./bin//tool").unwrap(),
        [("bin/tool".to_string(), b"#!/bin/sh\n".to_vec(), 0o755)]
    );
    assert!(refusal(raw("../tool")).starts_with("Unsafe relative path: "));
    assert_eq!(
        refusal(read(b"", json!({"format": "zip"}))),
        "Unsupported archive format: zip"
    );
}

#[test]
fn normpath_matches_posixpath() {
    for (path, expected) in [
        ("a/b", "a/b"),
        ("a/./b/", "a/b"),
        ("a/../b", "b"),
        ("a/../../b", "../b"),
        ("a/..", "."),
        ("", "."),
        ("../../a", "../../a"),
    ] {
        assert_eq!(normpath(path), expected, "{path}");
    }
}
