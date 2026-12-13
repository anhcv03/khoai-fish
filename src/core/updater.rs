use serde::Deserialize;
use std::{
    error::Error,
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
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
    Restarting,
}

impl UpdateStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Checking => "Checking release...",
            Self::Downloading => "Downloading installer...",
            Self::Installing => "Installing update...",
            Self::Restarting => "Restarting...",
        }
    }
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

pub fn check_latest() -> Result<Option<String>, Box<dyn Error>> {
    Ok(latest_asset()?.map(|(version, _)| version))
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

#[cfg(target_os = "linux")]
fn replace_portable_file(source: &Path, target: &Path) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let suffix = format!("{}", std::process::id());
    let staged = target.with_extension(format!("update-{suffix}"));
    let backup = target.with_extension(format!("backup-{suffix}"));
    if backup.exists() {
        return Err("Portable update backup already exists".into());
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)?;
    if let Err(error) = fs::copy(source, &staged) {
        let _ = fs::remove_file(&staged);
        return Err(error.into());
    }
    let had_old = target.exists();
    if had_old {
        if let Err(error) = fs::rename(target, &backup) {
            let _ = fs::remove_file(&staged);
            return Err(error.into());
        }
    }
    if let Err(error) = fs::rename(&staged, target) {
        if had_old {
            let _ = fs::rename(&backup, target);
        }
        let _ = fs::remove_file(&staged);
        return Err(error.into());
    }
    Ok(had_old.then_some(backup))
}

#[cfg(target_os = "linux")]
fn swap_portable_files(extracted: &Path, target_dir: &Path) -> Result<(), Box<dyn Error>> {
    let source_dir = extracted.join("usr/bin");
    let fish = target_dir.join("khoai-fish");
    let ui = target_dir.join("khoai-fish-ui");
    let fish_backup = replace_portable_file(&source_dir.join("khoai-fish"), &fish)?;
    let ui_backup = match replace_portable_file(&source_dir.join("khoai-fish-ui"), &ui) {
        Ok(backup) => backup,
        Err(error) => {
            let _ = fs::remove_file(&fish);
            if let Some(backup) = fish_backup {
                let _ = fs::rename(backup, fish);
            }
            return Err(error);
        }
    };
    if let Some(backup) = fish_backup {
        fs::remove_file(backup)?;
    }
    if let Some(backup) = ui_backup {
        fs::remove_file(backup)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_portable(package: &Path) -> Result<(), Box<dyn Error>> {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let staging = Path::new("/tmp").join(format!("khoai-fish-{nonce}-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let extracted = staging.join("extract");
    let result = (|| {
        let status = Command::new("dpkg-deb")
            .arg("--extract")
            .arg(package)
            .arg(&extracted)
            .status()?;
        if !status.success() {
            return Err("Package extraction failed".into());
        }
        let daemon = super::daemon::binary_path()?;
        let target_dir = daemon.parent().ok_or("Invalid portable binary path")?;
        super::daemon::stop()?;
        swap_portable_files(&extracted, target_dir)
    })();
    let _ = fs::remove_dir_all(staging);
    result
}

#[cfg(target_os = "linux")]
pub fn relaunch_ui() -> Result<(), Box<dyn Error>> {
    let ui = super::daemon::binary_path()?.with_file_name("khoai-fish-ui");
    Command::new(ui).spawn()?;
    Ok(())
}

pub fn update(mut progress: impl FnMut(UpdateStage)) -> Result<UpdateOutcome, Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    let system_package = installed_deb()?;
    progress(UpdateStage::Checking);
    let Some((version, url)) = latest_asset()? else {
        return Ok(UpdateOutcome::Current);
    };
    progress(UpdateStage::Downloading);
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let path: PathBuf = if cfg!(windows) {
        std::env::temp_dir().join(format!("khoai-fish-setup-{nonce}.exe"))
    } else {
        Path::new("/tmp").join(format!("khoai-fish-{version}-{nonce}.deb"))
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
            .status();
        let _ = fs::remove_file(&path);
        if !status.as_ref().is_ok_and(|status| status.success()) {
            return Err(format!("Installer failed: {status:?}").into());
        }
        progress(UpdateStage::Restarting);
        std::thread::sleep(Duration::from_millis(350));
        return Ok(UpdateOutcome::Installed);
    }
    #[cfg(target_os = "linux")]
    {
        let result = if system_package {
            (|| {
                super::daemon::stop()?;
                let status = Command::new("pkexec")
                    .arg("/usr/bin/apt-get")
                    .arg("install")
                    .arg("-y")
                    .arg(&path)
                    .stdin(Stdio::null())
                    .status()?;
                if status.success() {
                    Ok(())
                } else {
                    Err("Package installation failed".into())
                }
            })()
        } else {
            install_portable(&path)
        };
        let _ = fs::remove_file(&path);
        if let Err(error) = result {
            let _ = super::daemon::start();
            return Err(error);
        }
        progress(UpdateStage::Restarting);
        super::daemon::start()?;
        std::thread::sleep(Duration::from_millis(350));
        return Ok(UpdateOutcome::Installed);
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    Err("Installer updates are unsupported on this platform".into())
}

pub fn run_cli() -> Result<(), Box<dyn Error>> {
    match update(|stage| println!("{}", stage.label()))? {
        UpdateOutcome::Current => println!("Already up to date"),
        UpdateOutcome::Installed => {
            #[cfg(target_os = "linux")]
            relaunch_ui()?;
            println!("Update installed");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use super::swap_portable_files;
    use super::version_parts;

    #[test]
    fn compares_release_versions_numerically() {
        assert!(version_parts("0.1.12").unwrap() > version_parts("0.1.9").unwrap());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn portable_swap_restores_both_files_when_second_copy_fails() {
        let root = std::env::temp_dir().join(format!("khoai-swap-test-{}", std::process::id()));
        let extracted = root.join("extract");
        let source = extracted.join("usr/bin");
        let target = root.join("portable");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(source.join("khoai-fish"), "new fish").unwrap();
        std::fs::write(target.join("khoai-fish"), "old fish").unwrap();
        std::fs::write(target.join("khoai-fish-ui"), "old ui").unwrap();
        assert!(swap_portable_files(&extracted, &target).is_err());
        assert_eq!(
            std::fs::read_to_string(target.join("khoai-fish")).unwrap(),
            "old fish"
        );
        assert_eq!(
            std::fs::read_to_string(target.join("khoai-fish-ui")).unwrap(),
            "old ui"
        );
        std::fs::write(source.join("khoai-fish-ui"), "new ui").unwrap();
        swap_portable_files(&extracted, &target).unwrap();
        assert_eq!(
            std::fs::read_to_string(target.join("khoai-fish")).unwrap(),
            "new fish"
        );
        assert_eq!(
            std::fs::read_to_string(target.join("khoai-fish-ui")).unwrap(),
            "new ui"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
