use std::collections::HashMap;
use std::time::Duration;

use reqwest::Client;
use thiserror::Error;

#[derive(Debug, Error)]
#[error("request failed: {0}")]
pub struct HttpClientError(pub String);

pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub struct RetryConfig {
    pub max_retries: u32,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
    pub backoff_multiplier: f64,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_backoff: Duration::from_millis(100),
            max_backoff: Duration::from_secs(2),
            backoff_multiplier: 2.0,
        }
    }
}

pub struct HttpClient {
    client: Client,
    retry_config: RetryConfig,
}

impl HttpClient {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(100)
            .build()
            .expect("failed to build HTTP client");

        Self {
            client,
            retry_config: RetryConfig::default(),
        }
    }

    pub async fn do_request(
        &self,
        method: &str,
        url: &str,
        headers: HashMap<String, Vec<String>>,
        body: Option<Vec<u8>>,
    ) -> Result<HttpResponse, HttpClientError> {
        let mut last_err = None;

        for attempt in 0..=self.retry_config.max_retries {
            if attempt > 0 {
                let backoff = self.calculate_backoff(attempt - 1);
                tokio::time::sleep(backoff).await;
            }

            let mut builder = self.client.request(parse_method(method), url);

            for (key, values) in &headers {
                for value in values {
                    builder = builder.header(key.as_str(), value.as_str());
                }
            }

            if !headers.contains_key("content-type") {
                builder = builder.header("content-type", "application/json");
            }

            if let Some(ref body) = body {
                builder = builder.body(body.clone());
            }

            match builder.send().await {
                Ok(resp) => {
                    let status = resp.status().as_u16();
                    if status >= 500 {
                        last_err = Some(HttpClientError(format!("server error: {}", status)));
                        if is_idempotent(method) && attempt < self.retry_config.max_retries {
                            continue;
                        }
                        return Err(last_err.unwrap());
                    }

                    let body = resp
                        .bytes()
                        .await
                        .map_err(|e| HttpClientError(e.to_string()))?;

                    return Ok(HttpResponse {
                        status,
                        body: body.to_vec(),
                    });
                }
                Err(e) => {
                    last_err = Some(HttpClientError(e.to_string()));
                    if is_idempotent(method) && attempt < self.retry_config.max_retries {
                        continue;
                    }
                    return Err(last_err.unwrap());
                }
            }
        }

        Err(last_err
            .unwrap_or_else(|| HttpClientError("request failed after all retries".to_string())))
    }

    fn calculate_backoff(&self, attempt: u32) -> Duration {
        let backoff = self.retry_config.initial_backoff.as_millis() as f64
            * self.retry_config.backoff_multiplier.powi(attempt as i32);

        // ±20% jitter
        let jitter = 0.8 + 0.4 * rand::random::<f64>();
        let backoff = backoff * jitter;

        let max = self.retry_config.max_backoff.as_millis() as f64;
        Duration::from_millis(backoff.min(max) as u64)
    }
}

fn parse_method(method: &str) -> reqwest::Method {
    match method {
        "GET" => reqwest::Method::GET,
        "POST" => reqwest::Method::POST,
        "PUT" => reqwest::Method::PUT,
        "PATCH" => reqwest::Method::PATCH,
        "DELETE" => reqwest::Method::DELETE,
        _ => reqwest::Method::GET,
    }
}

fn is_idempotent(method: &str) -> bool {
    matches!(method, "GET" | "PUT" | "DELETE")
}

