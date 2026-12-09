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
                if let Some(opened_at) = record.opened_at {
                    if opened_at.elapsed() >= timeout {
                        record.state = CircuitBreakerState::HalfOpen;
                        record.half_open_in_flight = 0;
                        record.consecutive_successes = 0;
                    }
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
