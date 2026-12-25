//! Asks GitHub for the newest releases and downloads from them. Every file is
//! compared with the checksum GitHub keeps for it before anything is done
//! with it.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::catalog::OWNER;
use crate::error::{Error, Result};

/// Ending of the one file for this system.
const ENDING: &str = if cfg!(target_os = "macos") {
    "_aarch64.dmg"
} else if cfg!(windows) {
    "_x64-setup.exe"
} else {
    "_amd64.AppImage"
};

pub const CANCELLED: &str = "Cancelled";
/// Far more than any of the apps needs.
const MOST: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Release {
    pub version: String,
    pub size: u64,
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub sha256: String,
}

pub struct GitHub {
    agent: ureq::Agent,
    api: String,
    downloads: String,
}

impl GitHub {
    pub fn new() -> Self {
        Self::at("https://api.github.com", "https://github.com")
    }

    fn at(api: &str, downloads: &str) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .user_agent("smithy-hub")
            .build();
        GitHub { agent: config.into(), api: api.into(), downloads: downloads.into() }
    }

    /// The newest release, or `None` while there is none for this system.
    pub fn newest(&self, repo: &str) -> Result<Option<Release>> {
        let url = format!("{}/repos/{OWNER}/{repo}/releases/latest", self.api);
        let mut answer = self
            .agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|_| Error::new("GitHub could not be reached. Check the internet connection."))?;
        match answer.status().as_u16() {
            200 => {}
            404 => return Ok(None),
            403 | 429 => return Err(Error::new("GitHub allows only so many questions per hour. Try again later.")),
            code => return Err(Error::new(format!("GitHub answered with error {code}. Try again later."))),
        }
        let odd = || Error::new("GitHub sent an answer this app does not understand.");
        let text = answer.body_mut().read_to_string().map_err(|_| odd())?;
        let release: serde_json::Value = serde_json::from_str(&text).map_err(|_| odd())?;
        let version = release["tag_name"].as_str().ok_or_else(odd)?.trim_start_matches('v').to_string();
        numbers(&version).ok_or_else(odd)?;
        let assets = release["assets"].as_array().ok_or_else(odd)?;
        let Some(file) = assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(ENDING))) else { return Ok(None) };
        let url = file["browser_download_url"].as_str().ok_or_else(odd)?;
        if !url.starts_with(&format!("{}/{OWNER}/{repo}/releases/download/", self.downloads)) {
            return Err(odd());
        }
        Ok(Some(Release {
            version,
            size: file["size"].as_u64().ok_or_else(odd)?,
            url: url.into(),
            sha256: file["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or_default().to_lowercase(),
        }))
    }

    /// Writes the file of `release` to `to`. Nothing is left there on failure.
    pub fn download(&self, release: &Release, to: &Path, stop: &AtomicBool, progress: impl FnMut(u64)) -> Result<()> {
        let done = self.fetch(release, to, stop, progress);
        if done.is_err() {
            let _ = std::fs::remove_file(to);
        }
        done
    }

    fn fetch(&self, release: &Release, to: &Path, stop: &AtomicBool, mut progress: impl FnMut(u64)) -> Result<()> {
        if release.sha256.len() != 64 {
            return Err(Error::new("This release has no checksum, so it was not installed."));
        }
        let lost = |_| Error::new("The connection was lost during the download. Try again.");
        let mut answer = self.agent.get(&release.url).call().map_err(|_| Error::new("GitHub could not be reached. Check the internet connection."))?;
        if answer.status().as_u16() != 200 {
            return Err(Error::new(format!("GitHub answered with error {}. Try again later.", answer.status().as_u16())));
        }
        let mut from = answer.body_mut().with_config().limit(MOST).reader();
        let mut file = std::fs::File::create(to)?;
        let (mut hash, mut got) = (Sha256::new(), 0);
        let mut buffer = vec![0; 256 * 1024];
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(Error::new(CANCELLED));
            }
            let n = from.read(&mut buffer).map_err(lost)?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n])?;
            hash.update(&buffer[..n]);
            got += n as u64;
            progress(got);
        }
        file.sync_all()?;
        let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if sum != release.sha256 {
            return Err(Error::new("The download is not the file that was published, so it was deleted. Try again."));
        }
        Ok(())
    }
}

