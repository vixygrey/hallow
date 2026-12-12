//! Downloading (#117): the `Fetcher` seam archive installs read through, and a
//! fixture-serving fake for tests.
//!
//! The rules a download must follow (HTTPS before and after redirects, the size
//! cap, checksum before use) live with the download port (#129), which also
//! adds the real fetcher. Every fetcher reports where a request ended up, so
//! those rules can be checked whatever does the fetching.

use std::collections::HashMap;
use std::io::{self, Read};

/// A response to a GET request, its body still to be read.
pub struct Response {
    /// The URL the request ended at, after any redirects.
    pub final_url: String,
    /// The `Content-Length` the server declared, if any.
    pub content_length: Option<u64>,
    /// The body, read in chunks so large downloads never sit in memory.
    pub body: Box<dyn Read>,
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

impl Fetcher for FixtureFetcher {
    fn get(&mut self, url: &str) -> io::Result<Response> {
        self.requests.push(url.to_string());
        let fixture = self.fixtures.get(url).cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("no fixture for {url}"))
        })?;
        Ok(Response {
            final_url: fixture.final_url,
            content_length: fixture.content_length,
            body: Box::new(io::Cursor::new(fixture.body)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(response: Response) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut body = response.body;
        body.read_to_end(&mut bytes).unwrap();
        bytes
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
        assert_eq!(
            (a.final_url.as_str(), a.content_length),
            ("https://example.invalid/a", Some(5))
        );
        assert_eq!(body(a), b"alpha");
        let b = fetcher.get("https://example.invalid/b").unwrap();
        assert_eq!(b.final_url, "http://example.invalid/b");
        let c = fetcher.get("https://example.invalid/c").unwrap();
        assert_eq!((c.content_length, body(c)), (Some(1), b"lying".to_vec()));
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
}
