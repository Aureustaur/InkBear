//! The optional update check and install: the only network the app performs, and only when the
//! painter turns it on in Help, About InkBear.
//!
//! Requests go through the system `curl` rather than a TLS crate, so switching this on adds nothing
//! to the dependency tree and the release container stays exactly as it is. One host is contacted
//! (github.com), and the `latest` release redirect names the tag, so no API client or JSON parser is
//! needed either: the asset names are fixed.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "Aureustaur/InkBear";
const ASSET: &str = "inkbear-linux-x86_64";

/// A release version, compared field by field so 0.10.0 is newer than 0.9.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
}

impl Version {
    /// Parses `0.3.0` or `v0.3.0`. Anything with a fourth part or a suffix is not a release tag.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let mut parts = text.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The version this binary was built as.
pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the package version is a version")
}

fn url(tag: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/{tag}/{name}")
}

/// The tag the `latest` release redirects to. Follows multi-hop redirects so repository
/// transfers keep resolving to the final release tag URL.
pub fn latest_tag() -> Result<String, String> {
    let latest = format!("https://github.com/{REPO}/releases/latest");
    let output = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "20",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
        ])
        .arg(&latest)
        .output()
        .map_err(|err| format!("curl could not be run: {err}"))?;
    if !output.status.success() {
        return Err(reason(&output.stderr, "the release page could not be read"));
    }
    let target = String::from_utf8_lossy(&output.stdout).trim().to_string();
    tag_from_url(&target).ok_or_else(|| "the newest release has no version tag".to_string())
}

/// The tag at the end of a release URL, when it looks like a version.
fn tag_from_url(url: &str) -> Option<String> {
    let tag = url.trim().rsplit('/').next()?;
    Version::parse(tag)?;
    Some(tag.to_string())
}

/// Downloads `tag`'s asset and its sidecar, checks the digest, and renames the new binary over the
/// running one. The rename is atomic, and the running copy keeps working from the open inode until
/// the app is restarted, which is why the window then asks for a restart rather than quitting.
pub fn install(tag: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| format!("this executable: {err}"))?;
    install_into(tag, &exe)
}

/// The whole chain against `target`: download the asset and its sidecar, check the digest, then
/// replace `target`. Taking the path as an argument is what lets a live test run every step
/// somewhere harmless, instead of the only way to exercise it being to overwrite the caller's own
/// binary.
fn install_into(tag: &str, target: &Path) -> Result<(), String> {
    let work = std::env::temp_dir().join(format!("inkbear-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|err| format!("{}: {err}", work.display()))?;

    let binary = work.join(ASSET);
    fetch(&url(tag, ASSET), &binary)?;
    let sidecar = work.join(format!("{ASSET}.sha256"));
    fetch(&url(tag, &format!("{ASSET}.sha256")), &sidecar)?;

    let result = replace_with(&binary, &sidecar, target);
    let _ = fs::remove_dir_all(&work);
    result
}

/// Checks `sidecar` against `binary`, then moves `binary` over `target`, atomically and executable.
/// Split out of `install_into` so that the part that writes into the install can be tested without
/// a network, and so a refusal is made before anything next to the target is touched.
fn replace_with(binary: &Path, sidecar: &Path, target: &Path) -> Result<(), String> {
    let published = fs::read_to_string(sidecar)
        .map_err(|err| format!("{}: {err}", sidecar.display()))?
        .trim()
        .to_ascii_lowercase();
    let downloaded =
        crate::app::sha256_file(binary).map_err(|err| format!("{}: {err}", binary.display()))?;
    if published != downloaded {
        return Err("the download does not match its published digest".to_string());
    }

    // Staged beside the target, because rename is only atomic within one filesystem.
    let staged = target.with_file_name(format!(".inkbear-{}.new", std::process::id()));
    fs::copy(binary, &staged).map_err(|err| cannot_write(target, err))?;
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
        .map_err(|err| cannot_write(target, err))?;
    fs::rename(&staged, target).map_err(|err| cannot_write(target, err))?;
    Ok(())
}

fn cannot_write(exe: &Path, err: std::io::Error) -> String {
    format!(
        "cannot replace {}: {err}. A system-wide install has to be updated by hand.",
        exe.display()
    )
}

fn fetch(url: &str, dest: &Path) -> Result<(), String> {
    let output = Command::new("curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|err| format!("curl could not be run: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(reason(&output.stderr, "the download failed"))
    }
}

/// The last line of curl's complaint, which is the part that says what went wrong.
fn reason(stderr: &[u8], fallback: &str) -> String {
    let text = String::from_utf8_lossy(stderr);
    let text = text.trim();
    if text.is_empty() {
        fallback.to_string()
    } else {
        text.lines().last().unwrap_or(fallback).to_string()
    }
}

/// `~/.config/inkbear/settings`, one `key = value` per line. The update switch and the time of the
/// last check live here, and the file is written when either changes rather than on every launch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub check_updates: bool,
    /// Seconds since the Unix epoch when a check last finished, so that starting the app again the
    /// same day does not ask github.com a second time.
    pub last_check: Option<u64>,
}

/// How long an automatic check waits before it may run again.
const CHECK_INTERVAL: u64 = 24 * 60 * 60;

/// Seconds since the Unix epoch, or 0 for a clock set before it.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// Whether the automatic check may run, given when it last finished. A clock that moved backwards
/// counts as due, so a timezone or NTP jump cannot hold the check off for the rest of the year.
pub fn is_due(last: Option<u64>, now: u64) -> bool {
    match last {
        None => true,
        Some(last) if now < last => true,
        Some(last) => now - last >= CHECK_INTERVAL,
    }
}

pub fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("inkbear").join("settings"))
}

