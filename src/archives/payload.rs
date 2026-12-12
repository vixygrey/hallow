//! Reading an artifact's payload (#129): `payload_for` and `tar_payload` in
//! `archives.py`. Only data comes out: never archive paths outside the
//! payload, hooks, device nodes, or links. Internal links become regular
//! copies of what they point at.
//!
//! Tar archives are gzip-compressed or uncompressed; other compressions are
//! refused after the checksum and before anything is written (ADR 0002).

use crate::files::{Error, Result, relative_path};
use flate2::read::MultiGzDecoder;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tar::EntryType;

/// The most an artifact may download.
pub const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;

/// The most a payload may expand to.
pub const MAX_EXPANDED: u64 = 2 * 1024 * 1024 * 1024;

/// Room for tar headers and padding on top of [`MAX_EXPANDED`] in the
/// decompressed stream; the member sizes themselves are capped exactly.
const HEADER_ROOM: u64 = 256 * 1024 * 1024;

/// Receives each payload file: its payload-relative name, bytes, and mode.
pub type Sink<'a> = dyn FnMut(String, Vec<u8>, u32) -> Result<()> + 'a;

fn refuse<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Safety(message.into()))
}

/// `payload_for`: the files in the artifact downloaded to `path`, by its
/// `format` (`tar` unless stated). `label` names the entry in refusals.
pub fn payload(
    path: &Path,
    artifact: &Map<String, Value>,
    label: &str,
    sink: &mut Sink,
) -> Result<()> {
    match artifact
        .get("format")
        .and_then(Value::as_str)
        .unwrap_or("tar")
    {
        "raw" => {
            let filename = artifact
                .get("filename")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let name = relative_path(filename)?.display().to_string();
            sink(name, std::fs::read(path)?, 0o755)
        }
        "deb" => deb_payload(path, label, sink),
        "tar" => tar_payload(path, label, sink),
        format => refuse(format!("Unsupported archive format: {format}")),
    }
}

/// A Debian package is an `ar` container; only its data archive is used.
fn deb_payload(path: &Path, label: &str, sink: &mut Sink) -> Result<()> {
    let mut stream = File::open(path)?;
    let mut magic = [0u8; 8];
    if read_up_to(&mut stream, &mut magic)? != 8 || &magic != b"!<arch>\n" {
        return refuse("Invalid Debian ar header");
    }
    loop {
        let mut header = [0u8; 60];
        let length = read_up_to(&mut stream, &mut header)?;
        if length == 0 {
            break;
        }
        if length != 60 || &header[58..] != b"`\n" {
            return refuse("Invalid Debian ar member");
        }
        let Ok(name) = std::str::from_utf8(&header[..16]) else {
            return refuse("Invalid Debian ar member");
        };
        let name = name.trim().trim_end_matches('/');
        let size = std::str::from_utf8(&header[48..58])
            .ok()
            .map(str::trim)
            .filter(|text| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|text| text.parse::<u64>().ok())
            .filter(|size| *size <= MAX_DOWNLOAD);
        let Some(size) = size else {
            return refuse("Invalid Debian ar member size");
        };
        let mut data = Vec::new();
        (&mut stream).take(size).read_to_end(&mut data)?;
        if data.len() as u64 != size {
            return refuse("Truncated Debian ar member");
        }
        if size % 2 == 1 {
            read_up_to(&mut stream, &mut [0u8; 1])?;
        }
        if let Some(compression) = match name {
            "data.tar.xz" => Some("xz"),
            "data.tar.bz2" => Some("bzip2"),
            "data.tar.zst" => Some("zstd"),
            _ => None,
        } {
            return unsupported(label, compression);
        }
        if name == "data.tar" || name == "data.tar.gz" {
            // The member's name never becomes a path: it is copied to an
            // unnamed temporary file.
            let mut payload = tempfile::tempfile()?;
            payload.write_all(&data)?;
            drop(data);
            payload.seek(SeekFrom::Start(0))?;
            return tar_stream(payload, label, sink);
        }
    }
    refuse("Debian package contains no supported data archive")
}

/// Read until `buffer` is full or the stream ends; the bytes read.
fn read_up_to(stream: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match stream.read(&mut buffer[filled..])? {
            0 => break,
            count => filled += count,
        }
    }
    Ok(filled)
}

fn unsupported<T>(label: &str, compression: &str) -> Result<T> {
    refuse(format!(
        "{label}: {compression}-compressed archives are not supported; Hallow reads gzip or uncompressed tar"
    ))
}

/// `tar_payload`: the files in a tar archive at `path`.
pub fn tar_payload(path: &Path, label: &str, sink: &mut Sink) -> Result<()> {
    tar_stream(File::open(path)?, label, sink)
}

/// What a member is, as far as a payload cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Directory,
    File,
    Symlink,
    Hardlink,
}

/// A member's metadata, read in the first pass.
#[derive(Debug)]
struct Member {
    name: String,
    kind: Kind,
    link: String,
    mode: u32,
    /// Where its data starts in the decompressed stream.
    position: u64,
    size: u64,
}

/// Copies everything read into `copy`, refusing to expand past the cap.
struct Tee<R> {
    inner: R,
    copy: File,
    written: u64,
}

impl<R: Read> Read for Tee<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.written += count as u64;
        if self.written > MAX_EXPANDED + HEADER_ROOM {
            return Err(io::Error::other("expanded size limit"));
        }
        self.copy.write_all(&buffer[..count])?;
        Ok(count)
    }
}

