//! Asking GitHub for the latest release.

use std::time::Duration;

use semver::Version;
use serde::Deserialize;

use crate::REPOSITORIES;

/// A release newer than the running program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// File name of the Windows package, `CodeLore-<version>-windows-x64.zip`,
    /// or CodeWiki's of a release that has no package under the new name.
    pub zip_name: String,
    pub zip_url: String,
    /// The package's `.sha256` file, written by the release workflow.
    pub sha256_url: String,
}

/// The answer to a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Newer(Release),
    /// The latest release is this version or an older one, or there is no
    /// release yet.
    UpToDate,
    /// No answer to rely on: no network, a rate limit, a release without the
    /// Windows package. The text says why.
    Unavailable(String),
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
}

/// `https_only` refuses any request that is not https, a redirect included.
/// It is on for every https address, so that an answer from GitHub cannot
/// send a download on to plain http; a stand-in on http has it off.
pub(crate) fn agent(https_only: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(https_only)
        // No limit on the whole call: a download may take minutes on a slow
        // line. A connection that stops sending is given up instead.
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into()
}

pub(crate) fn user_agent() -> String {
    format!("CodeLore/{}", env!("CARGO_PKG_VERSION"))
}

/// Ask `api_base` (GitHub's API, or a stand-in) for the latest release of
/// CodeLore and compare it with `current`. Each of [`REPOSITORIES`] is asked
/// in turn while GitHub answers 404 (no such repository, or no release in
/// it); only the last one's 404 means that there is no release yet.
pub fn check(api_base: &str, current: &str) -> Check {
    let current = match Version::parse(current) {
        Ok(version) => version,
        Err(e) => {
            return Check::Unavailable(format!("this version ({current}) is unreadable: {e}"));
        }
    };
    for repository in REPOSITORIES {
        match latest(api_base, repository) {
            Latest::Answer(text) => return from_repository(api_base, parse(&text, &current)),
            Latest::NotFound => continue,
            Latest::Failed(check) => return check,
        }
    }
    Check::UpToDate
}

/// What GitHub answered about the latest release of one repository.
enum Latest {
    Answer(String),
    /// 404: the repository has no release, or is not there.
    NotFound,
    /// No answer to rely on.
    Failed(Check),
}

fn latest(api_base: &str, repository: &str) -> Latest {
    let url = format!("{api_base}/repos/{repository}/releases/latest");
    let response = agent(url.starts_with("https://"))
        .get(&url)
        .header("User-Agent", &user_agent())
        .header("Accept", "application/vnd.github+json")
        .call();
    let mut response = match response {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Latest::NotFound,
        Err(ureq::Error::StatusCode(403 | 429)) => {
            return Latest::Failed(Check::Unavailable(
                "GitHub limits how often it may be asked; try again later".into(),
            ));
        }
        Err(e) => {
            return Latest::Failed(Check::Unavailable(format!("could not reach GitHub: {e}")));
        }
    };
    match response.body_mut().read_to_string() {
        Ok(text) => Latest::Answer(text),
        Err(e) => Latest::Failed(Check::Unavailable(format!(
            "could not read GitHub's answer: {e}"
        ))),
    }
}

/// A release that GitHub described must have its files among the release
/// downloads of one of [`REPOSITORIES`] at GitHub. The package is run before
/// it is installed (`codelore.exe --version`), and its checksum comes from
/// the same answer, so the address is what says whose package it is. A
/// stand-in (another `api_base`) may serve its files from anywhere.
fn from_repository(api_base: &str, check: Check) -> Check {
    let Check::Newer(release) = &check else {
        return check;
    };
    if api_base != crate::GITHUB_API {
        return check;
    }
    let ours = |url: &str| {
        let url = url.to_lowercase();
        REPOSITORIES.iter().any(|repository| {
            url.starts_with(
                &format!("https://github.com/{repository}/releases/download/").to_lowercase(),
            )
        })
    };
    if ours(&release.zip_url) && ours(&release.sha256_url) {
        check
    } else {
        Check::Unavailable(format!(
            "release {} names files that are not this repository's downloads at GitHub",
            release.version
        ))
    }
}

