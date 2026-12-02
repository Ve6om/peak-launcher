//! Smaller copies of modpack banner art. Packs often ship 2560px screenshots
//! as their banner while Peak shows them a few hundred pixels tall, and the
//! web view keeps every picture decoded at full size. A copy sized for the
//! screen looks the same and takes a fraction of the memory.

use super::net;
use super::paths::Paths;
use crate::error::{Error, Result};
use sha1::{Digest, Sha1};
use std::path::PathBuf;

/// Wide enough for the largest banner on a high-DPI screen.
const MAX_WIDTH: u32 = 1600;
/// Don't download anything bigger than this for a banner.
const MAX_BYTES: usize = 30 * 1024 * 1024;

/// The cached small copy of a banner, made on first use. Returns its path and
/// whether it was just made (so the page can reload a copy it had cached).
pub async fn banner(paths: &Paths, url: &str) -> Result<(PathBuf, bool)> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(Error::msg("Not a web picture"));
    }
    let dir = paths.cache().join("banners");
    let out = dir.join(format!("{}.jpg", hex::encode(Sha1::digest(url.as_bytes()))));
    if out.is_file() {
        return Ok((out, false));
    }
    let res = net::client().get(url).send().await?.error_for_status()?;
    if res.content_length().is_some_and(|n| n as usize > MAX_BYTES) {
        return Err(Error::msg("Banner is too big"));
    }
    let bytes = res.bytes().await?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::msg("Banner is too big"));
    }
    tokio::fs::create_dir_all(&dir).await?;
    let out2 = out.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let img = image::load_from_memory(&bytes).map_err(|e| Error::msg(format!("Couldn't read the banner: {e}")))?;
        let img = if img.width() > MAX_WIDTH { img.resize(MAX_WIDTH, u32::MAX, image::imageops::FilterType::Triangle) } else { img };
        // Unique temporary name: two windows may ask for the same banner at once.
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let tmp = out2.with_extension(format!("{nanos}.part"));
        let file = std::fs::File::create(&tmp)?;
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 86);
        enc.encode_image(&img.to_rgb8()).map_err(|e| Error::msg(e.to_string()))?;
        drop(enc);
        if std::fs::rename(&tmp, &out2).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))??;
    Ok((out, true))
}
