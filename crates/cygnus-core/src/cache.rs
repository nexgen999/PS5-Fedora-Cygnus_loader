//! Cache d'images sur disque.
//!
//! Les jaquettes, bannières et captures sont des URL externes. Le cache les
//! télécharge une fois, les range par empreinte SHA-256 et les relit ensuite
//! sans réseau. Un fichier absent, vide ou corrompu est simplement retéléchargé.

use base64::Engine;
use reqwest::header::{ACCEPT, USER_AGENT};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub bytes: u64,
    pub files: u64,
    pub dir: String,
}

#[derive(Clone, Debug)]
pub struct CachedImageData {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub cached: bool,
}

#[derive(Clone)]
pub struct ImageCache {
    dir: PathBuf,
    client: reqwest::Client,
}

impl ImageCache {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(40))
            .redirect(reqwest::redirect::Policy::limited(10))
            .user_agent(format!("CygnusLoader/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        Self { dir, client }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn key(url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url.trim().as_bytes());
        format!("{:x}", hasher.finalize())
    }

    fn entry_path(&self, url: &str) -> PathBuf {
        self.dir.join(format!("{}.img", Self::key(url)))
    }

    fn read_valid(path: &Path) -> Option<(Vec<u8>, String)> {
        let meta = fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_IMAGE_BYTES {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let mime = sniff_image_mime(&bytes)?;
        Some((bytes, mime.to_string()))
    }

    /// Renvoie l'image depuis le cache, ou la télécharge et la met en cache.
    pub async fn get(&self, raw_url: &str) -> Result<CachedImageData, String> {
        let url = raw_url.trim();
        if !crate::models::is_http_url(url) {
            return Err("Adresse d'image invalide.".to_string());
        }
        if crate::models::is_default_cover_url(url) {
            return Err("jaquette par défaut".to_string());
        }
        let path = self.entry_path(url);
        if let Some((bytes, mime)) = Self::read_valid(&path) {
            return Ok(CachedImageData {
                bytes,
                mime,
                cached: true,
            });
        }
        if path.exists() {
            let _ = fs::remove_file(&path);
        }

        let resp = self
            .client
            .get(url)
            .header(ACCEPT, "image/avif,image/webp,image/apng,image/*,*/*;q=0.8")
            .header(reqwest::header::REFERER, referer_for(url))
            .send()
            .await
            .map_err(|e| format!("Téléchargement de l'image impossible : {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Image refusée par le serveur (HTTP {}).", resp.status().as_u16()));
        }
        if let Some(len) = resp.content_length() {
            if len > MAX_IMAGE_BYTES {
                return Err("Image trop volumineuse pour le cache.".to_string());
            }
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Lecture de l'image impossible : {e}"))?
            .to_vec();
        if bytes.is_empty() {
            return Err("Image vide.".to_string());
        }
        if bytes.len() as u64 > MAX_IMAGE_BYTES {
            return Err("Image trop volumineuse pour le cache.".to_string());
        }
        let Some(mime) = sniff_image_mime(&bytes) else {
            return Err("Le contenu reçu n'est pas une image.".to_string());
        };

        let _ = fs::create_dir_all(&self.dir);
        let tmp = path.with_extension(format!("img.tmp.{}", std::process::id()));
        if fs::write(&tmp, &bytes).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
        Ok(CachedImageData {
            bytes,
            mime: mime.to_string(),
            cached: false,
        })
    }

    pub fn stats(&self) -> CacheStats {
        let mut stats = CacheStats {
            bytes: 0,
            files: 0,
            dir: self.dir.to_string_lossy().to_string(),
        };
        collect_stats(&self.dir, &mut stats.bytes, &mut stats.files);
        stats
    }

    pub fn clear(&self) -> Result<CacheStats, String> {
        if self.dir.exists() {
            fs::remove_dir_all(&self.dir).map_err(|e| format!("Nettoyage du cache impossible : {e}"))?;
        }
        fs::create_dir_all(&self.dir).map_err(|e| format!("Création du cache impossible : {e}"))?;
        Ok(self.stats())
    }

    /// Encode une image en data URL pour l'interface Tauri.
    pub fn to_data_url(data: &CachedImageData) -> String {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&data.bytes);
        format!("data:{};base64,{}", data.mime, b64)
    }
}

fn referer_for(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| {
            let host = u.host_str()?;
            Some(format!("{}://{}/", u.scheme(), host))
        })
        .unwrap_or_else(|| "https://www.google.com/".to_string())
}

/// Détecte le type d'image par ses octets. Renvoie `None` si ce n'est pas une image.
pub fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        return Some("image/png");
    }
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return Some("image/jpeg");
    }
    if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" {
            return Some("image/avif");
        }
        if brand == b"heic" || brand == b"heix" || brand == b"mif1" {
            return Some("image/heic");
        }
    }
    if bytes.len() >= 2 && &bytes[..2] == b"BM" {
        return Some("image/bmp");
    }
    // SVG : texte XML commençant par <svg ou <?xml ... <svg
    let head = &bytes[..bytes.len().min(1024)];
    let text = String::from_utf8_lossy(head);
    let trimmed = text.trim_start();
    if trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && trimmed.to_lowercase().contains("<svg")) {
        return Some("image/svg+xml");
    }
    None
}

fn collect_stats(dir: &Path, bytes: &mut u64, files: &mut u64) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_stats(&path, bytes, files);
        } else if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                *bytes += meta.len();
                *files += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_des_images() {
        assert_eq!(sniff_image_mime(b"\x89PNG\r\n\x1a\nxxxx"), Some("image/png"));
        assert_eq!(sniff_image_mime(&[0xFF, 0xD8, 0xFF, 0x00]), Some("image/jpeg"));
        assert_eq!(sniff_image_mime(b"RIFFxxxxWEBPxxxx"), Some("image/webp"));
        assert_eq!(sniff_image_mime(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>"), Some("image/svg+xml"));
        assert_eq!(sniff_image_mime(b"<html>pas une image</html>"), None);
        assert_eq!(sniff_image_mime(b""), None);
    }
}
