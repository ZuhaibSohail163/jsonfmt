//! Test doubles for the ports (Task 1020). They return canned results and
//! record every call so tests can assert on what the use cases did.

use std::sync::{Arc, Mutex};

use crate::application::ports::{FormatConverter, JsonParser, JsonSerializer};
use crate::domain::{
    ConvertOptions, DomainError, FormatOptions, JsonDocument, JsonValue, Limits, OutputFormat,
};

#[derive(Debug)]
pub struct FakeJsonParser {
    result: Result<JsonDocument, DomainError>,
    calls: Mutex<Vec<String>>,
}

impl FakeJsonParser {
    pub fn returning(result: Result<JsonDocument, DomainError>) -> Self {
        Self {
            result,
            calls: Mutex::new(Vec::new()),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl JsonParser for FakeJsonParser {
    fn parse(&self, input: &str, _limits: &Limits) -> Result<JsonDocument, DomainError> {
        self.calls.lock().unwrap().push(input.to_string());
        self.result.clone()
    }
}

#[derive(Debug)]
pub struct FakeSerializer {
    pretty: String,
    compact: String,
    pretty_calls: Mutex<Vec<(String, FormatOptions)>>,
    compact_calls: Mutex<Vec<(String, bool)>>,
}

impl FakeSerializer {
    pub fn new(pretty: &str, compact: &str) -> Self {
        Self {
            pretty: pretty.into(),
            compact: compact.into(),
            pretty_calls: Mutex::new(Vec::new()),
            compact_calls: Mutex::new(Vec::new()),
        }
    }

    pub fn pretty_calls(&self) -> Vec<(String, FormatOptions)> {
        self.pretty_calls.lock().unwrap().clone()
    }

    pub fn compact_calls(&self) -> Vec<(String, bool)> {
        self.compact_calls.lock().unwrap().clone()
    }
}

impl JsonSerializer for FakeSerializer {
    fn pretty(&self, value: &JsonValue, options: &FormatOptions) -> String {
        self.pretty_calls
            .lock()
            .unwrap()
            .push((value.to_string(), *options));
        self.pretty.clone()
    }

    fn compact(&self, value: &JsonValue, sort_keys: bool) -> String {
        self.compact_calls
            .lock()
            .unwrap()
            .push((value.to_string(), sort_keys));
        self.compact.clone()
    }
}

pub type ConverterCalls = Arc<Mutex<Vec<(String, ConvertOptions)>>>;

#[derive(Debug)]
pub struct FakeConverter {
    target: OutputFormat,
    result: Result<String, DomainError>,
    calls: ConverterCalls,
}

impl FakeConverter {
    pub fn new(target: OutputFormat, result: Result<String, DomainError>) -> Self {
        Self {
            target,
            result,
            calls: Arc::default(),
        }
    }

    /// Shared handle so tests can inspect calls after boxing the fake.
    pub fn calls_handle(&self) -> ConverterCalls {
        Arc::clone(&self.calls)
    }
}

impl FormatConverter for FakeConverter {
    fn target(&self) -> OutputFormat {
        self.target
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push((value.to_string(), *options));
        self.result.clone()
    }
}
