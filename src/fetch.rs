//! Downloading (#117, #129): the `Fetcher` seam archive installs read
//! through, a fixture-serving fake for tests, and the real fetcher, which
//! runs `curl`.
//!
//! The rules a download must follow (HTTPS before and after redirects, the
//! size cap, checksum before use) live in `archives::download`. Every fetcher
//! reports where a request ended up once its body is read, so those rules
//! hold whatever does the fetching.

use crate::env::{self, Vars};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{self, Read};
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};

/// A response to a GET request, its body still to be read.
pub struct Response {
    /// The `Content-Length` the server declared, if the fetcher knows it.
    pub content_length: Option<u64>,
    /// The body, read in chunks so large downloads never sit in memory.
    pub body: Box<dyn Body>,
}

/// A response body. Once it is read to the end, `finish` says whether the
/// transfer succeeded and where the request ended, after any redirects.
pub trait Body: Read {
    fn finish(self: Box<Self>) -> io::Result<String>;
}

/// Fetches URLs.
pub trait Fetcher {
    fn get(&mut self, url: &str) -> io::Result<Response>;
}

/// One canned response.
#[derive(Debug, Clone)]
struct Fixture {
    final_url: String,
    content_length: Option<u64>,
    body: Vec<u8>,
}

/// A fake fetcher for tests: serves canned responses by URL, including
/// redirects and misleading `Content-Length` values, and records every request.
/// An unknown URL is an error, so a test can't reach the network by accident.
#[derive(Debug, Default)]
pub struct FixtureFetcher {
    fixtures: HashMap<String, Fixture>,
    /// Every URL requested, in order.
    pub requests: Vec<String>,
}

impl FixtureFetcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Serve `body` at `url`, with an honest `Content-Length`.
    pub fn serve(&mut self, url: &str, body: &[u8]) -> &mut Self {
        self.respond(url, url, Some(body.len() as u64), body)
    }

    /// Serve `body` at `url` as if the request had been redirected to `final_url`.
    pub fn redirect(&mut self, url: &str, final_url: &str, body: &[u8]) -> &mut Self {
        self.respond(url, final_url, Some(body.len() as u64), body)
    }

    /// Serve exactly this response, including any `Content-Length`.
    pub fn respond(
        &mut self,
        url: &str,
        final_url: &str,
        content_length: Option<u64>,
        body: &[u8],
    ) -> &mut Self {
        self.fixtures.insert(
            url.to_string(),
            Fixture {
                final_url: final_url.to_string(),
                content_length,
                body: body.to_vec(),
            },
        );
        self
    }
}

/// A canned body and where its request ended.
struct FixtureBody {
    body: io::Cursor<Vec<u8>>,
    final_url: String,
}

impl Read for FixtureBody {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.body.read(buffer)
    }
}

impl Body for FixtureBody {
    fn finish(self: Box<Self>) -> io::Result<String> {
        Ok(self.final_url)
    }
}

impl Fetcher for FixtureFetcher {
    fn get(&mut self, url: &str) -> io::Result<Response> {
        self.requests.push(url.to_string());
        let fixture = self.fixtures.get(url).cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("no fixture for {url}"))
        })?;
        Ok(Response {
            content_length: fixture.content_length,
            body: Box::new(FixtureBody {
                body: io::Cursor::new(fixture.body),
                final_url: fixture.final_url,
            }),
        })
    }
}

/// The arguments the real fetcher gives `curl` before the URL. `-q` (first)
/// ignores `~/.curlrc`. Only HTTPS is allowed, for the request and every
/// redirect; HTTP errors fail; a stalled transfer stops after 60 seconds, as
/// urllib's socket timeout does; and the final URL is written to stderr after
/// the body.
pub const CURL_ARGS: [&str; 21] = [
    "-q",
    "--silent",
    "--show-error",
    "--fail",
    "--location",
    "--max-redirs",
    "10",
    "--proto",
    "=https",
    "--proto-redir",
    "=https",
    "--connect-timeout",
    "60",
    "--speed-time",
    "60",
    "--speed-limit",
    "1",
    "--user-agent",
    "hallow",
    "--write-out",
    "%{stderr}%{url_effective}\\n",
];

/// The real fetcher: `curl` from the `PATH` in `vars`, run with exactly
/// `vars`, so `https_proxy` is honored as urllib honors it. Hallow reads the
/// body itself to keep the size cap, progress, and checksum. curl doesn't
/// say the `Content-Length` up front, so progress lines show no total.
#[derive(Debug, Clone)]
pub struct CurlFetcher {
    vars: Vars,
}

impl CurlFetcher {
    pub fn new(vars: Vars) -> Self {
        CurlFetcher { vars }
    }
}

impl Fetcher for CurlFetcher {
    fn get(&mut self, url: &str) -> io::Result<Response> {
        let path = self
            .vars
            .get(OsStr::new("PATH"))
            .map(|path| path.as_os_str())
            .unwrap_or_default();
        let curl = env::which("curl", path).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Required executable is missing: curl",
            )
        })?;
        let mut child = Command::new(curl)
            .args(CURL_ARGS)
            .arg("--globoff")
            .arg(url)
            .env_clear()
            .envs(&self.vars)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().expect("stdout is piped");
        let stderr = child.stderr.take().expect("stderr is piped");
        Ok(Response {
            content_length: None,
            body: Box::new(CurlBody {
                child: Some(child),
                stdout,
                stderr,
            }),
        })
    }
}

/// curl's output as it arrives. Dropped early, curl is stopped.
struct CurlBody {
    child: Option<Child>,
    stdout: ChildStdout,
    stderr: ChildStderr,
}

