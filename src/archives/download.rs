//! `archives.download` (#129): fetch a pinned artifact to a new file,
//! refusing anything but HTTPS, capping its size, reporting progress on
//! stderr, and checking its SHA-256 before anything uses it.

use super::payload::MAX_DOWNLOAD;
use crate::fetch::Fetcher;
use crate::files::{Error, Result};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;

const CHUNK: usize = 1024 * 1024;
const PROGRESS_STEP: u64 = 8 * 1024 * 1024;
const MIB: f64 = 1024.0 * 1024.0;

fn refuse<T>(message: &str) -> Result<T> {
    Err(Error::Safety(message.to_string()))
}

/// `_report_progress`: `DOWNLOAD <label>: 12.0 MiB[ of 40.0 MiB]`.
fn report(err: &mut dyn Write, label: &str, size: u64, total: Option<u64>) -> Result<()> {
    let prefix = if label.is_empty() {
        "DOWNLOAD: ".to_string()
    } else {
        format!("DOWNLOAD {label}: ")
    };
    let mut amount = format!("{:.1} MiB", size as f64 / MIB);
    if let Some(total) = total.filter(|total| *total > 0) {
        amount.push_str(&format!(" of {:.1} MiB", total as f64 / MIB));
    }
    writeln!(err, "{prefix}{amount}")?;
    err.flush()?;
    Ok(())
}

/// Download `artifact` to `destination`, which must not exist yet.
pub fn download(
    fetcher: &mut dyn Fetcher,
    artifact: &Map<String, Value>,
    destination: &Path,
    label: &str,
    err: &mut dyn Write,
) -> Result<()> {
    download_capped(fetcher, artifact, destination, label, err, MAX_DOWNLOAD)
}