/// Read a tar archive, gzip-compressed or not. The first pass reads every
/// member's metadata, keeping a decompressed copy; the second resolves links
/// and reads each file from that copy.
fn tar_stream(mut file: File, label: &str, sink: &mut Sink) -> Result<()> {
    let mut magic = [0u8; 6];
    let length = read_up_to(&mut file, &mut magic)?;
    file.seek(SeekFrom::Start(0))?;
    let magic = &magic[..length];
    let compression = if magic.starts_with(&[0x1f, 0x8b]) {
        Some("gzip")
    } else if magic.starts_with(b"BZh") {
        Some("bzip2")
    } else if magic.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0x00]) {
        Some("xz")
    } else if magic.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        Some("zstd")
    } else {
        None
    };
    let copy = tempfile::tempfile()?;
    let stream: Box<dyn Read> = match compression {
        None => Box::new(file),
        Some("gzip") => Box::new(MultiGzDecoder::new(file)),
        Some(other) => return unsupported(label, other),
    };
    let mut tee = Tee {
        inner: stream,
        copy,
        written: 0,
    };
    let members = match members(&mut tee) {
        // `tar` may wrap the cap's error; the count says what happened.
        Err(_) if tee.written > MAX_EXPANDED + HEADER_ROOM => {
            return refuse("Archive exceeds expanded size limit");
        }
        result => result?,
    };
    let mut copy = tee.copy;
    let by_name: HashMap<&str, &Member> = members
        .iter()
        .map(|member| (member.name.as_str(), member))
        .collect();
    for member in &members {
        if member.kind == Kind::Directory {
            continue;
        }
        let target = resolve(member, &by_name)?;
        copy.seek(SeekFrom::Start(target.position))?;
        let mut data = Vec::new();
        (&mut copy).take(target.size).read_to_end(&mut data)?;
        if data.len() as u64 != target.size {
            return refuse(format!("Cannot read archive member: {}", member.name));
        }
        let mode = if target.mode & 0o111 != 0 {
            0o755
        } else {
            0o600
        };
        sink(member.name.clone(), data, mode)?;
    }
    Ok(())
}

/// The first pass: every member's metadata, in order, with names checked,
/// duplicates and unsupported entries refused, and sizes capped.
fn members(stream: &mut impl Read) -> Result<Vec<Member>> {
    let mut archive = tar::Archive::new(stream);
    let mut members: Vec<Member> = Vec::new();
    let mut names = BTreeSet::new();
    let mut total = 0u64;
    let read_error = |error: io::Error| Error::Safety(format!("Cannot read archive: {error}"));
    for entry in archive.entries().map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        let header = entry.header();
        let kind = match header.entry_type() {
            // A PAX global header describes the archive, not a member.
            EntryType::XGlobalHeader => continue,
            EntryType::Directory => Kind::Directory,
            EntryType::Regular | EntryType::Continuous => Kind::File,
            EntryType::Symlink => Kind::Symlink,
            EntryType::Link => Kind::Hardlink,
            _ => {
                let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
                return refuse(format!("Unsupported archive entry: {name}"));
            }
        };
        let Ok(raw) = String::from_utf8(entry.path_bytes().into_owned()) else {
            return refuse("Unsupported archive entry name");
        };
        let name = raw
            .strip_prefix("./")
            .unwrap_or(&raw)
            .trim_end_matches('/')
            .to_string();
        if name.is_empty() || name == "." {
            continue;
        }
        relative_path(&name)?;
        if !names.insert(name.clone()) {
            return refuse(format!("Duplicate archive path: {name}"));
        }
        let size = entry.size();
        total = total.saturating_add(size);
        if total > MAX_EXPANDED {
            return refuse("Archive exceeds expanded size limit");
        }
        let link = match entry.link_name_bytes() {
            Some(bytes) => match String::from_utf8(bytes.into_owned()) {
                Ok(link) => link,
                Err(_) => return refuse(format!("Unsupported archive link: {name}")),
            },
            None => String::new(),
        };
        members.push(Member {
            name,
            kind,
            link,
            mode: header.mode().map_err(read_error)?,
            position: entry.raw_file_position(),
            size,
        });
    }
    Ok(members)
}

/// Follow `member`'s links to the regular file they end at. Links must stay
/// inside the archive, never be absolute, and never loop.
fn resolve<'m>(member: &'m Member, by_name: &HashMap<&str, &'m Member>) -> Result<&'m Member> {
    let mut target = member;
    let mut seen = BTreeSet::new();
    while matches!(target.kind, Kind::Symlink | Kind::Hardlink) {
        if !seen.insert(target.name.as_str()) {
            return refuse("Archive contains a cyclic link");
        }
        if target.link.starts_with('/') {
            return refuse("Archive contains an absolute link");
        }
        // A symlink is relative to its directory; a hard link to the root.
        let parent = match target.kind {
            Kind::Symlink => target
                .name
                .rsplit_once('/')
                .map_or("", |(parent, _)| parent),
            _ => "",
        };
        let joined = if parent.is_empty() {
            target.link.clone()
        } else {
            format!("{parent}/{}", target.link)
        };
        let link = normpath(&joined);
        relative_path(&link)?;
        let Some(next) = by_name.get(link.as_str()) else {
            return refuse(format!("Archive link target missing: {link}"));
        };
        target = next;
    }
    if target.kind != Kind::File {
        return refuse(format!(
            "Archive link is not a regular file: {}",
            member.name
        ));
    }
    Ok(target)
}

/// `posixpath.normpath` for a relative path: `.` and empty parts dropped,
/// `..` applied where it can be, and `.` for nothing at all.
fn normpath(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

#[cfg(test)]
mod tests;
