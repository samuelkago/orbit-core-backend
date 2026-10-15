use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use url::Url;

use crate::error::{AppError, AppResult};

#[derive(Clone)]
pub struct ObjectStorage {
    endpoint: Option<String>,
    region: String,
    bucket: Option<String>,
    access_key: Option<String>,
    secret_key: Option<String>,
    force_path_style: bool,
    download_expiry_secs: i64,
}

impl ObjectStorage {
    pub fn new(
        endpoint: Option<String>,
        region: String,
        bucket: Option<String>,
        access_key: Option<String>,
        secret_key: Option<String>,
        force_path_style: bool,
        download_expiry_secs: i64,
    ) -> Self {
        Self { endpoint, region, bucket, access_key, secret_key, force_path_style, download_expiry_secs }
    }

    pub fn presign_get(&self, object_key: &str) -> AppResult<(String, chrono::DateTime<Utc>)> {
        self.presign("GET", object_key, None)
    }

    pub fn presign_put(&self, object_key: &str, content_type: &str) -> AppResult<(String, chrono::DateTime<Utc>)> {
        self.presign("PUT", object_key, Some(content_type))
    }

    /// Delete an object. Missing keys are treated as success (idempotent).
    pub async fn delete_object(&self, object_key: &str) -> AppResult<()> {
        let (url, _) = self.presign("DELETE", object_key, None)?;
        let response = reqwest::Client::new()
            .delete(&url)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("S3 delete failed: {e}")))?;
        let status = response.status();
        if status.is_success() || status.as_u16() == 404 {
            return Ok(());
        }
        let body = response.text().await.unwrap_or_default();
        Err(AppError::Internal(format!("S3 delete returned {status}: {body}")))
    }

    fn presign(
        &self,
        method: &str,
        object_key: &str,
        content_type: Option<&str>,
    ) -> AppResult<(String, chrono::DateTime<Utc>)> {
        let endpoint =
            self.endpoint.as_deref().ok_or_else(|| AppError::Internal("S3 endpoint is not configured".into()))?;
        let bucket = self.bucket.as_deref().ok_or_else(|| AppError::Internal("S3 bucket is not configured".into()))?;
        let access_key =
            self.access_key.as_deref().ok_or_else(|| AppError::Internal("S3 access key is not configured".into()))?;
        let secret_key =
            self.secret_key.as_deref().ok_or_else(|| AppError::Internal("S3 secret key is not configured".into()))?;
        let parsed = Url::parse(endpoint).map_err(|_| AppError::Internal("S3 endpoint is invalid".into()))?;
        let host = parsed.host_str().ok_or_else(|| AppError::Internal("S3 endpoint requires a host".into()))?;
        let host = match parsed.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.into(),
        };
        let encoded_key = object_key.split('/').map(uri_encode).collect::<Vec<_>>().join("/");
        let (request_host, canonical_uri, base) = if self.force_path_style {
            let base = endpoint.trim_end_matches('/');
            (host, format!("/{}/{}", uri_encode(bucket), encoded_key), base.to_string())
        } else {
            let scheme = parsed.scheme();
            let request_host = format!("{bucket}.{host}");
            (request_host.clone(), format!("/{encoded_key}"), format!("{scheme}://{request_host}"))
        };
        let now = Utc::now();
        let expires = self.download_expiry_secs.clamp(60, 3600);
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date = now.format("%Y%m%d").to_string();
        let scope = format!("{date}/{}/s3/aws4_request", self.region);
        let credential = format!("{access_key}/{scope}");
        let signed_headers = if content_type.is_some() { "content-type;host" } else { "host" };
        let mut query = vec![
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_string()),
            ("X-Amz-Credential", credential),
            ("X-Amz-Date", amz_date.clone()),
            ("X-Amz-Expires", expires.to_string()),
            ("X-Amz-SignedHeaders", signed_headers.to_string()),
        ];
        if method == "GET" {
            query.push(("response-content-disposition", "attachment".to_string()));
        }
        query.sort_by_key(|(key, _)| *key);
        let canonical_query = query
            .iter()
            .map(|(key, value)| format!("{}={}", uri_encode(key), uri_encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        let payload_hash = "UNSIGNED-PAYLOAD";
        let canonical_headers = match content_type {
            Some(value) => format!("content-type:{}\nhost:{request_host}\n", value.trim()),
            None => format!("host:{request_host}\n"),
        };
        let canonical_request = format!(
            "{method}\n{canonical_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let request_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let string_to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{request_hash}");
        let date_key = hmac_sha256(format!("AWS4{secret_key}").as_bytes(), date.as_bytes())?;
        let region_key = hmac_sha256(&date_key, self.region.as_bytes())?;
        let service_key = hmac_sha256(&region_key, b"s3")?;
        let signing_key = hmac_sha256(&service_key, b"aws4_request")?;
        let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes())?);
        let url = format!("{base}{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}");
        Ok((url, now + chrono::Duration::seconds(expires)))
    }
}

fn hmac_sha256(key: &[u8], value: &[u8]) -> AppResult<Vec<u8>> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(key).map_err(|_| AppError::Internal("invalid S3 signing key".into()))?;
    mac.update(value);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn uri_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::ObjectStorage;

    #[test]
    fn signs_path_style_download_without_exposing_secret() {
        let storage = ObjectStorage::new(
            Some("http://127.0.0.1:9000".into()),
            "us-east-1".into(),
            Some("orbit-resources".into()),
            Some("access".into()),
            Some("very-secret".into()),
            true,
            300,
        );
        let (url, _) = storage.presign_get("grade-4/fractions pack.pdf").unwrap();
        assert!(url.starts_with("http://127.0.0.1:9000/orbit-resources/grade-4/fractions%20pack.pdf?"));
        assert!(url.contains("X-Amz-Signature="));
        assert!(url.contains("X-Amz-Expires=300"));
        assert!(url.contains("response-content-disposition=attachment"));
        assert!(!url.contains("very-secret"));
    }

    #[test]
    fn signs_path_style_upload_with_content_type() {
        let storage = ObjectStorage::new(
            Some("http://127.0.0.1:9000".into()),
            "us-east-1".into(),
            Some("orbit-resources".into()),
            Some("access".into()),
            Some("very-secret".into()),
            true,
            300,
        );
        let (url, _) = storage.presign_put("resources/example.pdf", "application/pdf").unwrap();
        assert!(url.starts_with("http://127.0.0.1:9000/orbit-resources/resources/example.pdf?"));
        assert!(url.contains("X-Amz-SignedHeaders=content-type%3Bhost"));
        assert!(url.contains("X-Amz-Signature="));
        assert!(!url.contains("very-secret"));
    }
}
