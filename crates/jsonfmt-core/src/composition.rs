//! Composition root: the only place that wires concrete infrastructure into
//! the application layer. Keeping this outside `application` means use cases
//! and `AppContext` depend on ports, never on adapters.

use crate::application::AppContext;
use crate::domain::Limits;
use crate::infrastructure::{
    CsvConverter, JsonSchemaGenerator, JsonWriter, SerdeJsonParser, TypeScriptGenerator,
    XmlConverter, YamlConverter,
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
        Self::from_parts(
            Box::new(SerdeJsonParser),
            Box::new(JsonWriter),
            vec![
                Box::new(XmlConverter),
                Box::new(CsvConverter),
                Box::new(YamlConverter),
                Box::new(TypeScriptGenerator),
                Box::new(JsonSchemaGenerator),
            ],
            limits,
        )
    }
}

impl Default for AppContext {
    fn default() -> Self {
        Self::new()
    }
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
