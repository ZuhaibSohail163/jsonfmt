//! Composition root: the only place that wires concrete infrastructure into
//! the application layer. Keeping this outside `application` means use cases
//! and `AppContext` depend on ports, never on adapters.

use crate::application::AppContext;
use crate::application::update::{UpdateChecker, running_version};
use crate::domain::Limits;
use crate::domain::update::ReleaseChannel;
use crate::infrastructure::update::GithubReleaseSource;
use crate::infrastructure::{
    CSharpGenerator, CsvConverter, CsvImporter, JsonLinesConverter, JsonSchemaGenerator,
    JsonWriter, PythonGenerator, RustGenerator, SerdeJsonParser, TypeScriptGenerator, XmlConverter,
    YamlConverter, YamlImporter,
};

impl AppContext {
    /// Production wiring with the default [`Limits`]. Both the CLI and the GUI
    /// use exactly this, which is what guarantees identical behavior.
    ///
    /// ```
    /// use jsonfmt_core::{AppContext, MinifyJson};
    ///
    /// let ctx = AppContext::new();
    /// let out = ctx.minify(&MinifyJson { input: "{ \"a\" : [1, 2] }".into(), sort_keys: false });
    /// assert_eq!(out.unwrap(), r#"{"a":[1,2]}"#);
    /// ```
    pub fn new() -> Self {
        Self::with_limits(Limits::default())
    }

    /// Production wiring with custom limits (used by tests of the limits).
    pub fn with_limits(limits: Limits) -> Self {
        Self::from_ports(
            Box::new(SerdeJsonParser),
            Box::new(JsonWriter),
            vec![
                Box::new(XmlConverter),
                Box::new(CsvConverter),
                Box::new(YamlConverter),
                Box::new(JsonLinesConverter),
                Box::new(TypeScriptGenerator),
                Box::new(JsonSchemaGenerator),
                Box::new(CSharpGenerator),
                Box::new(PythonGenerator),
                Box::new(RustGenerator),
            ],
            vec![Box::new(CsvImporter), Box::new(YamlImporter)],
            limits,
        )
    }
}

impl Default for AppContext {
    fn default() -> Self {
        Self::new()
    }
}

/// The production update checker (ADR 0012): the official GitHub release
/// source and the running version. This is the only constructor of the
/// network adapter; the front ends call it only when the user asks for an
/// update check (enforced by `tests/architecture.rs`). Creating the checker
/// does not touch the network; [`UpdateChecker::check`] and
/// [`UpdateChecker::report`] do.
///
/// Debug builds (tests) also read `JSONFMT_UPDATE_URL`, which may point at
/// a plain-HTTP server on 127.0.0.1 or localhost, and
/// `JSONFMT_UPDATE_TIMEOUT_MS`. Release builds ignore both.
pub fn update_checker(channel: ReleaseChannel) -> UpdateChecker {
    let checker = |source: GithubReleaseSource| {
        UpdateChecker::new(Box::new(source), running_version(), channel)
    };
    #[cfg(debug_assertions)]
    {
        if let Ok(url) = std::env::var("JSONFMT_UPDATE_URL") {
            let mut c = checker(GithubReleaseSource::with_endpoint(&url, true));
            if let Some(ms) = std::env::var("JSONFMT_UPDATE_TIMEOUT_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
            {
                c = c.with_timeout(std::time::Duration::from_millis(ms));
            }
            return c;
        }
    }
    checker(GithubReleaseSource::official())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::OutputFormat;

    #[test]
    fn default_is_the_production_wiring() {
        let ctx = AppContext::default();
        assert_eq!(ctx.limits(), &Limits::default());
        assert_eq!(ctx.supported_targets(), OutputFormat::ALL.to_vec());
        let small = Limits::new(10, 5).unwrap();
        assert_eq!(AppContext::with_limits(small).limits(), &small);
    }
}