pub fn parse_settings(text: &str) -> Settings {
    let mut settings = Settings::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "check_updates" => {
                settings.check_updates = matches!(value.trim(), "on" | "true" | "yes");
            }
            "last_check" => settings.last_check = value.trim().parse().ok(),
            _ => {}
        }
    }
    settings
}

pub fn load_settings() -> Settings {
    settings_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|text| parse_settings(&text))
        .unwrap_or_default()
}

pub fn save_settings(settings: &Settings) -> std::io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no config directory"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, settings_text(settings))
}

/// The file's contents, kept separate from the write so the format can be tested without a disk.
pub fn settings_text(settings: &Settings) -> String {
    let mut body = String::from(
        "# InkBear settings. One key per line.\n\
         #\n\
         # check_updates = on lets InkBear ask github.com for the newest release, at most once a\n\
         # day. Nothing is sent anywhere while this is off.\n",
    );
    body.push_str(if settings.check_updates {
        "check_updates = on\n"
    } else {
        "check_updates = off\n"
    });
    if let Some(last) = settings.last_check {
        body.push_str(&format!("last_check = {last}\n"));
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_field_by_field() {
        let older = Version::parse("0.9.0").unwrap();
        assert!(Version::parse("v0.10.0").unwrap() > older);
        assert!(Version::parse("0.9.1").unwrap() > older);
        assert!(!(Version::parse("0.8.9").unwrap() > older));
        assert_eq!(Version::parse("v0.3.0").unwrap().to_string(), "0.3.0");
    }

    #[test]
    fn a_tag_needs_exactly_three_parts() {
        assert!(Version::parse("0.3").is_none());
        assert!(Version::parse("0.3.0.1").is_none());
        assert!(Version::parse("nightly").is_none());
        assert!(Version::parse("").is_none());
    }

    #[test]
    fn settings_read_their_switch_and_ignore_comments() {
        assert!(!parse_settings("").check_updates);
        assert!(parse_settings("check_updates = on\n").check_updates);
        assert!(!parse_settings("check_updates = off\n").check_updates);
        assert!(parse_settings("# check_updates = off\ncheck_updates = true\n").check_updates);
    }

    #[test]
    fn settings_survive_a_trip_through_their_text() {
        let on = Settings {
            check_updates: true,
            last_check: Some(1_796_569_531),
        };
        assert_eq!(parse_settings(&settings_text(&on)), on);

        let off = Settings {
            check_updates: false,
            last_check: None,
        };
        assert_eq!(parse_settings(&settings_text(&off)), off);
        assert_eq!(parse_settings("last_check = 42\n").last_check, Some(42));
        assert_eq!(parse_settings("last_check = soon\n").last_check, None);
    }

    #[test]
    fn a_check_is_due_once_a_day_has_passed() {
        assert!(is_due(None, 1_000), "the first check is always due");
        assert!(!is_due(Some(1_000), 1_000), "not twice in the same second");
        assert!(!is_due(Some(1_000), 1_000 + CHECK_INTERVAL - 1));
        assert!(is_due(Some(1_000), 1_000 + CHECK_INTERVAL));
        assert!(
            is_due(Some(2_000), 1_000),
            "a clock that went backwards must not hold the check off"
        );
    }

    #[test]
    fn the_package_version_is_what_this_build_reports() {
        assert_eq!(current().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn a_release_url_names_its_tag() {
        assert_eq!(
            tag_from_url("https://github.com/Aureustaur/InkBear/releases/tag/v0.3.0").as_deref(),
            Some("v0.3.0")
        );
        assert!(tag_from_url("https://github.com/Aureustaur/InkBear/releases/latest").is_none());
        assert!(tag_from_url("").is_none());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("inkbear-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch directory");
        dir
    }

    #[test]
    fn a_download_that_matches_its_sidecar_replaces_the_binary() {
        let dir = scratch("replace");
        let staged = dir.join("new");
        fs::write(&staged, b"new bits").expect("staged download");
        let sidecar = dir.join("new.sha256");
        let digest = crate::app::sha256_file(&staged).expect("digest of the download");
        fs::write(&sidecar, format!("{digest}\n")).expect("sidecar");
        let target = dir.join("inkbear");
        fs::write(&target, b"old bits").expect("installed copy");

        replace_with(&staged, &sidecar, &target).expect("a matching download installs");

        assert_eq!(fs::read(&target).expect("target"), b"new bits");
        assert_eq!(
            fs::metadata(&target)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777,
            0o755,
            "the installed copy is executable"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_download_that_disagrees_with_its_sidecar_leaves_the_binary_alone() {
        let dir = scratch("refuse");
        let staged = dir.join("new");
        fs::write(&staged, b"new bits").expect("staged download");
        let sidecar = dir.join("new.sha256");
        fs::write(&sidecar, format!("{}\n", "0".repeat(64))).expect("sidecar");
        let target = dir.join("inkbear");
        fs::write(&target, b"old bits").expect("installed copy");

        let err = replace_with(&staged, &sidecar, &target).expect_err("a bad digest is refused");

        assert!(err.contains("does not match"), "{err}");
        assert_eq!(fs::read(&target).expect("target"), b"old bits");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Live: asks github.com. Ignored by default, because the gate and CI run without a network.
    #[test]
    #[ignore = "needs github.com"]
    fn the_live_check_finds_a_version_tag() {
        let tag = latest_tag().expect("github.com should answer");
        assert!(Version::parse(&tag).is_some(), "{tag}");
    }

    /// Live: fetches a published asset and its sidecar, the same two requests the Update button
    /// makes, and stops before anything is installed. Ignored for the same reason.
    #[test]
    #[ignore = "needs github.com"]
    fn the_live_download_agrees_with_its_published_sidecar() {
        let dir = scratch("live-download");
        let binary = dir.join("inkbear");
        let sidecar = dir.join("inkbear.sha256");
        fetch(&url("v0.3.0", ASSET), &binary).expect("the asset downloads");
        fetch(&url("v0.3.0", &format!("{ASSET}.sha256")), &sidecar).expect("the sidecar downloads");

        let published = fs::read_to_string(&sidecar)
            .expect("sidecar text")
            .trim()
            .to_string();
        let downloaded = crate::app::sha256_file(&binary).expect("digest of the download");

        assert_eq!(downloaded, published);
        assert!(fs::metadata(&binary).expect("metadata").len() > 1_000_000);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Live: the whole button, against a copy in a temp directory rather than this process's own
    /// binary. Downloads a published release, checks it against its sidecar, replaces the copy, and
    /// runs the result, so the chain is proved end to end without touching an install.
    #[test]
    #[ignore = "needs github.com"]
    fn the_live_install_replaces_a_copy_end_to_end() {
        let dir = scratch("live-install");
        let target = dir.join("inkbear");
        fs::write(&target, b"an older copy").expect("seed the copy");

        install_into("v0.3.0", &target).expect("the published release installs");

        let sidecar = dir.join("published.sha256");
        fetch(&url("v0.3.0", &format!("{ASSET}.sha256")), &sidecar).expect("the sidecar downloads");
        let published = fs::read_to_string(&sidecar)
            .expect("sidecar text")
            .trim()
            .to_string();
        assert_eq!(
            crate::app::sha256_file(&target).expect("digest of the installed copy"),
            published,
            "the installed copy is the published asset"
        );

        let mode = fs::metadata(&target)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o755, "the installed copy is executable");

        let output = Command::new(&target)
            .arg("--version")
            .output()
            .expect("the installed copy runs");
        assert!(output.status.success(), "{output:?}");
        let reported = String::from_utf8_lossy(&output.stdout);
        assert!(reported.contains("inkbear 0.3.0"), "{reported}");

        let _ = fs::remove_dir_all(&dir);
    }
}