/// "1.2.3" as numbers.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let parts: Vec<u64> = version.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// Whether `newest` should replace `installed`; an unknown version should.
pub fn is_newer(newest: &str, installed: &str) -> bool {
    numbers(newest) > numbers(installed)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// Serves `file` as version 1.2.0 of any app; `sum` replaces its checksum.
    pub fn github(file: Vec<u8>, sum: Option<&str>) -> GitHub {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let sum = sum.map(String::from).unwrap_or_else(|| {
            let sum: String = Sha256::digest(&file).iter().map(|b| format!("{b:02x}")).collect();
            format!("sha256:{sum}")
        });
        let at = base.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut out = stream.unwrap();
                let mut lines = BufReader::new(out.try_clone().unwrap()).lines().map(|l| l.unwrap());
                let path = lines.next().unwrap().split(' ').nth(1).unwrap().to_string();
                lines.take_while(|l| !l.is_empty()).for_each(drop);
                let (status, body) = if path.contains("/download/") {
                    ("200 OK", file.clone())
                } else if path.contains("x-none") {
                    ("404 Not Found", b"{}".to_vec())
                } else if path.contains("x-busy") {
                    ("403 Forbidden", b"{}".to_vec())
                } else {
                    let repo = path.split('/').nth(3).unwrap();
                    let owner = if repo == "x-foreign" { "Someone" } else { OWNER };
                    let url = format!("{at}/{owner}/{repo}/releases/download/v1.2.0/App_1.2.0{ENDING}");
                    let answer = serde_json::json!({ "tag_name": "v1.2.0", "assets": [
                        { "name": "SHA256SUMS.txt", "size": 1, "browser_download_url": "x" },
                        { "name": format!("App_1.2.0{ENDING}"), "size": file.len(), "browser_download_url": url, "digest": sum } ] });
                    ("200 OK", answer.to_string().into_bytes())
                };
                let _ = write!(out, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = out.write_all(&body);
            }
        });
        GitHub::at(&base, &base)
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(is_newer("1.10.0", "1.9.9") && is_newer("1.0.0", "") && is_newer("1.0.0", "odd"));
        assert!(!is_newer("1.0.0", "1.0.0") && !is_newer("1.0.0", "1.0.1") && !is_newer("odd", "1.0.0"));
    }

    #[test]
    fn finds_the_file_for_this_system() {
        let hub = github(b"program".to_vec(), None);
        let release = hub.newest("pdf-smithy").unwrap().unwrap();
        assert_eq!((release.version.as_str(), release.size), ("1.2.0", 7));
        assert_eq!(hub.newest("x-none"), Ok(None));
        assert!(hub.newest("x-busy").unwrap_err().message.contains("per hour"));
        assert!(hub.newest("x-foreign").is_err(), "a file from elsewhere");
        assert!(GitHub::at("http://127.0.0.1:1", "x").newest("pdf-smithy").unwrap_err().message.contains("reached"));
    }

    #[test]
    fn only_the_published_file_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let to = tmp.path().join("file");
        let (go, stop) = (AtomicBool::new(false), AtomicBool::new(true));
        let try_with = |sum: Option<&str>, flag: &AtomicBool| {
            let hub = github(vec![7; 600_000], sum);
            let mut last = 0;
            let done = hub.download(&hub.newest("pdf-smithy").unwrap().unwrap(), &to, flag, |n| last = n);
            (done.map(|_| last), to.exists())
        };
        assert_eq!(try_with(None, &go), (Ok(600_000), true));
        std::fs::remove_file(&to).unwrap();
        let wrong = format!("sha256:{}", "0".repeat(64));
        for (sum, flag, says) in [(Some(wrong.as_str()), &go, "not the file"), (Some(""), &go, "no checksum"), (None, &stop, CANCELLED)] {
            let (done, left) = try_with(sum, flag);
            assert!(done.unwrap_err().message.contains(says) && !left, "{says}");
        }
    }
}
