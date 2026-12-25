use std::path::PathBuf;
use std::sync::OnceLock;

use crate::api::coin::Coin;
use anyhow::{Context, Result};
#[cfg(not(feature = "bundled-sapling-params"))]
use anyhow::anyhow;

#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

// Sapling parameter constants — must match those in zcash_proofs.
// Only needed when the parameters are loaded from disk (not bundled).
#[cfg(not(feature = "bundled-sapling-params"))]
const SAPLING_SPEND_NAME: &str = "sapling-spend.params";
#[cfg(not(feature = "bundled-sapling-params"))]
const SAPLING_OUTPUT_NAME: &str = "sapling-output.params";
#[cfg(not(feature = "bundled-sapling-params"))]
const SAPLING_SPEND_HASH: &str =
    "8270785a1a0d0bc77196f000ee6d221c9c9894f55307bd9357c3f0105d31ca63991ab91324160d8f53e2bbd3c2633a6eb8bdf5205d822e7f3f73edac51b2b70c";
#[cfg(not(feature = "bundled-sapling-params"))]
const SAPLING_OUTPUT_HASH: &str =
    "657e3d38dbb5cb5e7dd2970e8b03d69b4787dd907285b5a7f0790dcc8072f60bf593b32cc2d1c030e00ff5ae64bf84c5c3beb84ddc841d48264b4a171744d028";
#[cfg(not(feature = "bundled-sapling-params"))]
const SAPLING_SPEND_BYTES: u64 = 47_958_396;
#[cfg(not(feature = "bundled-sapling-params"))]
const SAPLING_OUTPUT_BYTES: u64 = 3_592_860;
#[cfg(not(feature = "bundled-sapling-params"))]
const DOWNLOAD_URL: &str = "https://download.z.cash/downloads";
/// Size of each ranged GET of a parameter file: a stalled connection, as the
/// Nym mixnet has, costs one range and its retries, not the whole file
/// (#1790).
#[cfg(not(feature = "bundled-sapling-params"))]
const RANGE_BYTES: u64 = 2 * 1024 * 1024;
/// Retries of one range: a short wait first, since every range of a file
/// waits for it.
#[cfg(not(feature = "bundled-sapling-params"))]
const RANGE_RETRY: crate::net::http::RetryPolicy = crate::net::http::RetryPolicy {
    attempts: 3,
    randomize_first: false,
    base_delay: std::time::Duration::from_millis(100),
    rate: 5.0,
};

/// Custom Sapling parameters directory, set on platforms where
/// `zcash_proofs::default_params_folder()` is not available (e.g. Android).
static SAFLING_PARAMS_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Set a custom directory for Sapling parameters.
///
/// Used on Android where the app's documents directory is passed from Dart
/// so that parameters are stored in a writable location.
#[allow(dead_code)]
pub(crate) fn set_sapling_params_dir(dir: PathBuf) {
    let _ = SAFLING_PARAMS_DIR.set(dir);
}

/// Resolve the Sapling parameters directory.
///
/// Returns the custom directory if set (via `set_sapling_params_dir`),
/// otherwise falls back to `zcash_proofs::default_params_folder()`.
#[cfg(not(feature = "bundled-sapling-params"))]
pub(crate) fn resolve_params_dir() -> Option<PathBuf> {
    SAFLING_PARAMS_DIR
        .get()
        .cloned()
        .or_else(zcash_proofs::default_params_folder)
}

/// Status of the Sapling proving parameters on disk.
#[cfg_attr(feature = "flutter", frb)]
pub struct SaplingParamsStatus {
    pub downloaded: bool,
}

/// Check whether Sapling parameters are available.
///
/// With `bundled-sapling-params` they are compiled into the binary and always
/// considered available. Otherwise checks whether they are on disk.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn check_sapling_params() -> SaplingParamsStatus {
    #[cfg(feature = "bundled-sapling-params")]
    {
        return SaplingParamsStatus { downloaded: true };
    }
    #[cfg(not(feature = "bundled-sapling-params"))]
    {
        let params_dir = resolve_params_dir();
        let downloaded = params_dir
            .map(|dir| dir.join(SAPLING_SPEND_NAME).exists() && dir.join(SAPLING_OUTPUT_NAME).exists())
            .unwrap_or(false);
        SaplingParamsStatus { downloaded }
    }
}

/// Download Sapling parameters from the z.cash download server.
///
/// Verifies file size and Blake2b hash upon download.
/// Safe to call even if they are already downloaded (no-op if valid).
/// With `bundled-sapling-params` the parameters are compiled into the binary
/// and this is a no-op.
#[cfg_attr(feature = "flutter", frb)]
pub async fn download_sapling_params(c: &Coin) -> Result<()> {
    download_sapling_params_over(&c.route(crate::pay::plan::SAPLING_PARAMS_TIMEOUT)?).await.context("Cannot download the Sapling parameters")
}

