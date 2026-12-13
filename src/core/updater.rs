use serde::Deserialize;
use std::{
    error::Error,
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const RELEASE_API: &str = "https://api.github.com/repos/khoai-tay-lab/khoai-fish/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

pub enum UpdateOutcome {
    Current,
    Installed,
}

#[derive(Clone, Copy)]
pub enum UpdateStage {
    Checking,
    Downloading,
    Installing,
}

fn curl() -> Command {
    Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
}

fn version_parts(version: &str) -> Result<Vec<u64>, Box<dyn Error>> {
    Ok(version
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()?)
}

fn latest_asset() -> Result<Option<(String, String)>, Box<dyn Error>> {
    let output = curl()
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "--user-agent",
            "khoai-fish-updater",
            RELEASE_API,
        ])
        .output()?;
    if !output.status.success() {
        return Err(format!("Release check failed: {}", output.status).into());
    }
    let release: Release = serde_json::from_slice(&output.stdout)?;
    let version = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    if version_parts(version)? <= version_parts(env!("CARGO_PKG_VERSION"))? {
        return Ok(None);
    }
    let name = if cfg!(windows) {
        "khoai-fish-setup.exe".to_owned()
    } else {
        format!("khoai-fish_{version}_amd64.deb")
    };
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| format!("Release asset {name} is missing"))?;
    if !asset
        .browser_download_url
        .starts_with("https://github.com/khoai-tay-lab/khoai-fish/releases/download/")
    {
        return Err("Unexpected release asset URL".into());
    }
    Ok(Some((version.to_owned(), asset.browser_download_url)))
}

fn download(url: &str, path: &Path) -> Result<(), Box<dyn Error>> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    drop(file);
    let status = curl()
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--retry",
            "2",
            "--connect-timeout",
            "10",
            "--max-time",
            "300",
            "--output",
        ])
        .arg(path)
        .arg(url)
        .status();
    if !status.as_ref().is_ok_and(|status| status.success()) {
        let _ = fs::remove_file(path);
        return Err(format!("Installer download failed: {status:?}").into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn installed_deb() -> Result<bool, Box<dyn Error>> {
    let current = std::env::current_exe()?.canonicalize()?;
    if current != Path::new("/usr/bin/khoai-fish-ui") && current != Path::new("/usr/bin/khoai-fish")
    {
        return Ok(false);
    }
    let output = Command::new("dpkg-query")
        .args(["-S", "/usr/bin/khoai-fish"])
        .output()?;
    Ok(output.status.success()
        && String::from_utf8_lossy(&output.stdout).starts_with("khoai-fish:"))
}

pub fn update(mut progress: impl FnMut(UpdateStage)) -> Result<UpdateOutcome, Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    if !installed_deb()? {
        return Err("Installer updates require the Debian package".into());
    }
    progress(UpdateStage::Checking);
    let Some((version, url)) = latest_asset()? else {
        return Ok(UpdateOutcome::Current);
    };
    progress(UpdateStage::Downloading);
    let path: PathBuf = if cfg!(windows) {
        std::env::temp_dir().join(format!("khoai-fish-setup-{}.exe", std::process::id()))
    } else {
        Path::new("/tmp").join(format!("khoai-fish-{version}-{}.deb", std::process::id()))
    };
    download(&url, &path)?;
    progress(UpdateStage::Installing);
    #[cfg(target_os = "windows")]
    {
        let status = Command::new(&path)
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
            ])
            .stdin(Stdio::null())
            .status()?;
        let _ = fs::remove_file(&path);
        if !status.success() {
            return Err(format!("Installer failed: {status}").into());
        }
        return Ok(UpdateOutcome::Installed);
    }
    #[cfg(target_os = "linux")]
    {
        super::daemon::stop()?;
        let status = Command::new("pkexec")
            .arg("/usr/bin/apt-get")
            .arg("install")
            .arg("-y")
            .arg(&path)
            .stdin(Stdio::null())
            .status();
        let _ = fs::remove_file(&path);
        let installed = status.is_ok_and(|status| status.success());
        if !installed {
            let _ = super::daemon::start();
            return Err("Package installation failed".into());
        }
        super::daemon::start()?;
        return Ok(UpdateOutcome::Installed);
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Err("Installer updates are unsupported on this platform".into())
}

#[cfg(test)]
mod tests {
    use super::version_parts;

    #[test]
    fn compares_release_versions_numerically() {
        assert!(version_parts("0.1.12").unwrap() > version_parts("0.1.9").unwrap());
    }
}