#[allow(dead_code)]
pub fn is_unforwardable_header(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "host"
            | "content-length"
            | "transfer-encoding"
            | "connection"
            | "keep-alive"
            | "upgrade"
            | "proxy-connection"
            | "te"
            | "trailer"
            | "proxy-authorization"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_method_get() {
        assert_eq!(parse_method("GET"), reqwest::Method::GET);
    }

    #[test]
    fn test_parse_method_post() {
        assert_eq!(parse_method("POST"), reqwest::Method::POST);
    }

    #[test]
    fn test_parse_method_put() {
        assert_eq!(parse_method("PUT"), reqwest::Method::PUT);
    }

    #[test]
    fn test_parse_method_patch() {
        assert_eq!(parse_method("PATCH"), reqwest::Method::PATCH);
    }

    #[test]
    fn test_parse_method_delete() {
        assert_eq!(parse_method("DELETE"), reqwest::Method::DELETE);
    }

    #[test]
    fn test_parse_method_unknown_defaults_to_get() {
        assert_eq!(parse_method("OPTIONS"), reqwest::Method::GET);
        assert_eq!(parse_method("HEAD"), reqwest::Method::GET);
        assert_eq!(parse_method(""), reqwest::Method::GET);
    }

    #[test]
    fn test_is_idempotent_get() {
        assert!(is_idempotent("GET"));
    }

    #[test]
    fn test_is_idempotent_put() {
        assert!(is_idempotent("PUT"));
    }

    #[test]
    fn test_is_idempotent_delete() {
        assert!(is_idempotent("DELETE"));
    }

    #[test]
    fn test_is_idempotent_post_false() {
        assert!(!is_idempotent("POST"));
    }

    #[test]
    fn test_is_idempotent_patch_false() {
        assert!(!is_idempotent("PATCH"));
    }

    #[test]
    fn test_is_unforwardable_header_host() {
        assert!(is_unforwardable_header("host"));
        assert!(is_unforwardable_header("Host"));
        assert!(is_unforwardable_header("HOST"));
    }

    #[test]
    fn test_is_unforwardable_header_content_length() {
        assert!(is_unforwardable_header("content-length"));
    }

    #[test]
    fn test_is_unforwardable_header_transfer_encoding() {
        assert!(is_unforwardable_header("transfer-encoding"));
    }

    #[test]
    fn test_is_unforwardable_header_connection() {
        assert!(is_unforwardable_header("connection"));
    }

    #[test]
    fn test_is_unforwardable_header_keep_alive() {
        assert!(is_unforwardable_header("keep-alive"));
    }

    #[test]
    fn test_is_unforwardable_header_upgrade() {
        assert!(is_unforwardable_header("upgrade"));
    }

    #[test]
    fn test_is_unforwardable_header_proxy_connection() {
        assert!(is_unforwardable_header("proxy-connection"));
    }

    #[test]
    fn test_is_unforwardable_header_te() {
        assert!(is_unforwardable_header("te"));
    }

    #[test]
    fn test_is_unforwardable_header_trailer() {
        assert!(is_unforwardable_header("trailer"));
    }

    #[test]
    fn test_is_unforwardable_header_proxy_authorization() {
        assert!(is_unforwardable_header("proxy-authorization"));
    }

    #[test]
    fn test_is_unforwardable_header_custom_allowed() {
        assert!(!is_unforwardable_header("x-custom-header"));
        assert!(!is_unforwardable_header("authorization"));
        assert!(!is_unforwardable_header("content-type"));
    }

    #[test]
    fn test_retry_config_default() {
        let cfg = RetryConfig::default();
        assert_eq!(cfg.max_retries, 3);
        assert_eq!(cfg.initial_backoff, Duration::from_millis(100));
        assert_eq!(cfg.max_backoff, Duration::from_secs(2));
        assert_eq!(cfg.backoff_multiplier, 2.0);
    }

    #[test]
    fn test_http_client_new() {
        let client = HttpClient::new();
        assert_eq!(client.retry_config.max_retries, 3);
    }

    #[test]
    fn test_calculate_backoff_within_bounds() {
        let client = HttpClient::new();
        for _ in 0..100 {
            let backoff = client.calculate_backoff(0);
            let ms = backoff.as_millis();
            assert!((80..=120).contains(&ms), "backoff attempt 0: {}ms", ms);
        }
    }

    #[test]
    fn test_calculate_backoff_increases_with_attempt() {
        let client = HttpClient::new();
        let b0 = client.calculate_backoff(0).as_millis();
        let b2 = client.calculate_backoff(2).as_millis();
        assert!(b2 > b0);
    }

    #[test]
    fn test_calculate_backoff_capped_at_max() {
        let client = HttpClient::new();
        let backoff = client.calculate_backoff(20);
        assert!(backoff.as_millis() <= 2000);
    }

    #[test]
    fn test_http_response_struct() {
        let resp = HttpResponse {
            status: 200,
            body: b"hello".to_vec(),
        };
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"hello");
    }

    #[test]
    fn test_http_client_error_display() {
        let err = HttpClientError("connection refused".into());
        assert_eq!(format!("{}", err), "request failed: connection refused");
    }
}
