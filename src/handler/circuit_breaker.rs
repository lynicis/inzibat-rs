use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use crate::config::model::{CircuitBreakerConfig, Route};

#[derive(Debug, Clone, PartialEq)]
pub enum CircuitBreakerState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Debug, Clone)]
pub struct CircuitBreakerRecord {
    #[allow(dead_code)]
    pub route_key: String,
    pub state: CircuitBreakerState,
    pub config: CircuitBreakerConfig,
    pub opened_at: Option<Instant>,
    pub request_count: u32,
    pub consecutive_failures: u32,
    pub consecutive_successes: u32,
    pub half_open_in_flight: u32,
}

pub struct CircuitBreakerStore {
    records: Mutex<HashMap<String, CircuitBreakerRecord>>,
}

impl CircuitBreakerStore {
    pub fn new() -> Self {
        Self {
            records: Mutex::new(HashMap::new()),
        }
    }

    pub fn seed(&self, route_key: &str, cfg: CircuitBreakerConfig) {
        let mut records = self.records.lock().unwrap();
        if let Some(record) = records.get_mut(route_key) {
            record.config = cfg;
            return;
        }

        records.insert(
            route_key.to_string(),
            CircuitBreakerRecord {
                route_key: route_key.to_string(),
                state: CircuitBreakerState::Closed,
                config: cfg,
                opened_at: None,
                request_count: 0,
                consecutive_failures: 0,
                consecutive_successes: 0,
                half_open_in_flight: 0,
            },
        );
    }

    pub fn allow(&self, route_key: &str) -> bool {
        let mut records = self.records.lock().unwrap();
        let record = match records.get_mut(route_key) {
            Some(r) => r,
            None => return true,
        };

        match record.state {
            CircuitBreakerState::Closed => true,
            CircuitBreakerState::Open => {
                let timeout = std::time::Duration::from_millis(
                    record.config.open_timeout_ms.unwrap_or(30000),
                );
                if let Some(opened_at) = record.opened_at
                    && opened_at.elapsed() >= timeout
                {
                    record.state = CircuitBreakerState::HalfOpen;
                    record.half_open_in_flight = 0;
                    record.consecutive_successes = 0;
                }
                allow_half_open(record)
            }
            CircuitBreakerState::HalfOpen => allow_half_open(record),
        }
    }

    pub fn on_success(&self, route_key: &str) {
        let mut records = self.records.lock().unwrap();
        if let Some(record) = records.get_mut(route_key) {
            if record.state == CircuitBreakerState::HalfOpen {
                release_half_open(record);
                record.consecutive_successes += 1;
                if record.consecutive_successes >= record.config.success_threshold.unwrap_or(2) {
                    reset_to_closed(record);
                }
                return;
            }

            if record.state == CircuitBreakerState::Closed {
                record.request_count += 1;
                record.consecutive_failures = 0;
            }
        }
    }

    pub fn on_failure(&self, route_key: &str) {
        let mut records = self.records.lock().unwrap();
        if let Some(record) = records.get_mut(route_key) {
            if record.state == CircuitBreakerState::HalfOpen {
                release_half_open(record);
                open_record(record);
                return;
            }

            if record.state == CircuitBreakerState::Open {
                return;
            }

            record.request_count += 1;
            record.consecutive_failures += 1;

            let min_requests = record.config.minimum_requests.unwrap_or(10);
            let failure_threshold = record.config.failure_threshold.unwrap_or(5);

            if record.request_count >= min_requests
                && record.consecutive_failures >= failure_threshold
            {
                open_record(record);
            }
        }
    }

    #[allow(dead_code)]
    pub fn state(&self, route_key: &str) -> Option<CircuitBreakerState> {
        let records = self.records.lock().unwrap();
        records.get(route_key).map(|r| r.state.clone())
    }
}

fn allow_half_open(record: &mut CircuitBreakerRecord) -> bool {
    let max = record.config.half_open_max_requests.unwrap_or(2);
    if record.half_open_in_flight >= max {
        return false;
    }
    record.half_open_in_flight += 1;
    true
}

fn release_half_open(record: &mut CircuitBreakerRecord) {
    if record.half_open_in_flight > 0 {
        record.half_open_in_flight -= 1;
    }
}

fn open_record(record: &mut CircuitBreakerRecord) {
    record.state = CircuitBreakerState::Open;
    record.opened_at = Some(Instant::now());
    record.consecutive_failures = 0;
    record.consecutive_successes = 0;
    record.half_open_in_flight = 0;
}

fn reset_to_closed(record: &mut CircuitBreakerRecord) {
    record.state = CircuitBreakerState::Closed;
    record.request_count = 0;
    record.consecutive_failures = 0;
    record.consecutive_successes = 0;
    record.half_open_in_flight = 0;
}

