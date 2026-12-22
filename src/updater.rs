use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    Downloading(String),
    Applied(String),
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Clone)]
pub struct UpdaterHandle {
    pub status: Arc<Mutex<UpdateStatus>>,
}

impl UpdaterHandle {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(UpdateStatus::Idle)),
        }
    }

    pub fn current_status(&self) -> UpdateStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(UpdateStatus::Idle)
    }

    pub fn spawn_check_and_update(&self, repo: String, auto_apply: bool) {
        let status_arc = Arc::clone(&self.status);
        std::thread::spawn(move || {
            {
                if let Ok(mut s) = status_arc.lock() {
                    *s = UpdateStatus::Checking;
                }
            }
            match check_and_maybe_apply(&repo, auto_apply, &status_arc) {
                Ok(msg) => {
                    if let Ok(mut s) = status_arc.lock() {
                        *s = msg;
                    }
                }
                Err(e) => {
                    if let Ok(mut s) = status_arc.lock() {
                        *s = UpdateStatus::Error(e.to_string());
                    }
                }
            }
        });
    }
}

fn check_and_maybe_apply(
    repo: &str,
    auto_apply: bool,
    status_arc: &Arc<Mutex<UpdateStatus>>,
) -> Result<UpdateStatus> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo.trim());
    let resp = ureq::get(&url)
        .set("User-Agent", &format!("RustReader/{}", CURRENT_VERSION))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| anyhow!("Falha ao consultar GitHub Releases: {}", e))?;

    let release: GithubRelease = resp
        .into_json()
        .context("Resposta inválida da API de Releases do GitHub")?;

    let latest_ver = release.tag_name.trim_start_matches('v').to_string();
    if !is_newer_version(&latest_ver, CURRENT_VERSION) {
        return Ok(UpdateStatus::UpToDate(CURRENT_VERSION.to_string()));
    }

    if !auto_apply {
        return Ok(UpdateStatus::Applied(format!(
            "Nova versão {} disponível (auto-atualização desativada).",
            latest_ver
        )));
    }

    let asset = select_platform_asset(&release.assets)
        .ok_or_else(|| anyhow!("Nenhum pacote compatível encontrado na release {}", latest_ver))?;

    if let Ok(mut s) = status_arc.lock() {
        *s = UpdateStatus::Downloading(latest_ver.clone());
    }

    let bytes = download_bytes(&asset.browser_download_url)?;

    // Verify SHA-256 if a matching .sha256 asset is published
    let sha_name = format!("{}.sha256", asset.name);
    if let Some(sha_asset) = release.assets.iter().find(|a| a.name == sha_name) {
        if let Ok(sha_bytes) = download_bytes(&sha_asset.browser_download_url) {
            let expected = String::from_utf8_lossy(&sha_bytes)
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_lowercase();
            if expected.len() == 64 {
                let actual = hex::encode(Sha256::digest(&bytes));
                if actual != expected {
                    return Err(anyhow!(
                        "Falha na verificação de integridade SHA-256 para {}",
                        asset.name
                    ));
                }
            }
        }
    }

    apply_platform_update(&asset.name, &bytes, &latest_ver)
}

fn select_platform_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    #[cfg(target_os = "linux")]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with(".tar.xz") && a.name.to_lowercase().contains("linux"))
    }
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.ends_with(".exe") && a.name.to_lowercase().contains("setup"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".exe")))
    }
}

fn download_bytes(url: &str) -> Result<Vec<u8>> {
    let resp = ureq::get(url)
        .set("User-Agent", &format!("RustReader/{}", CURRENT_VERSION))
        .call()
        .map_err(|e| anyhow!("Erro ao baixar pacote: {}", e))?;
    let mut reader = resp.into_reader();
    let mut buf = Vec::new();
    reader
        .read_to_end(&mut buf)
        .context("Erro ao ler stream de download")?;
    Ok(buf)
}

fn apply_platform_update(_asset_name: &str, bytes: &[u8], version: &str) -> Result<UpdateStatus> {
    #[cfg(target_os = "linux")]
    {
        let mut tar_bytes = Vec::new();
        let mut cursor = std::io::Cursor::new(bytes);
        lzma_rs::xz_decompress(&mut cursor, &mut tar_bytes)
            .map_err(|e| anyhow!("Falha ao descompactar .tar.xz: {:?}", e))?;

        let mut archive = tar::Archive::new(std::io::Cursor::new(tar_bytes));
        let tmp_dir = tempfile::tempdir().context("Falha ao criar diretório temporário")?;
        let mut new_bin_path: Option<PathBuf> = None;

        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?.to_path_buf();
            if path.file_name().and_then(|n| n.to_str()) == Some("rustreader") {
                let dest = tmp_dir.path().join("rustreader.new");
                entry.unpack(&dest)?;
                new_bin_path = Some(dest);
                break;
            }
        }

        let new_bin = new_bin_path.ok_or_else(|| anyhow!("Binário 'rustreader' não encontrado no pacote"))?;
        let current_exe = std::env::current_exe().context("Não foi possível localizar executável atual")?;

        // Atomic replace in the same directory if writable
        let staged = current_exe.with_extension("new");
        if std::fs::copy(&new_bin, &staged).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755));
            }
            if std::fs::rename(&staged, &current_exe).is_ok() {
                return Ok(UpdateStatus::Applied(format!(
                    "Atualizado para v{}! Reinicie o RustReader para usar a nova versão.",
                    version
                )));
            }
            let _ = std::fs::remove_file(&staged);
        }

        // Fallback: save to ~/.local/bin/rustreader
        if let Some(home) = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()) {
            let local_bin = home.join(".local/bin/rustreader");
            if let Some(parent) = local_bin.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::copy(&new_bin, &local_bin)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&local_bin, std::fs::Permissions::from_mode(0o755));
            }
            return Ok(UpdateStatus::Applied(format!(
                "Nova versão v{} baixada em {}.",
                version,
                local_bin.display()
            )));
        }

        Err(anyhow!("Sem permissão para substituir o binário atual"))
    }

    #[cfg(target_os = "windows")]
    {
        let tmp_dir = std::env::temp_dir();
        let installer_path = tmp_dir.join(format!("RustReader-{}-Setup.exe", version));
        std::fs::write(&installer_path, bytes)
            .context("Falha ao gravar instalador de atualização")?;
        std::process::Command::new(&installer_path)
            .arg("--silent-update")
            .spawn()
            .context("Falha ao iniciar instalador de atualização")?;
        Ok(UpdateStatus::Applied(format!(
            "Atualização para v{} iniciada em segundo plano.",
            version
        )))
    }
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut parts = s.trim_start_matches('v').split('.').map(|p| {
            p.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        });
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(candidate) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn test_version_comparison() {
        assert!(is_newer_version("0.1.1", "0.1.0"));
        assert!(is_newer_version("v0.2.0", "0.1.9"));
        assert!(!is_newer_version("0.1.1", "0.1.1"));
        assert!(!is_newer_version("0.1.0", "0.1.1"));
    }
}
