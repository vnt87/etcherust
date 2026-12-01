//! Flash from URL: downloads an image over HTTPS, checks it against a SHA-256 when one is known, and
//! hands the file to the writer. Nothing is erased before the download has been checked.
//!
//! - Only `https://` links are used, and every redirect must also be `https://`; the client does not
//!   follow redirects itself, so no request goes out over plain HTTP.
//! - The checksum is the one given (`--sha256`), else the `SHA256SUMS` file in the same folder on the
//!   server, else none. With none, the file is written unverified, and the log says so.
//! - The file is written under a `.partial` name and renamed only when complete and checked, so an
//!   interrupted download is never mistaken for an image.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::{log, sink, source};

const MAX_REDIRECTS: usize = 5;
/// The checksum file the server is expected to publish next to the image.
pub const SUMS_NAME: &str = "SHA256SUMS";
/// Largest checksum file read, in bytes. Real ones are a few kilobytes.
const MAX_SUMS_BYTES: u64 = 1024 * 1024;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

/// The folder downloads are kept in: `%LOCALAPPDATA%\etcher-win\downloads`.
pub fn default_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("etcher-win").join("downloads"))
}

/// Whether the text is a link of any kind this module refuses or uses.
pub fn is_url(text: &str) -> bool {
    text.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("http://")) || is_https(text)
}

/// Whether the link uses https, the only scheme downloads are made with.
pub fn is_https(url: &str) -> bool {
    url.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://"))
}

/// The link without its query string or fragment, for the log: a signed link's token is not kept.
pub fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// The file name a link names: its last path segment, percent-decoded. None when there is no name.
pub fn file_name_of(url: &str) -> Option<String> {
    let path = without_query(url);
    let segment = path.rsplit('/').next()?;
    let name = percent_decode(segment);
    let bad = name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', ':']);
    (!bad).then_some(name)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(byte) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The link of the `SHA256SUMS` file in the same folder as the image.
pub fn checksums_url(url: &str) -> String {
    let path = without_query(url);
    let dir_end = path.rfind('/').map_or(path.len(), |i| i + 1);
    format!("{}{SUMS_NAME}", &path[..dir_end])
}

/// A SHA-256 as 64 lowercase hex digits, or None when the text is not one.
pub fn normalise_sha256(text: &str) -> Option<String> {
    let hash = text.trim().to_ascii_lowercase();
    (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hash)
}

/// The SHA-256 of `name` in the text of a `SHA256SUMS` file: `<hash>  <name>`, or `<hash> *<name>`.
pub fn find_sha256(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.trim().splitn(2, char::is_whitespace);
        let hash = normalise_sha256(parts.next()?)?;
        let file = parts.next()?.trim().trim_start_matches('*').trim_start_matches("./");
        (file == name).then_some(hash)
    })
}

/// Where a redirect points, given the address it came from.
fn resolve(base: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    let origin_end = base.match_indices('/').nth(2).map_or(base.len(), |(i, _)| i);
    if location.starts_with('/') {
        format!("{}{location}", &base[..origin_end])
    } else {
        let dir_end = base.rfind('/').map_or(base.len(), |i| i + 1);
        format!("{}{location}", &base[..dir_end])
    }
}

/// The HTTP client: TLS through Windows (SChannel), no redirects followed by the client (see `get`).
fn agent() -> io::Result<ureq::Agent> {
    let tls = native_tls::TlsConnector::new().map_err(|e| io::Error::other(format!("no TLS: {e}")))?;
    Ok(ureq::AgentBuilder::new()
        .redirects(0)
        .tls_connector(std::sync::Arc::new(tls))
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent("etcher-win")
        .build())
}

