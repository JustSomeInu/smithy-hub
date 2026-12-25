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
    pub news: News,
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub sha256: String,
}

/// What is new in a release, line by line, from the NEWS.md of the app.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct News {
    pub en: Vec<String>,
    pub de: Vec<String>,
}

impl News {
    fn from_notes(notes: &str) -> Self {
        let Some((news, _)) = notes.split_once("<!-- end of news -->") else { return News::default() };
        let part = |title: &str| {
            let lines = news.lines().map(str::trim).skip_while(|l| *l != title).skip(1).take_while(|l| !l.starts_with('#'));
            lines.filter_map(|l| l.strip_prefix("- ")).map(|l| l.replace("**", "")).collect()
        };
        News { en: part("### New"), de: part("### Neu") }
    }
}

fn odd() -> Error {
    Error::new("GitHub sent an answer this app does not understand.")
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

    /// The releases for this system, the newest first. None is no error.
    pub fn all(&self, repo: &str) -> Result<Vec<Release>> {
        let url = format!("{}/repos/{OWNER}/{repo}/releases?per_page=20", self.api);
        let mut answer = self
            .agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|_| Error::new("GitHub could not be reached. Check the internet connection."))?;
        match answer.status().as_u16() {
            200 => {}
            404 => return Ok(Vec::new()),
            403 | 429 => return Err(Error::new("GitHub allows only so many questions per hour. Try again later.")),
            code => return Err(Error::new(format!("GitHub answered with error {code}. Try again later."))),
        }
        let text = answer.body_mut().read_to_string().map_err(|_| odd())?;
        let found: Vec<serde_json::Value> = serde_json::from_str(&text).map_err(|_| odd())?;
        let mut releases = Vec::new();
        for one in found.iter().filter(|r| r["draft"] != true && r["prerelease"] != true) {
            releases.extend(self.release(repo, one)?);
        }
        releases.sort_by_key(|r| std::cmp::Reverse(numbers(&r.version)));
        Ok(releases)
    }

    /// `None` if the release is not for this system.
    fn release(&self, repo: &str, release: &serde_json::Value) -> Result<Option<Release>> {
        let version = release["tag_name"].as_str().ok_or_else(odd)?.trim_start_matches('v').to_string();
        let assets = release["assets"].as_array().ok_or_else(odd)?;
        let file = assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(ENDING)));
        let Some(file) = file.filter(|_| numbers(&version).is_some()) else { return Ok(None) };
        let url = file["browser_download_url"].as_str().ok_or_else(odd)?;
        if !url.starts_with(&format!("{}/{OWNER}/{repo}/releases/download/", self.downloads)) {
            return Err(odd());
        }
        Ok(Some(Release {
            version,
            size: file["size"].as_u64().ok_or_else(odd)?,
            news: News::from_notes(release["body"].as_str().unwrap_or_default()),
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

    /// Serves `file` as versions 1.2.0 and 1.1.0 of any app; `sum` replaces its checksum.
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
                    let release = |version: &str, draft: bool| {
                        let url = format!("{at}/{owner}/{repo}/releases/download/v{version}/App_{version}{ENDING}");
                        serde_json::json!({ "tag_name": format!("v{version}"), "draft": draft, "prerelease": false,
                            "body": "### New\r\n\r\n- **Faster**\r\n- Smaller\r\n\r\n### Neu\r\n\r\n- Schneller\r\n\r\n<!-- end of news -->\r\n- not this", "assets": [
                            { "name": "SHA256SUMS.txt", "size": 1, "browser_download_url": "x" },
                            { "name": format!("App_{version}{ENDING}"), "size": file.len(), "browser_download_url": url, "digest": sum } ] })
                    };
                    let mut other = release("9.0.0", false);
                    other["assets"].as_array_mut().unwrap().pop();
                    let answer = serde_json::json!([release("1.1.0", false), release("2.0.0", true), other, release("1.2.0", false)]);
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
        let found = hub.all("pdf-smithy").unwrap();
        assert_eq!(found.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["1.2.0", "1.1.0"], "neither a draft nor one for other systems");
        assert_eq!((found[0].size, &found[0].news.en[..], &found[0].news.de[..]), (7, &["Faster".into(), "Smaller".into()][..], &["Schneller".to_string()][..]));
        assert_eq!(News::from_notes("- an older release"), News::default());
        assert_eq!(hub.all("x-none"), Ok(Vec::new()));
        assert!(hub.all("x-busy").unwrap_err().message.contains("per hour"));
        assert!(hub.all("x-foreign").is_err(), "a file from elsewhere");
        assert!(GitHub::at("http://127.0.0.1:1", "x").all("pdf-smithy").unwrap_err().message.contains("reached"));
    }

    #[test]
    fn only_the_published_file_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let to = tmp.path().join("file");
        let (go, stop) = (AtomicBool::new(false), AtomicBool::new(true));
        let try_with = |sum: Option<&str>, flag: &AtomicBool| {
            let hub = github(vec![7; 600_000], sum);
            let mut last = 0;
            let done = hub.download(&hub.all("pdf-smithy").unwrap()[0], &to, flag, |n| last = n);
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