/// Downloads the parameters over `route`, the wallet's selected transport.
#[cfg_attr(feature = "flutter", frb(ignore))]
pub async fn download_sapling_params_over(route: &crate::net::http::Route) -> Result<()> {
    #[cfg(feature = "bundled-sapling-params")]
    {
        let _ = route;
        Ok(())
    }
    #[cfg(not(feature = "bundled-sapling-params"))]
    {
        let params_dir =
            resolve_params_dir().context("Could not resolve Sapling parameters directory")?;

        // Ensure the params directory exists.
        std::fs::create_dir_all(&params_dir)
            .with_context(|| format!("Failed to create params directory: {:?}", params_dir))?;

        download_and_verify(
            route,
            &params_dir,
            SAPLING_SPEND_NAME,
            SAPLING_SPEND_HASH,
            SAPLING_SPEND_BYTES,
        )
        .await
        .context("Failed to download/verify sapling-spend.params")?;

        download_and_verify(
            route,
            &params_dir,
            SAPLING_OUTPUT_NAME,
            SAPLING_OUTPUT_HASH,
            SAPLING_OUTPUT_BYTES,
        )
        .await
        .context("Failed to download/verify sapling-output.params")?;

        Ok(())
    }
}

/// GETs `url` whole, `range_bytes` at a time, each range with its own
/// retries. The server must answer every range with the bytes asked for;
/// a file over `max_bytes` is refused at its first range.
#[cfg(not(feature = "bundled-sapling-params"))]
async fn get_in_ranges(
    route: &crate::net::http::Route,
    url: &str,
    max_bytes: u64,
    range_bytes: u64,
) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let start = body.len() as u64;
        let range = vec![(
            "Range".to_owned(),
            format!("bytes={start}-{}", start + range_bytes - 1),
        )];
        let response =
            crate::net::http::http_get_with_headers(route, &[url], &range, RANGE_RETRY)
                .await
                .with_context(|| format!("Failed to download {url} from byte {start}"))?;
        let content_range = response
            .headers
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|value| value.to_str().ok());
        let (first, last, size) = match (response.status.as_u16(), content_range.and_then(parse_content_range)) {
            (206, Some(range)) => range,
            _ => return Err(anyhow!("{url} did not answer the range request")),
        };
        if first != start || last + 1 - first != response.body.len() as u64 {
            return Err(anyhow!("{url} answered a different range"));
        }
        if size > max_bytes {
            return Err(anyhow!("{url} is larger than expected"));
        }
        body.extend_from_slice(&response.body);
        if body.len() as u64 >= size {
            return Ok(body);
        }
    }
}

/// The first byte, last byte and full size of `bytes a-b/size`.
#[cfg(not(feature = "bundled-sapling-params"))]
fn parse_content_range(value: &str) -> Option<(u64, u64, u64)> {
    let (range, size) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    let (first, last, size) = (first.parse().ok()?, last.parse().ok()?, size.parse().ok()?);
    (first <= last && last < size).then_some((first, last, size))
}

/// Download a single parameter file from `download.z.cash`, verify its size
/// and Blake2b hash, then save it to the given directory.
///
/// Skips download if an already-validated file exists at the target location.
#[cfg(not(feature = "bundled-sapling-params"))]
async fn download_and_verify(
    route: &crate::net::http::Route,
    dir: &PathBuf,
    name: &str,
    expected_hash: &str,
    expected_bytes: u64,
) -> Result<PathBuf> {
    let file_path = dir.join(name);

    // Check if a valid file already exists on disk.
    if let Ok(meta) = std::fs::metadata(&file_path) {
        if meta.len() == expected_bytes {
            match std::fs::read(&file_path) {
                Ok(data) => {
                    let hash = blake2b_simd::blake2b(&data);
                    if hex::encode(hash.as_bytes()) == expected_hash {
                        tracing::info!("Sapling parameter {} already on disk, verified OK", name);
                        return Ok(file_path);
                    }
                }
                Err(e) => tracing::warn!(
                    "Could not read existing param file {:?}: {e} — will re-download",
                    file_path
                ),
            }
        }
        // File exists but is corrupt — remove it and re-download.
        tracing::warn!(
            "Sapling parameter file {:?} is corrupt or wrong size — re-downloading",
            file_path
        );
        let _ = std::fs::remove_file(&file_path);
    }

    // A 48 MB download stalls over the Nym mixnet (#1790).
    if matches!(route, crate::net::http::Route::Nym { .. }) {
        return Err(anyhow!(
            "they can't be downloaded over Nym; switch to another transport and download them from Settings"
        ));
    }

    // Download the two parts and concatenate them.
    tracing::info!("Downloading Sapling parameter {} …", name);
    let part1_url = format!("{}/{}.part.1", DOWNLOAD_URL, name);
    let mut combined = get_in_ranges(route, &part1_url, expected_bytes, RANGE_BYTES).await?;

    // The second part may be needed for files larger than the CloudFlare cache limit.
    if (combined.len() as u64) < expected_bytes {
        let part2_url = format!("{}/{}.part.2", DOWNLOAD_URL, name);
        tracing::info!(
            "Part 1 only had {} bytes — downloading {}",
            combined.len(),
            part2_url
        );
        let rest = expected_bytes - combined.len() as u64;
        combined.extend(get_in_ranges(route, &part2_url, rest, RANGE_BYTES).await?);
    }

    // Truncate to the expected size (the chain produces exactly expected_bytes).
    combined.truncate(expected_bytes as usize);

    // Verify size.
    if (combined.len() as u64) != expected_bytes {
        return Err(anyhow!(
            "{name} size mismatch: expected {expected_bytes} bytes, got {} bytes",
            combined.len()
        ));
    }

    // Verify Blake2b hash.
    let hash = blake2b_simd::blake2b(&combined);
    let hash_hex = hex::encode(hash.as_bytes());
    if hash_hex != expected_hash {
        return Err(anyhow!(
            "{name} hash mismatch:\n  expected: {expected_hash}\n  got:      {hash_hex}"
        ));
    }

    // Write the verified parameters to disk.
    std::fs::write(&file_path, &combined)
        .with_context(|| format!("Failed to write parameter file {:?}", file_path))?;

    tracing::info!("Successfully downloaded and verified {name}");
    Ok(file_path)
}