/// GET with the redirects followed here, each one checked for https. `None` when the server has
/// nothing at that address (404), which is not an error for the checksum file.
fn get(agent: &ureq::Agent, url: &str) -> io::Result<Option<ureq::Response>> {
    let mut current = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        if !is_https(&current) {
            return Err(invalid("the link leads to an address that is not https, so it is refused"));
        }
        let response = match agent.get(&current).call() {
            Ok(response) => response,
            Err(ureq::Error::Status(404, _)) => return Ok(None),
            Err(ureq::Error::Status(code, response)) => {
                return Err(io::Error::other(format!("the server answered {code} {}", response.status_text())))
            }
            Err(ureq::Error::Transport(transport)) => {
                return Err(io::Error::other(format!("cannot reach the server: {transport}")))
            }
        };
        if (300..400).contains(&response.status()) {
            let location = response
                .header("Location")
                .ok_or_else(|| io::Error::other("the server redirected without giving an address"))?;
            current = resolve(&current, location);
            continue;
        }
        return Ok(Some(response));
    }
    Err(io::Error::other("the link redirects too many times"))
}

/// The checksum the server publishes for `name`, if it publishes one.
fn published_checksum(agent: &ureq::Agent, url: &str, name: &str) -> io::Result<Option<String>> {
    let Some(response) = get(agent, &checksums_url(url))? else {
        return Ok(None);
    };
    let mut text = String::new();
    response.into_reader().take(MAX_SUMS_BYTES).read_to_string(&mut text)?;
    Ok(find_sha256(&text, name))
}

/// The SHA-256 of a file, read in one pass. Checks `cancel` between blocks.
pub fn sha256_of(path: &Path, cancel: &AtomicBool) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other(sink::CANCELLED));
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Idle,
    Downloading,
    Verifying,
    Ready,
    Failed,
    Cancelled,
}

/// A running download. It reports through shared counters, like the write job.
#[derive(Default)]
pub struct Job {
    stage: AtomicU8,
    done: AtomicU64,
    /// The size the server announced, or 0 when it did not say.
    total: AtomicU64,
    /// Set by the user's Cancel: the download stops, and its partial file is removed.
    pub cancel: Arc<AtomicBool>,
    error: Mutex<Option<String>>,
    file: Mutex<Option<PathBuf>>,
    verified: AtomicBool,
    started: Mutex<Option<Instant>>,
}

impl Job {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn stage(&self) -> Stage {
        match self.stage.load(Ordering::Relaxed) {
            1 => Stage::Downloading,
            2 => Stage::Verifying,
            3 => Stage::Ready,
            4 => Stage::Failed,
            5 => Stage::Cancelled,
            _ => Stage::Idle,
        }
    }

    /// Bytes received so far.
    pub fn done(&self) -> u64 {
        self.done.load(Ordering::Relaxed)
    }

    /// The size the server announced, if it did.
    pub fn total(&self) -> Option<u64> {
        match self.total.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n),
        }
    }

    /// Progress of the download, 0.0 to 1.0, when the size is known.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total()?;
        Some((self.done() as f64 / total as f64).min(1.0) as f32)
    }

    /// Megabytes per second so far (MB = 10^6 bytes).
    pub fn speed_mb_s(&self) -> Option<f64> {
        let elapsed = self.started.lock().ok()?.as_ref()?.elapsed().as_secs_f64();
        let done = self.done();
        if elapsed < 0.5 || done == 0 {
            return None;
        }
        Some(done as f64 / 1_000_000.0 / elapsed)
    }

    /// The finished file, once the stage is Ready.
    pub fn file(&self) -> Option<PathBuf> {
        self.file.lock().ok()?.clone()
    }

    /// Whether the file was checked against a checksum.
    pub fn verified(&self) -> bool {
        self.verified.load(Ordering::Relaxed)
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().ok()?.clone()
    }

    fn set_stage(&self, stage: Stage) {
        let value = match stage {
            Stage::Idle => 0,
            Stage::Downloading => 1,
            Stage::Verifying => 2,
            Stage::Ready => 3,
            Stage::Failed => 4,
            Stage::Cancelled => 5,
        };
        self.stage.store(value, Ordering::Relaxed);
    }

    fn begin(&self, total: Option<u64>) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total.unwrap_or(0), Ordering::Relaxed);
        if let Ok(mut started) = self.started.lock() {
            *started = Some(Instant::now());
        }
        self.set_stage(Stage::Downloading);
    }
}

