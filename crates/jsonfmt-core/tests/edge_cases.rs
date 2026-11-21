//! Adapter edge cases and resource limits with deterministic outcomes
//! (Tasks 1028, 1070).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use std::time::{Duration, Instant};

use jsonfmt_core::{
    AppContext, ConvertJson, ConvertOptions, DomainError, ErrorCategory, FormatJson, FormatOptions,
    Limits, MinifyJson, OutputFormat, ValidateJson,
};

fn validate(ctx: &AppContext, input: &str) -> Result<(), DomainError> {
    ctx.validate(&ValidateJson {
        input: input.into(),
    })
    .map(|_| ())
}

#[test]
fn unicode_and_escapes_survive_every_operation() {
    let ctx = AppContext::new();
    let input = r#"{"k\u00e9y":"\ud83d\ude00 \u0000 \"\\\/ \u2028","日本":"語"}"#;
    let min = ctx
        .minify(&MinifyJson {
            input: input.into(),
            sort_keys: false,
        })
        .unwrap();
    assert_eq!(
        min,
        "{\"kéy\":\"😀 \\u0000 \\\"\\\\/ \u{2028}\",\"日本\":\"語\"}"
    );
    let back: serde_json::Value = serde_json::from_str(&min).unwrap();
    let orig: serde_json::Value = serde_json::from_str(input).unwrap();
    assert_eq!(back, orig);
    // XML cannot carry U+0000: explicit conversion error, never a crash.
    let err = ctx
        .convert(&ConvertJson {
            input: input.into(),
            target: OutputFormat::Xml,
            options: ConvertOptions::default(),
        })
        .unwrap_err();
    assert_eq!(err.category(), ErrorCategory::Conversion);
    // YAML escapes it.
    let yaml = ctx
        .convert(&ConvertJson {
            input: input.into(),
            target: OutputFormat::Yaml,
            options: ConvertOptions::default(),
        })
        .unwrap();
    assert!(yaml.contains("\\u0000"), "{yaml}");
}

#[test]
fn depth_limit_boundaries() {
    let ctx = AppContext::new();
    let max = Limits::DEFAULT_MAX_DEPTH;
    let at_limit = format!("{}{}", "[".repeat(max), "]".repeat(max));
    assert!(validate(&ctx, &at_limit).is_ok());
    let over = format!("{}{}", "[".repeat(max + 1), "]".repeat(max + 1));
    let err = validate(&ctx, &over).unwrap_err();
    assert_eq!(
        err,
        DomainError::NestingTooDeep {
            max,
            line: 1,
            column: max + 1
        }
    );
    assert_eq!(err.category().exit_code(), 5);
    // An unterminated deep document hits the depth limit, not a stack overflow.
    let hostile = "{\"a\":".repeat(100_000);
    assert!(matches!(
        validate(&ctx, &hostile),
        Err(DomainError::NestingTooDeep { .. })
    ));
    let hostile = "[".repeat(1_000_000);
    assert!(matches!(
        validate(&ctx, &hostile),
        Err(DomainError::NestingTooDeep { .. })
    ));
}

#[test]
fn deep_but_allowed_documents_convert_without_overflow() {
    let ctx = AppContext::new();
    let d = Limits::DEFAULT_MAX_DEPTH;
    let deep = format!("{}1{}", "{\"a\":".repeat(d), "}".repeat(d));
    for target in [OutputFormat::Xml, OutputFormat::Yaml] {
        assert!(
            ctx.convert(&ConvertJson {
                input: deep.clone(),
                target,
                options: ConvertOptions::default()
            })
            .is_ok()
        );
    }
    assert!(
        ctx.format(&FormatJson {
            input: deep,
            options: FormatOptions::default()
        })
        .is_ok()
    );
}

#[test]
fn size_limit_applies_to_every_command() {
    let ctx = AppContext::with_limits(Limits::new(16, 10).unwrap());
    let input = "[1,2,3,4,5,6,7,8,9]".to_string();
    let results = [
        ctx.format(&FormatJson {
            input: input.clone(),
            options: FormatOptions::default(),
        })
        .map(|_| ()),
        ctx.minify(&MinifyJson {
            input: input.clone(),
            sort_keys: false,
        })
        .map(|_| ()),
        ctx.validate(&ValidateJson {
            input: input.clone(),
        })
        .map(|_| ()),
        ctx.convert(&ConvertJson {
            input,
            target: OutputFormat::Yaml,
            options: ConvertOptions::default(),
        })
        .map(|_| ()),
    ];
    for r in results {
        assert_eq!(
            r,
            Err(DomainError::InputTooLarge {
                size: Some(19),
                max: 16
            })
        );
    }
}

#[test]
fn malformed_documents_never_panic() {
    let ctx = AppContext::new();
    let cases = [
        "{",
        "}",
        "[",
        "]",
        "[,]",
        "{,}",
        "{\"a\"}",
        "{\"a\":}",
        "{:1}",
        "[1 2]",
        "\"",
        "\"\\",
        "\"\\u12\"",
        "tru",
        "nul",
        "-",
        "1.",
        ".5",
        "1e",
        "+1",
        "0x10",
        "[1]]",
        "{\"a\":1}}",
        "\u{0}",
        "[\"\t\"]",
        "'a'",
        "[undefined]",
        "{a:1}",
        "\u{FEFF}\u{FEFF}{}",
    ];
    for input in cases {
        let err = validate(&ctx, input).unwrap_err();
        assert_eq!(
            err.category(),
            ErrorCategory::InvalidInput,
            "{input:?}: {err}"
        );
        assert!(
            err.location().is_some() || matches!(err, DomainError::EmptyInput),
            "{input:?}"
        );
    }
}

#[test]
fn ten_megabyte_document_is_processed_in_bounded_time() {
    // Task 1040/1076 fixture size. Generated, so the repository stays small.
    let mut s = String::from("[");
    let mut i = 0u64;
    while s.len() < 10 * 1024 * 1024 {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"id\":{i},\"name\":\"user {i}\",\"tags\":[\"a\",\"b\"],\"score\":{}.5,\"ok\":true}}",
            i % 100
        ));
        i += 1;
    }
    s.push(']');
    let ctx = AppContext::new();
    let start = Instant::now();
    let pretty = ctx
        .format(&FormatJson {
            input: s.clone(),
            options: FormatOptions::default(),
        })
        .unwrap();
    let min = ctx
        .minify(&MinifyJson {
            input: pretty,
            sort_keys: false,
        })
        .unwrap();
    assert_eq!(min, s);
    let xml = ctx
        .convert(&ConvertJson {
            input: s,
            target: OutputFormat::Xml,
            options: ConvertOptions::default(),
        })
        .unwrap();
    assert!(xml.starts_with("<?xml"));
    // Generous bound so slow debug CI runners pass; benchmarks track real numbers.
    assert!(
        start.elapsed() < Duration::from_secs(120),
        "took {:?}",
        start.elapsed()
    );
}