impl Read for CurlBody {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stdout.read(buffer)
    }
}

impl Body for CurlBody {
    fn finish(mut self: Box<Self>) -> io::Result<String> {
        // Only curl's error and the final URL go to stderr, well under a
        // pipe's buffer, so reading it after the body never blocks curl.
        let mut report = String::new();
        self.stderr.read_to_string(&mut report)?;
        let status = self.child.take().expect("finished once").wait()?;
        let mut lines: Vec<&str> = report.lines().collect();
        let final_url = lines.pop().unwrap_or_default().to_string();
        if !status.success() {
            let reason = if lines.is_empty() {
                status.to_string()
            } else {
                lines.join("; ")
            };
            return Err(io::Error::other(format!("Download failed: {reason}")));
        }
        Ok(final_url)
    }
}

impl Drop for CurlBody {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;

    fn body(response: Response) -> (Vec<u8>, io::Result<String>) {
        let mut bytes = Vec::new();
        let mut body = response.body;
        body.read_to_end(&mut bytes).unwrap();
        (bytes, body.finish())
    }

    #[test]
    fn fixtures_are_served_and_requests_recorded() {
        let mut fetcher = FixtureFetcher::new();
        fetcher
            .serve("https://example.invalid/a", b"alpha")
            .redirect(
                "https://example.invalid/b",
                "http://example.invalid/b",
                b"beta",
            )
            .respond(
                "https://example.invalid/c",
                "https://example.invalid/c",
                Some(1),
                b"lying",
            );
        let a = fetcher.get("https://example.invalid/a").unwrap();
        assert_eq!(a.content_length, Some(5));
        let (bytes, final_url) = body(a);
        assert_eq!(bytes, b"alpha");
        assert_eq!(final_url.unwrap(), "https://example.invalid/a");
        let b = fetcher.get("https://example.invalid/b").unwrap();
        assert_eq!(body(b).1.unwrap(), "http://example.invalid/b");
        let c = fetcher.get("https://example.invalid/c").unwrap();
        assert_eq!(c.content_length, Some(1));
        assert_eq!(body(c).0, b"lying");
        assert_eq!(fetcher.requests.len(), 3);
    }

    #[test]
    fn unknown_urls_never_reach_the_network() {
        let mut fetcher = FixtureFetcher::new();
        let error = fetcher
            .get("https://example.invalid/missing")
            .err()
            .unwrap();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(fetcher.requests, ["https://example.invalid/missing"]);
    }

    /// `fetcher.get`, retried while the fake `curl` is busy. Tests run on
    /// many threads: one forking while another's script is still open for
    /// writing makes exec fail with ETXTBSY on Linux for a moment.
    fn get(fetcher: &mut CurlFetcher, url: &str) -> io::Result<Response> {
        for _ in 0..100 {
            match fetcher.get(url) {
                Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                result => return result,
            }
        }
        fetcher.get(url)
    }

    /// A fake `curl` on a PATH of its own, running `script`; it records its
    /// arguments next to itself.
    fn curl(script: &str) -> (tempfile::TempDir, CurlFetcher) {
        let bin = tempfile::tempdir().unwrap();
        let path = bin.path().join("curl");
        let record = bin.path().join("arguments");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\nPATH=/usr/bin:/bin\nprintf '%s\\n' \"$@\" > '{}'\n{script}\n",
                record.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let vars: Vars = [
            (OsString::from("PATH"), bin.path().as_os_str().to_owned()),
            (
                OsString::from("https_proxy"),
                OsString::from("https://proxy.invalid"),
            ),
        ]
        .into_iter()
        .collect();
        (bin, CurlFetcher::new(vars))
    }

    #[test]
    fn curl_streams_the_body_and_reports_the_final_url() {
        let (bin, mut fetcher) = curl(
            "printf 'payload'; printf '%s\\n' \"$https_proxy\" >&2; printf 'https://cdn.invalid/a\\n' >&2",
        );
        let response = get(&mut fetcher, "https://example.invalid/a").unwrap();
        assert_eq!(response.content_length, None);
        let (bytes, final_url) = body(response);
        assert_eq!(bytes, b"payload");
        assert_eq!(final_url.unwrap(), "https://cdn.invalid/a");
        let arguments = std::fs::read_to_string(bin.path().join("arguments")).unwrap();
        let mut expected: Vec<&str> = CURL_ARGS.to_vec();
        expected.extend(["--globoff", "https://example.invalid/a"]);
        assert_eq!(arguments.lines().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn a_failed_transfer_reports_curls_reason() {
        let (_bin, mut fetcher) = curl(
            "echo 'curl: (22) The requested URL returned error: 404' >&2; echo 'https://example.invalid/a' >&2; exit 22",
        );
        let response = get(&mut fetcher, "https://example.invalid/a").unwrap();
        let error = body(response).1.unwrap_err();
        assert_eq!(
            error.to_string(),
            "Download failed: curl: (22) The requested URL returned error: 404"
        );
    }

    #[test]
    fn a_body_dropped_early_stops_curl() {
        let (_bin, mut fetcher) = curl("while :; do printf 'xxxxxxxx'; done");
        let mut response = get(&mut fetcher, "https://example.invalid/a").unwrap();
        let mut chunk = [0u8; 8];
        response.body.read_exact(&mut chunk).unwrap();
        drop(response);
    }

    #[test]
    fn a_missing_curl_is_named() {
        let mut fetcher = CurlFetcher::new(Vars::new());
        let error = get(&mut fetcher, "https://example.invalid/a")
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "Required executable is missing: curl");
    }
}