/// What to download, and where to put it.
#[derive(Clone, Debug)]
pub struct Request {
    pub url: String,
    /// The folder downloads are kept in.
    pub dir: PathBuf,
    /// A checksum given by the user (64 hex digits). When None, the server's SHA256SUMS is tried.
    pub sha256: Option<String>,
    /// The activity log to append to, when there is one.
    pub log: Option<PathBuf>,
}

/// Downloads in the background. The finished file is in `job.file()`, and `job.verified()` says whether
/// it was checked against a checksum.
pub fn start(job: Arc<Job>, request: Request) {
    std::thread::spawn(move || {
        let (result, bytes) = match run(&job, &request) {
            Ok((path, verified)) => {
                let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if let Ok(mut slot) = job.file.lock() {
                    *slot = Some(path);
                }
                job.verified.store(verified, Ordering::Relaxed);
                job.set_stage(Stage::Ready);
                (if verified { "verified" } else { "unverified" }, bytes)
            }
            Err(e) => {
                let bytes = job.done();
                if job.cancel.load(Ordering::Relaxed) {
                    job.set_stage(Stage::Cancelled);
                    ("cancelled", bytes)
                } else {
                    let kind = if e.kind() == io::ErrorKind::InvalidData { "checksum_mismatch" } else { "failed" };
                    if let Ok(mut slot) = job.error.lock() {
                        *slot = Some(e.to_string());
                    }
                    job.set_stage(Stage::Failed);
                    (kind, bytes)
                }
            }
        };
        if let Some(path) = &request.log {
            let name = file_name_of(&request.url).unwrap_or_default();
            let fields = vec![
                ("result", result.to_string()),
                ("url", without_query(&request.url).to_string()),
                ("file", name),
                ("bytes", bytes.to_string()),
            ];
            let _ = log::append(path, "download", &fields);
        }
    });
}

/// The download itself, blocking. Returns the file and whether it was verified. Usable without `start`,
/// which is how the command line runs it, with its own progress reading from `job`.
pub fn run(job: &Job, request: &Request) -> io::Result<(PathBuf, bool)> {
    if !is_https(&request.url) {
        return Err(invalid("only https:// links can be downloaded"));
    }
    let name = file_name_of(&request.url).ok_or_else(|| invalid("the link does not end in a file name"))?;
    if !source::is_supported(Path::new(&name)) {
        return Err(invalid(format!("unsupported image type: {name}")));
    }
    let agent = agent()?;
    let expected = match &request.sha256 {
        Some(hash) => Some(hash.clone()),
        None => published_checksum(&agent, &request.url, &name)?,
    };

    fs::create_dir_all(&request.dir)?;
    let final_path = request.dir.join(&name);
    let partial = request.dir.join(format!("{name}.partial"));
    if let Err(e) = download_to(job, &agent, &request.url, &partial) {
        let _ = fs::remove_file(&partial);
        return Err(e);
    }

    if let Some(expected) = &expected {
        job.set_stage(Stage::Verifying);
        let actual = match sha256_of(&partial, &job.cancel) {
            Ok(actual) => actual,
            Err(e) => {
                let _ = fs::remove_file(&partial);
                return Err(e);
            }
        };
        if &actual != expected {
            let _ = fs::remove_file(&partial);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("checksum mismatch: the download is {actual}, but the checksum is {expected}"),
            ));
        }
    }

    if final_path.exists() {
        fs::remove_file(&final_path)?;
    }
    fs::rename(&partial, &final_path)?;
    Ok((final_path, expected.is_some()))
}

