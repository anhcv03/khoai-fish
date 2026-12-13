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

#[cfg(not(target_os = "windows"))]
fn curl() -> Command {
    Command::new("curl")
}

fn windows_installer_path() -> Result<PathBuf, Box<dyn Error>> {
    let temp = std::env::temp_dir();
    let directory = if temp.is_absolute() {
        temp
    } else {
        std::env::current_dir()?.join(temp)
    };
    Ok(directory.join("khoai-fish-setup.exe"))
}

fn windows_installer_asset(assets: &[Asset]) -> Option<&Asset> {
    assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("khoai-fish-setup.exe"))
        .or_else(|| {
            assets
                .iter()
                .find(|asset| asset.name.to_ascii_lowercase().ends_with("-setup.exe"))
        })
        .or_else(|| {
            assets.iter().find(|asset| {
                let name = asset.name.to_ascii_lowercase();
                name.ends_with(".exe") && name.contains("khoai-fish")
            })
        })
}

#[cfg(target_os = "windows")]
mod windows_http {
    use std::{
        error::Error,
        ffi::c_void,
        io::{self, Write},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::Networking::WinHttp::*;

    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(Some(0)).collect()
    }

    fn failure(action: &str, url: &str) -> Box<dyn Error> {
        format!("{action} for {url}: {}", io::Error::last_os_error()).into()
    }

    pub fn get(url: &str, writer: &mut impl Write, limit: u64) -> Result<(), Box<dyn Error>> {
        let address = url
            .strip_prefix("https://")
            .ok_or("Update URL must use HTTPS")?;
        let (host, path) = address.split_once('/').ok_or("Update URL has no path")?;
        if host.is_empty() {
            return Err("Update URL has no host".into());
        }
        let path = format!("/{path}");
        unsafe {
            let session = Handle(WinHttpOpen(
                wide("khoai-fish-updater").as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ));
            if session.0.is_null() {
                return Err(failure("Cannot open HTTP session", url));
            }
            if WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, 30_000) == 0 {
                return Err(failure("Cannot set HTTP timeouts", url));
            }
            let connection = Handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0));
            if connection.0.is_null() {
                return Err(failure("Cannot connect", url));
            }
            let request = Handle(WinHttpOpenRequest(
                connection.0,
                wide("GET").as_ptr(),
                wide(&path).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ));
            if request.0.is_null() {
                return Err(failure("Cannot open request", url));
            }
            if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 {
                return Err(failure("Cannot send request", url));
            }
            if WinHttpReceiveResponse(request.0, null_mut()) == 0 {
                return Err(failure("Cannot receive response", url));
            }
            let mut status = 0_u32;
            let mut status_size = std::mem::size_of::<u32>() as u32;
            if WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut status_size,
                null_mut(),
            ) == 0
            {
                return Err(failure("Cannot read HTTP status", url));
            }
            if !(200..300).contains(&status) {
                return Err(format!("HTTP {status} for {url}").into());
            }
            let mut total = 0_u64;
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                let mut read = 0_u32;
                if WinHttpReadData(
                    request.0,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut read,
                ) == 0
                {
                    return Err(failure("Cannot read response", url));
                }
                if read == 0 {
                    break;
                }
                total += u64::from(read);
                if total > limit {
                    return Err(format!("Download exceeds size limit for {url}").into());
                }
                writer.write_all(&buffer[..read as usize])?;
            }
        }
        Ok(())
    }
}

fn version_parts(version: &str) -> Result<Vec<u64>, Box<dyn Error>> {
    Ok(version
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()?)
}

fn release_metadata() -> Result<Vec<u8>, Box<dyn Error>> {
    #[cfg(target_os = "windows")]
    {
        let mut body = Vec::new();
        windows_http::get(RELEASE_API, &mut body, 2 * 1024 * 1024)?;
        Ok(body)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let directory = std::env::current_dir()?;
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
            .output()
            .map_err(|error| {
                format!(
                    "Cannot run curl for {RELEASE_API} in {}: {error}",
                    directory.display()
                )
            })?;
        if !output.status.success() {
            return Err(format!("Release check failed: {}", output.status).into());
        }
        Ok(output.stdout)
    }
}

#[cfg(target_os = "windows")]
fn remove_zone_identifier(path: &Path) -> Result<(), Box<dyn Error>> {
    let mut stream = path.as_os_str().to_os_string();
    stream.push(":Zone.Identifier");
    match fs::remove_file(PathBuf::from(stream)) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidInput
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(format!(
            "Cannot remove Zone.Identifier from {}: {error}",
            path.display()
        )
        .into()),
    }
}

#[cfg(any(target_os = "windows", test))]
fn verify_installer(path: &Path) -> Result<(), Box<dyn Error>> {
    if !path.exists() {
        return Err(format!("Installer is missing at {}", path.display()).into());
    }
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Cannot inspect installer {}: {error}", path.display()))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(format!("Installer is empty or invalid at {}", path.display()).into());
    }
    Ok(())
}