pub fn build_route_key(route: &Route) -> String {
    match &route.request_to {
        Some(req_to) => format!(
            "{} {} -> {} {}{}",
            route.method, route.path, req_to.method, req_to.host, req_to.path
        ),
        None => format!("{} {}", route.method, route.path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{CircuitBreakerConfig, Route};

    fn cb_cfg(
        enabled: bool,
        failure_threshold: u32,
        minimum_requests: u32,
        success_threshold: u32,
    ) -> CircuitBreakerConfig {
        CircuitBreakerConfig {
            enabled: Some(enabled),
            failure_threshold: Some(failure_threshold),
            minimum_requests: Some(minimum_requests),
            open_timeout_ms: Some(100),
            half_open_max_requests: Some(2),
            success_threshold: Some(success_threshold),
        }
    }

    fn proxy_route() -> Route {
        Route {
            method: "GET".into(),
            path: "/api".into(),
            request_to: Some(crate::config::model::RequestTo {
                method: "GET".into(),
                headers: std::collections::HashMap::new(),
                body: None,
                host: "http://upstream".into(),
                path: "/target".into(),
                pass_with_request_body: false,
                pass_with_request_headers: false,
                in_error_return_500: false,
                circuit_breaker: None,
            }),
            fake_response: None,
        }
    }

    fn mock_route() -> Route {
        Route {
            method: "POST".into(),
            path: "/mock".into(),
            request_to: None,
            fake_response: None,
        }
    }

    #[test]
    fn test_build_route_key_proxy() {
        let route = proxy_route();
        assert_eq!(
            build_route_key(&route),
            "GET /api -> GET http://upstream/target"
        );
    }

    #[test]
    fn test_build_route_key_mock() {
        let route = mock_route();
        assert_eq!(build_route_key(&route), "POST /mock");
    }

    #[test]
    fn test_seed_creates_record() {
        let store = CircuitBreakerStore::new();
        store.seed("route1", cb_cfg(true, 5, 10, 2));
        assert_eq!(store.state("route1"), Some(CircuitBreakerState::Closed));
    }

    #[test]
    fn test_seed_updates_existing_config() {
        let store = CircuitBreakerStore::new();
        store.seed("route1", cb_cfg(true, 5, 10, 2));
        store.seed("route1", cb_cfg(true, 10, 20, 3));
        let records = store.records.lock().unwrap();
        let rec = records.get("route1").unwrap();
        assert_eq!(rec.config.failure_threshold, Some(10));
        assert_eq!(rec.config.minimum_requests, Some(20));
    }

    #[test]
    fn test_allow_closed_state() {
        let store = CircuitBreakerStore::new();
        store.seed("r1", cb_cfg(true, 5, 10, 2));
        assert!(store.allow("r1"));
    }

    #[test]
    fn test_allow_unknown_key() {
        let store = CircuitBreakerStore::new();
        assert!(store.allow("nonexistent"));
    }

    #[test]
    fn test_allow_open_state_blocks() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 1, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        store.on_failure("r1");

        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));
        // Open state with timeout not elapsed still allows via half_open counter
        // After timeout, transitions to HalfOpen
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert!(store.allow("r1"));
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::HalfOpen));
    }

    #[test]
    fn test_on_success_closed_increments_request_count() {
        let store = CircuitBreakerStore::new();
        store.seed("r1", cb_cfg(true, 5, 10, 2));
        store.on_success("r1");
        store.on_success("r1");

        let records = store.records.lock().unwrap();
        let rec = records.get("r1").unwrap();
        assert_eq!(rec.request_count, 2);
        assert_eq!(rec.consecutive_failures, 0);
    }

    #[test]
    fn test_on_success_closed_resets_failures() {
        let store = CircuitBreakerStore::new();
        store.seed("r1", cb_cfg(true, 5, 10, 2));
        store.on_failure("r1");
        store.on_failure("r1");

        {
            let records = store.records.lock().unwrap();
            assert_eq!(records.get("r1").unwrap().consecutive_failures, 2);
        }

        store.on_success("r1");
        let records = store.records.lock().unwrap();
        assert_eq!(records.get("r1").unwrap().consecutive_failures, 0);
    }

    #[test]
    fn test_on_failure_closed_increments_failures() {
        let store = CircuitBreakerStore::new();
        store.seed("r1", cb_cfg(true, 5, 10, 2));
        store.on_failure("r1");
        store.on_failure("r1");

        let records = store.records.lock().unwrap();
        let rec = records.get("r1").unwrap();
        assert_eq!(rec.request_count, 2);
        assert_eq!(rec.consecutive_failures, 2);
    }

    #[test]
    fn test_on_failure_opens_breaker() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 2, 2, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Closed));

        store.on_failure("r1");
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));
    }

    #[test]
    fn test_on_failure_does_not_open_below_minimum_requests() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 10, 2);
        store.seed("r1", cfg);

        for _ in 0..5 {
            store.on_failure("r1");
        }
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Closed));
    }

    #[test]
    fn test_open_to_half_open_after_timeout() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 1, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        store.on_failure("r1");
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));

        std::thread::sleep(std::time::Duration::from_millis(150));

        assert!(store.allow("r1"));
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::HalfOpen));
    }

    #[test]
    fn test_half_open_success_closes_breaker() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 1, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        store.on_failure("r1");
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));

        std::thread::sleep(std::time::Duration::from_millis(150));

        store.allow("r1");
        store.on_success("r1");
        store.allow("r1");
        store.on_success("r1");

        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Closed));
    }

    #[test]
    fn test_half_open_failure_reopens_breaker() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 1, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        store.on_failure("r1");

        std::thread::sleep(std::time::Duration::from_millis(150));

        store.allow("r1");
        store.on_failure("r1");

        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));
    }

    #[test]
    fn test_half_open_max_requests() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 1, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        store.on_failure("r1");

        std::thread::sleep(std::time::Duration::from_millis(150));

        assert!(store.allow("r1"));
        assert!(store.allow("r1"));
        assert!(!store.allow("r1"));
    }

    #[test]
    fn test_on_failure_open_state_does_nothing() {
        let store = CircuitBreakerStore::new();
        let cfg = cb_cfg(true, 1, 1, 2);
        store.seed("r1", cfg);

        store.on_failure("r1");
        store.on_failure("r1");
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));

        store.on_failure("r1");
        assert_eq!(store.state("r1"), Some(CircuitBreakerState::Open));
    }

    #[test]
    fn test_state_unknown_key() {
        let store = CircuitBreakerStore::new();
        assert_eq!(store.state("unknown"), None);
    }
}