/// Writes the body of the link to `partial`, with the progress in `job`. A download that ends before the
/// size the server announced is an error, so a cut-off file is never kept.
fn download_to(job: &Job, agent: &ureq::Agent, url: &str, partial: &Path) -> io::Result<()> {
    let response = get(agent, url)?.ok_or_else(|| io::Error::other("the server has no file at this link (404)"))?;
    let total = response.header("Content-Length").and_then(|v| v.trim().parse::<u64>().ok());
    job.begin(total);
    let mut reader = response.into_reader();
    let mut file = File::create(partial)?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut received = 0u64;
    loop {
        if job.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other(sink::CANCELLED));
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        received += n as u64;
        job.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    file.flush()?;
    drop(file);
    if let Some(total) = total {
        if received != total {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("the download stopped early: {received} of {total} bytes"),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_is_used() {
        assert!(is_https("https://example.com/a.img"));
        assert!(is_https("HTTPS://example.com/a.img"));
        assert!(!is_https("http://example.com/a.img"));
        assert!(is_url("http://example.com/a.img"));
        assert!(!is_url("C:/images/a.img"));
    }

    #[test]
    fn the_file_name_is_the_last_segment_decoded() {
        assert_eq!(file_name_of("https://h.example/dl/My%20Image.img?x=1").as_deref(), Some("My Image.img"));
        assert_eq!(file_name_of("https://h.example/dl/pi.img#frag").as_deref(), Some("pi.img"));
        assert_eq!(file_name_of("https://h.example/dl/"), None);
        assert_eq!(file_name_of("https://h.example/..").as_deref(), None);
    }

    #[test]
    fn the_checksums_file_sits_next_to_the_image() {
        assert_eq!(checksums_url("https://h.example/dl/v1/pi.img?x=1"), "https://h.example/dl/v1/SHA256SUMS");
    }

    #[test]
    fn a_checksums_file_gives_the_hash_for_the_name() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let sums = format!("0000  other.img\n{hash}  pi.img\n1111 *later.img\n");
        assert_eq!(find_sha256(&sums, "pi.img").as_deref(), Some(hash));
        assert_eq!(find_sha256(&sums, "later.img"), None);
        assert_eq!(find_sha256(&format!("{hash} *./pi.img"), "pi.img").as_deref(), Some(hash));
        assert_eq!(normalise_sha256(&hash.to_uppercase()).as_deref(), Some(hash));
        assert_eq!(normalise_sha256("abc"), None);
    }

    #[test]
    fn redirects_resolve_against_the_address_they_came_from() {
        assert_eq!(resolve("https://h.example/a/b.img", "/c/d.img"), "https://h.example/c/d.img");
        assert_eq!(resolve("https://h.example/a/b.img", "c.img"), "https://h.example/a/c.img");
        assert_eq!(resolve("https://h.example/a/b.img", "https://other.example/x.img"), "https://other.example/x.img");
        assert_eq!(resolve("https://h.example/a/b.img", "http://other.example/x.img"), "http://other.example/x.img");
    }

    #[test]
    fn a_plain_http_link_is_refused_before_any_request() {
        let request = Request {
            url: "http://h.example/a.img".into(),
            dir: std::env::temp_dir(),
            sha256: None,
            log: None,
        };
        let err = run(&Job::default(), &request).expect_err("refused");
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }

    /// Downloads a real file over HTTPS. Needs the network, so it is skipped by default:
    /// `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn a_real_download_is_checked_against_its_hash() {
        let url = std::env::var("ETCHER_TEST_URL").expect("set ETCHER_TEST_URL to an https image link");
        let hash = std::env::var("ETCHER_TEST_SHA256").expect("set ETCHER_TEST_SHA256 to its SHA-256");
        let dir = std::env::temp_dir().join("etcher-download-test");
        let request = Request { url, dir: dir.clone(), sha256: Some(hash), log: None };
        let (path, verified) = run(&Job::default(), &request).expect("download");
        assert!(verified);
        assert!(path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