#[cfg(all(test, not(feature = "bundled-sapling-params")))]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Serves `data` to `requests` GETs, one per connection, and returns the
    /// `Range` header of each. `ranges` says whether it honours them or
    /// sends the whole body with a 200.
    async fn serve(
        data: &'static [u8],
        requests: usize,
        ranges: bool,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut seen = Vec::new();
            for _ in 0..requests {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(socket.read_u8().await.unwrap());
                }
                let request = String::from_utf8(request).unwrap().to_lowercase();
                let range = request
                    .lines()
                    .find_map(|line| line.strip_prefix("range: bytes="))
                    .unwrap()
                    .to_owned();
                let (first, last) = range.split_once('-').unwrap();
                let first: usize = first.parse().unwrap();
                let last = last.parse::<usize>().unwrap().min(data.len() - 1);
                let head = if ranges {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {first}-{last}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        data.len(),
                        last + 1 - first
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        data.len()
                    )
                };
                socket.write_all(head.as_bytes()).await.unwrap();
                let body = if ranges { &data[first..=last] } else { data };
                socket.write_all(body).await.unwrap();
                socket.shutdown().await.unwrap();
                seen.push(range);
            }
            seen
        });
        (url, server)
    }

    fn direct() -> crate::net::http::Route {
        crate::net::http::Route::Direct(reqwest::Client::builder().no_proxy().build().unwrap())
    }

    /// The file comes in ranges, one GET each, and is put back together.
    #[tokio::test]
    async fn a_file_is_fetched_range_by_range() {
        let (url, server) = serve(b"0123456789", 3, true).await;
        let body = get_in_ranges(&direct(), &url, 10, 4).await.unwrap();
        assert_eq!(body, b"0123456789");
        assert_eq!(server.await.unwrap(), ["0-3", "4-7", "8-11"]);
    }

    /// A server that sends the whole file instead of the range is refused,
    /// and so is a file larger than expected.
    #[tokio::test]
    async fn a_server_must_answer_with_the_range_asked_for() {
        let (url, _server) = serve(b"0123456789", 1, false).await;
        let error = get_in_ranges(&direct(), &url, 10, 4).await.unwrap_err();
        assert!(error.to_string().contains("did not answer the range request"), "{error}");

        let (url, _server) = serve(b"0123456789", 1, true).await;
        let error = get_in_ranges(&direct(), &url, 9, 4).await.unwrap_err();
        assert!(error.to_string().contains("larger than expected"), "{error}");
    }

    #[test]
    fn content_ranges_are_parsed() {
        assert_eq!(parse_content_range("bytes 0-3/10"), Some((0, 3, 10)));
        assert_eq!(parse_content_range("bytes 8-9/10"), Some((8, 9, 10)));
        assert_eq!(parse_content_range("bytes 8-10/10"), None);
        assert_eq!(parse_content_range("bytes 4-3/10"), None);
        assert_eq!(parse_content_range("bytes */10"), None);
        assert_eq!(parse_content_range("0-3/10"), None);
    }

    /// Over Nym, a missing file is refused before any request is made: a
    /// request would have failed on its 1 ms timeout with another error.
    #[tokio::test]
    async fn a_missing_file_is_not_downloaded_over_nym() {
        let dir = std::env::temp_dir().join(format!("zkool-sapling-nym-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let route = crate::net::http::Route::new(2, "", std::time::Duration::from_millis(1)).unwrap();
        let result = download_and_verify(
            &route,
            &dir,
            SAPLING_OUTPUT_NAME,
            SAPLING_OUTPUT_HASH,
            SAPLING_OUTPUT_BYTES,
        )
        .await;
        let _ = std::fs::remove_dir_all(&dir);
        let error = result.unwrap_err();
        assert!(error.to_string().contains("can't be downloaded over Nym"), "{error}");
    }
}
