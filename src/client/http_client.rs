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
