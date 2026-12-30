//! The instruments that record while things happen: logins, requests, ticks.
//! What the kernel counts anyway is read when somebody collects.

use std::sync::Arc;
use std::time::{Duration, Instant};

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Histogram, Meter};

use super::metrics::{self, Metric};

/// The monotonic time of the instance. This crate is below the clock, so it takes the read.
pub type Now = Arc<dyn Fn() -> Instant + Send + Sync>;

/// The instruments of one instance. Without metrics it is empty, and recording
/// is a check of one pointer.
#[derive(Clone, Default)]
pub struct Instruments(Option<Arc<Set>>);

struct Set {
    now: Now,
    meter: Meter,
    db: Histogram<f64>,
    http_client: Histogram<f64>,
    http_server: Histogram<f64>,
    login: Histogram<f64>,
    tick: Histogram<f64>,
}

impl std::fmt::Debug for Instruments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Instruments")
            .field(&self.0.is_some())
            .finish()
    }
}

/// Records how long a login took when it is dropped, also when a deadline ends it.
#[derive(Debug)]
pub struct LoginTimer {
    instruments: Instruments,
    started: Option<Instant>,
    error: Option<&'static str>,
}

impl LoginTimer {
    /// The login ended by itself; `error` is the class of a failure.
    pub fn ended(mut self, error: Option<&'static str>) {
        self.error = error;
    }
}

impl Drop for LoginTimer {
    fn drop(&mut self) {
        if let (Some(set), Some(started)) = (&self.instruments.0, self.started) {
            let error = self.error.map(|class| KeyValue::new("error.type", class));
            let took = (set.now)().saturating_duration_since(started);
            set.login.record(took.as_secs_f64(), error.as_slice());
        }
    }
}

/// How a request over HTTP ended.
#[derive(Debug, Clone, Copy)]
pub enum HttpResult {
    /// The status of the response.
    Status(u16),
    /// There was no response; the class of the failure.
    Failed(&'static str),
}

impl Instruments {
    /// The histograms, made from the meter of the instance, which time with `now`.
    #[must_use]
    pub fn new(meter: &Meter, now: Now) -> Self {
        Self(Some(Arc::new(Set {
            now,
            meter: meter.clone(),
            db: histogram(meter, metrics::DB_DURATION),
            http_client: histogram(meter, metrics::HTTP_CLIENT_DURATION),
            http_server: histogram(meter, metrics::HTTP_SERVER_DURATION),
            login: histogram(meter, metrics::LOGIN_DURATION),
            tick: histogram(meter, metrics::TICK_DURATION),
        })))
    }

    /// The meter of the instance, unless metrics are off.
    #[must_use]
    pub fn meter(&self) -> Option<&Meter> {
        self.0.as_ref().map(|set| &set.meter)
    }

    /// A tick that is over.
    pub fn tick(&self, took: Duration) {
        if let Some(set) = &self.0 {
            set.tick.record(took.as_secs_f64(), &[]);
        }
    }

    /// Times a login from now on.
    #[must_use]
    pub fn login(&self) -> LoginTimer {
        LoginTimer {
            instruments: self.clone(),
            started: self.0.as_ref().map(|set| (set.now)()),
            // A login that is cut off never says how it ended.
            error: Some("timeout"),
        }
    }

    /// A request of a plugin to its database.
    pub fn db(
        &self,
        took: Duration,
        system: &'static str,
        operation: &'static str,
        error: Option<&'static str>,
    ) {
        if let Some(set) = &self.0 {
            let mut attributes = vec![
                KeyValue::new("db.system.name", system),
                KeyValue::new("db.operation.name", operation),
            ];
            attributes.extend(error.map(|class| KeyValue::new("error.type", class)));
            set.db.record(took.as_secs_f64(), &attributes);
        }
    }

    /// A request that this instance answered.
    pub fn http_server(&self, took: Duration, method: &str, status: u16) {
        if let Some(set) = &self.0 {
            let mut attributes = http(method, HttpResult::Status(status), 500);
            attributes.push(KeyValue::new("url.scheme", "http"));
            set.http_server.record(took.as_secs_f64(), &attributes);
        }
    }

    /// A request that this instance made to `host`.
    pub fn http_client(
        &self,
        took: Duration,
        method: &str,
        (host, port): (&str, u16),
        result: HttpResult,
    ) {
        if let Some(set) = &self.0 {
            let mut attributes = http(method, result, 400);
            attributes.push(KeyValue::new("server.address", host.to_owned()));
            attributes.push(KeyValue::new("server.port", i64::from(port)));
            set.http_client.record(took.as_secs_f64(), &attributes);
        }
    }
}

/// The attributes of both sides. A status from `fails` on is an error.
fn http(method: &str, result: HttpResult, fails: u16) -> Vec<KeyValue> {
    let mut attributes = vec![KeyValue::new("http.request.method", known(method))];
    match result {
        HttpResult::Status(status) => {
            attributes.push(KeyValue::new(
                "http.response.status_code",
                i64::from(status),
            ));
            if status >= fails {
                attributes.push(KeyValue::new("error.type", status.to_string()));
            }
        }
        HttpResult::Failed(class) => attributes.push(KeyValue::new("error.type", class)),
    }
    attributes
}

/// A client may send any word as the method: the conventions fold the others
/// into one, so that nobody can make series.
fn known(method: &str) -> &'static str {
    const KNOWN: [&str; 10] = [
        "CONNECT", "DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT", "QUERY", "TRACE",
    ];
    KNOWN.into_iter().find(|k| *k == method).unwrap_or("_OTHER")
}

fn histogram(meter: &Meter, m: Metric) -> Histogram<f64> {
    meter
        .f64_histogram(m.name)
        .with_unit(m.unit)
        .with_description(m.about)
        .with_boundaries(m.bounds.to_vec())
        .build()
}