/// Read GitHub's answer to `GET /repos/{owner}/{repo}/releases/latest`.
pub(crate) fn parse(text: &str, current: &Version) -> Check {
    let release: ApiRelease = match serde_json::from_str(text) {
        Ok(release) => release,
        Err(e) => return Check::Unavailable(format!("GitHub's answer is unreadable: {e}")),
    };
    // `releases/latest` never returns these; a stand-in might.
    if release.draft || release.prerelease {
        return Check::UpToDate;
    }
    let tag = release.tag_name.trim_start_matches('v');
    let version = match Version::parse(tag) {
        Ok(version) => version,
        Err(e) => {
            return Check::Unavailable(format!(
                "the latest release's tag {} is not a version: {e}",
                release.tag_name
            ));
        }
    };
    if !version.pre.is_empty() || version <= *current {
        return Check::UpToDate;
    }
    let url_of = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
    };
    // CodeLore's package, else CodeWiki's: a release made before the rename,
    // or one that still carries the old name. Each with its own checksum.
    let names = ["CodeLore", "CodeWiki"].map(|name| format!("{name}-{version}-windows-x64.zip"));
    for zip_name in &names {
        if let (Some(zip_url), Some(sha256_url)) =
            (url_of(zip_name), url_of(&format!("{zip_name}.sha256")))
        {
            return Check::Newer(Release {
                version,
                zip_name: zip_name.clone(),
                zip_url,
                sha256_url,
            });
        }
    }
    Check::Unavailable(format!(
        "release {version} has no {} with its .sha256 file",
        names[0]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_github_release_must_name_files_at_this_repository() {
        let release = |zip_url: &str| {
            Check::Newer(Release {
                version: Version::new(0, 2, 0),
                zip_name: "CodeLore-0.2.0-windows-x64.zip".into(),
                zip_url: zip_url.into(),
                sha256_url: "https://github.com/Fly-onlyone/CodeWiki/releases/download/v0.2.0/CodeWiki-0.2.0-windows-x64.zip.sha256".into(),
            })
        };
        let ours = "https://github.com/Fly-onlyone/CodeWiki/releases/download/v0.2.0/CodeWiki-0.2.0-windows-x64.zip";
        let renamed = "https://github.com/Fly-onlyone/CodeLore/releases/download/v0.2.0/CodeLore-0.2.0-windows-x64.zip";
        let elsewhere = "https://example.com/CodeLore-0.2.0-windows-x64.zip";
        let plain = "http://github.com/Fly-onlyone/CodeWiki/releases/download/v0.2.0/CodeWiki-0.2.0-windows-x64.zip";
        let plain_renamed = "http://github.com/Fly-onlyone/CodeLore/releases/download/v0.2.0/CodeLore-0.2.0-windows-x64.zip";
        let other_repository = "https://github.com/someone/CodeLore/releases/download/v0.2.0/CodeLore-0.2.0-windows-x64.zip";
        let not_downloads =
            "https://github.com/Fly-onlyone/CodeLore/raw/main/CodeLore-0.2.0-windows-x64.zip";

        for url in [ours, renamed] {
            assert_eq!(
                from_repository(crate::GITHUB_API, release(url)),
                release(url),
                "{url}"
            );
        }
        for url in [
            elsewhere,
            plain,
            plain_renamed,
            other_repository,
            not_downloads,
        ] {
            assert!(
                matches!(
                    from_repository(crate::GITHUB_API, release(url)),
                    Check::Unavailable(_)
                ),
                "{url}"
            );
        }
        // A stand-in, which tests use, serves from its own address.
        assert_eq!(
            from_repository("http://127.0.0.1:8765", release(elsewhere)),
            release(elsewhere)
        );
        assert_eq!(
            from_repository(crate::GITHUB_API, Check::UpToDate),
            Check::UpToDate
        );
    }

    /// The shape of GitHub's `releases/latest` answer, cut down to the fields
    /// a check reads plus a few it ignores.
    fn answer(tag: &str, prerelease: bool, assets: &[&str]) -> String {
        let assets: Vec<_> = assets
            .iter()
            .map(|name| {
                serde_json::json!({
                    "url": "https://api.github.com/repos/Fly-onlyone/CodeWiki/releases/assets/1",
                    "id": 1,
                    "name": name,
                    "content_type": "application/zip",
                    "state": "uploaded",
                    "size": 26_214_400,
                    "browser_download_url": format!("https://github.com/Fly-onlyone/CodeWiki/releases/download/{tag}/{name}"),
                })
            })
            .collect();
        serde_json::json!({
            "url": "https://api.github.com/repos/Fly-onlyone/CodeWiki/releases/1",
            "html_url": format!("https://github.com/Fly-onlyone/CodeWiki/releases/tag/{tag}"),
            "id": 1,
            "tag_name": tag,
            "name": format!("CodeLore {}", tag.trim_start_matches('v')),
            "draft": false,
            "prerelease": prerelease,
            "published_at": "2026-11-20T10:00:00Z",
            "assets": assets,
            "body": "notes",
        })
        .to_string()
    }

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn a_newer_release_names_its_package_and_checksum() {
        let text = answer(
            "v0.2.0",
            false,
            &[
                "CodeLore-0.2.0-windows-x64.zip",
                "CodeLore-0.2.0-windows-x64.zip.sha256",
            ],
        );
        let Check::Newer(release) = parse(&text, &v("0.1.0")) else {
            panic!("expected a newer release");
        };
        assert_eq!(release.version, v("0.2.0"));
        assert_eq!(release.zip_name, "CodeLore-0.2.0-windows-x64.zip");
        assert!(
            release
                .zip_url
                .ends_with("/v0.2.0/CodeLore-0.2.0-windows-x64.zip")
        );
        assert!(release.sha256_url.ends_with(".zip.sha256"));
    }

    #[test]
    fn codelores_package_is_preferred_and_codewikis_is_taken_without_it() {
        let both = answer(
            "v0.11.0",
            false,
            &[
                "CodeWiki-0.11.0-windows-x64.zip",
                "CodeWiki-0.11.0-windows-x64.zip.sha256",
                "CodeLore-0.11.0-windows-x64.zip",
                "CodeLore-0.11.0-windows-x64.zip.sha256",
            ],
        );
        let Check::Newer(release) = parse(&both, &v("0.10.1")) else {
            panic!("expected a newer release");
        };
        assert_eq!(release.zip_name, "CodeLore-0.11.0-windows-x64.zip");
        assert!(
            release
                .sha256_url
                .ends_with("/CodeLore-0.11.0-windows-x64.zip.sha256")
        );

        let old_only = answer(
            "v0.11.0",
            false,
            &[
                "CodeWiki-0.11.0-windows-x64.zip",
                "CodeWiki-0.11.0-windows-x64.zip.sha256",
            ],
        );
        let Check::Newer(release) = parse(&old_only, &v("0.10.1")) else {
            panic!("expected a newer release");
        };
        assert_eq!(release.zip_name, "CodeWiki-0.11.0-windows-x64.zip");
        assert!(
            release
                .zip_url
                .ends_with("/CodeWiki-0.11.0-windows-x64.zip")
        );
        assert!(
            release
                .sha256_url
                .ends_with("/CodeWiki-0.11.0-windows-x64.zip.sha256")
        );

        // A package is taken only with its own checksum.
        let mixed = answer(
            "v0.11.0",
            false,
            &[
                "CodeLore-0.11.0-windows-x64.zip",
                "CodeWiki-0.11.0-windows-x64.zip.sha256",
            ],
        );
        assert!(matches!(parse(&mixed, &v("0.10.1")), Check::Unavailable(_)));
    }

    #[test]
    fn the_same_or_an_older_release_is_up_to_date() {
        let text = answer("v0.2.0", false, &[]);
        assert_eq!(parse(&text, &v("0.2.0")), Check::UpToDate);
        assert_eq!(parse(&text, &v("0.3.0")), Check::UpToDate);
    }

    #[test]
    fn pre_releases_are_never_offered() {
        let assets = [
            "CodeLore-0.3.0-rc.1-windows-x64.zip",
            "CodeLore-0.3.0-rc.1-windows-x64.zip.sha256",
        ];
        assert_eq!(
            parse(&answer("v0.3.0-rc.1", true, &assets), &v("0.2.0")),
            Check::UpToDate
        );
        // Marked as a full release by mistake: still not offered.
        assert_eq!(
            parse(&answer("v0.3.0-rc.1", false, &assets), &v("0.2.0")),
            Check::UpToDate
        );
    }

    #[test]
    fn a_release_without_the_package_or_its_checksum_cannot_be_installed() {
        let only_zip = answer("v0.2.0", false, &["CodeLore-0.2.0-windows-x64.zip"]);
        assert!(matches!(
            parse(&only_zip, &v("0.1.0")),
            Check::Unavailable(why) if why.contains("CodeLore-0.2.0-windows-x64.zip")
        ));
    }

    #[test]
    fn unreadable_answers_are_unavailable() {
        assert!(matches!(
            parse("<html>", &v("0.1.0")),
            Check::Unavailable(_)
        ));
        assert!(matches!(
            parse(&answer("nightly", false, &[]), &v("0.1.0")),
            Check::Unavailable(_)
        ));
    }
}