/// `download` with a size cap tests can afford.
fn download_capped(
    fetcher: &mut dyn Fetcher,
    artifact: &Map<String, Value>,
    destination: &Path,
    label: &str,
    err: &mut dyn Write,
    cap: u64,
) -> Result<()> {
    let url = artifact
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let expected = artifact
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !url.starts_with("https://") {
        return refuse("Artifacts must use HTTPS");
    }
    let response = fetcher.get(url)?;
    let mut stream = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let mut body = response.body;
    let mut checksum = Sha256::new();
    let mut chunk = vec![0u8; CHUNK];
    let (mut size, mut reported) = (0u64, 0u64);
    loop {
        let count = body.read(&mut chunk)?;
        if count == 0 {
            break;
        }
        size += count as u64;
        if size > cap {
            return refuse("Artifact exceeds download size limit");
        }
        checksum.update(&chunk[..count]);
        stream.write_all(&chunk[..count])?;
        if size - reported >= PROGRESS_STEP {
            reported = size;
            report(err, label, size, response.content_length)?;
        }
    }
    let final_url = body.finish()?;
    if !final_url.starts_with("https://") {
        return refuse("Artifact redirected away from HTTPS");
    }
    stream.flush()?;
    if size != reported {
        report(err, label, size, response.content_length)?;
    }
    let digest: String = checksum
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if digest != expected {
        return refuse("Artifact SHA256 mismatch; no payload has been installed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::FixtureFetcher;
    use crate::files::digest;
    use serde_json::json;

    const URL: &str = "https://example.invalid/artifact.bin";

    fn artifact(payload: &[u8]) -> Map<String, Value> {
        json!({"url": URL, "sha256": digest(payload)})
            .as_object()
            .unwrap()
            .clone()
    }

    /// Download from `fetcher`; the outcome, the file written, and stderr.
    fn fetch(
        fetcher: &mut FixtureFetcher,
        artifact: &Map<String, Value>,
    ) -> (Result<()>, Option<Vec<u8>>, String) {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("artifact");
        let mut err = Vec::new();
        let result = download(fetcher, artifact, &destination, "widget", &mut err);
        let written = std::fs::read(&destination).ok();
        (result, written, String::from_utf8(err).unwrap())
    }

    fn refusal(result: Result<()>) -> String {
        match result {
            Err(Error::Safety(message)) => message,
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_small_download_reports_a_single_final_line_with_its_total() {
        let payload = vec![b'a'; 2 * 1024 * 1024];
        let mut fetcher = FixtureFetcher::new();
        fetcher.serve(URL, &payload);
        let (result, written, err) = fetch(&mut fetcher, &artifact(&payload));
        result.unwrap();
        assert_eq!(written.unwrap(), payload);
        assert_eq!(err, "DOWNLOAD widget: 2.0 MiB of 2.0 MiB\n");
    }

    #[test]
    fn a_large_download_reports_periodic_progress_without_a_total() {
        let payload = vec![b'a'; 20 * 1024 * 1024];
        let mut fetcher = FixtureFetcher::new();
        fetcher.respond(URL, URL, None, &payload);
        let (result, _, err) = fetch(&mut fetcher, &artifact(&payload));
        result.unwrap();
        assert_eq!(
            err,
            "DOWNLOAD widget: 8.0 MiB\nDOWNLOAD widget: 16.0 MiB\nDOWNLOAD widget: 20.0 MiB\n"
        );
    }

    #[test]
    fn only_https_is_fetched_before_and_after_redirects() {
        let mut fetcher = FixtureFetcher::new();
        let mut plain = artifact(b"x");
        plain.insert("url".into(), json!("http://example.invalid/artifact.bin"));
        let (result, written, _) = fetch(&mut fetcher, &plain);
        assert_eq!(refusal(result), "Artifacts must use HTTPS");
        assert!(written.is_none() && fetcher.requests.is_empty());
        fetcher.redirect(URL, "http://example.invalid/elsewhere", b"x");
        let (result, _, _) = fetch(&mut fetcher, &artifact(b"x"));
        assert_eq!(refusal(result), "Artifact redirected away from HTTPS");
    }

    #[test]
    fn a_checksum_mismatch_is_refused() {
        let mut fetcher = FixtureFetcher::new();
        fetcher.serve(URL, b"tampered");
        let (result, _, _) = fetch(&mut fetcher, &artifact(b"original"));
        assert_eq!(
            refusal(result),
            "Artifact SHA256 mismatch; no payload has been installed"
        );
    }

    #[test]
    fn an_oversized_download_stops_at_the_cap() {
        // A body that never ends, behind a modest Content-Length.
        struct Endless;
        impl Read for Endless {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                buffer.fill(b'a');
                Ok(buffer.len())
            }
        }
        impl crate::fetch::Body for Endless {
            fn finish(self: Box<Self>) -> std::io::Result<String> {
                Ok(URL.to_string())
            }
        }
        struct Flood;
        impl Fetcher for Flood {
            fn get(&mut self, _: &str) -> std::io::Result<crate::fetch::Response> {
                Ok(crate::fetch::Response {
                    content_length: Some(10),
                    body: Box::new(Endless),
                })
            }
        }
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("artifact");
        let cap = 4 * 1024 * 1024;
        let result = download_capped(
            &mut Flood,
            &artifact(b"x"),
            &destination,
            "widget",
            &mut std::io::sink(),
            cap,
        );
        assert_eq!(refusal(result), "Artifact exceeds download size limit");
        let written = std::fs::metadata(&destination).unwrap().len();
        assert!(written <= cap, "{written}");
    }

    #[test]
    fn an_existing_destination_is_never_overwritten() {
        let mut fetcher = FixtureFetcher::new();
        fetcher.serve(URL, b"x");
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("artifact");
        std::fs::write(&destination, b"mine").unwrap();
        let result = download(
            &mut fetcher,
            &artifact(b"x"),
            &destination,
            "widget",
            &mut std::io::sink(),
        );
        assert!(matches!(result, Err(Error::Io(_))));
        assert_eq!(std::fs::read(&destination).unwrap(), b"mine");
    }
}