fn latest_asset() -> Result<Option<(String, String)>, Box<dyn Error>> {
    let release: Release = serde_json::from_slice(&release_metadata()?)?;
    let version = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    if version_parts(version)? <= version_parts(env!("CARGO_PKG_VERSION"))? {
        return Ok(None);
    }
    let asset = if cfg!(windows) {
        windows_installer_asset(&release.assets)
            .ok_or("Release has no Windows installer executable")?
    } else {
        let name = format!("khoai-fish_{version}_amd64.deb");
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .ok_or_else(|| format!("Release asset {name} is missing"))?
    };
    if !asset
        .browser_download_url
        .starts_with("https://github.com/khoai-tay-lab/khoai-fish/releases/download/")
    {
        return Err("Unexpected release asset URL".into());
    }
    Ok(Some((
        version.to_owned(),
        asset.browser_download_url.clone(),
    )))
}

pub fn check_latest() -> Result<Option<String>, Box<dyn Error>> {
    Ok(latest_asset()?.map(|(version, _)| version))
}

fn download(url: &str, path: &Path) -> Result<(), Box<dyn Error>> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("Cannot create {}: {error}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(target_os = "windows")]
    {
        let mut file = file;
        let result = windows_http::get(url, &mut file, 512 * 1024 * 1024);
        drop(file);
        if let Err(error) = result {
            let _ = fs::remove_file(path);
            return Err(format!("Cannot download {url} to {}: {error}", path.display()).into());
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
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
            .status()
            .map_err(|error| {
                format!(
                    "Cannot run curl for {} in {}: {error}",
                    path.display(),
                    path.parent().unwrap_or(Path::new(".")).display()
                )
            });
        if !status.as_ref().is_ok_and(|status| status.success()) {
            let _ = fs::remove_file(path);
            return Err(format!(
                "curl download to {} in {} failed: {status:?}",
                path.display(),
                path.parent().unwrap_or(Path::new(".")).display()
            )
            .into());
        }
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
        .output()
        .map_err(|error| format!("Cannot run dpkg-query for /usr/bin in /usr/bin: {error}"))?;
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
            .status()
            .map_err(|error| {
                format!(
                    "Cannot run dpkg-deb for {} in {}: {error}",
                    package.display(),
                    staging.display()
                )
            })?;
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
    Command::new(&ui).spawn().map_err(|error| {
        format!(
            "Cannot launch {} in {}: {error}",
            ui.display(),
            ui.parent().unwrap_or(Path::new(".")).display()
        )
    })?;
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
        windows_installer_path()?
    } else {
        Path::new("/tmp").join(format!("khoai-fish-{version}-{nonce}.deb"))
    };
    #[cfg(target_os = "windows")]
    if path.exists() {
        fs::remove_file(&path)
            .map_err(|error| format!("Cannot replace installer {}: {error}", path.display()))?;
    }
    download(&url, &path)?;
    progress(UpdateStage::Installing);
    #[cfg(target_os = "windows")]
    {
        remove_zone_identifier(&path)?;
        verify_installer(&path)?;
        let directory = path.parent().ok_or("Installer path has no directory")?;
        Command::new(&path)
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
            ])
            .stdin(Stdio::null())
            .spawn()
            .map_err(|error| {
                format!(
                    "Cannot launch {} in {}: {error}",
                    path.display(),
                    directory.display()
                )
            })?;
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
                    .status()
                    .map_err(|error| {
                        format!(
                            "Cannot run pkexec for /usr/bin/apt-get in {}: {error}",
                            path.parent().unwrap_or(Path::new(".")).display()
                        )
                    })?;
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
    use super::{
        verify_installer, version_parts, windows_installer_asset, windows_installer_path, Asset,
    };

    #[test]
    fn compares_release_versions_numerically() {
        assert!(version_parts("0.1.12").unwrap() > version_parts("0.1.9").unwrap());
    }

    #[test]
    fn windows_installer_asset_and_absolute_temp_path() {
        let asset = |name: &str| Asset {
            name: name.to_owned(),
            browser_download_url: String::new(),
        };
        let assets = [
            asset("khoai-fish.exe"),
            asset("other-setup.exe"),
            asset("KHOAI-FISH-SETUP.EXE"),
        ];
        assert_eq!(
            windows_installer_asset(&assets).unwrap().name,
            "KHOAI-FISH-SETUP.EXE"
        );
        assert_eq!(
            windows_installer_asset(&assets[..2]).unwrap().name,
            "other-setup.exe"
        );
        assert_eq!(
            windows_installer_asset(&assets[..1]).unwrap().name,
            "khoai-fish.exe"
        );
        assert!(windows_installer_asset(&[asset("archive.zip")]).is_none());
        let path = windows_installer_path().unwrap();
        assert!(path.is_absolute());
        let temp = std::env::temp_dir();
        let directory = if temp.is_absolute() {
            temp
        } else {
            std::env::current_dir().unwrap().join(temp)
        };
        assert_eq!(path, directory.join("khoai-fish-setup.exe"));
        assert_eq!(path.file_name().unwrap(), "khoai-fish-setup.exe");
        let test_path =
            std::env::temp_dir().join(format!("khoai-fish-updater-test-{}", std::process::id()));
        std::fs::write(&test_path, []).unwrap();
        assert!(verify_installer(&test_path).is_err());
        std::fs::write(&test_path, [1]).unwrap();
        assert!(verify_installer(&test_path).is_ok());
        std::fs::remove_file(test_path).unwrap();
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
