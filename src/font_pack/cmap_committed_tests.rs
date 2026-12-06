//! Agreement between the font reader and the committed fonts and manifest.

use std::error::Error;
use std::path::Path;

use super::cmap::{font_codepoints, font_version};

type TestResult = Result<(), Box<dyn Error>>;

/// The fields of one output in the committed manifest that the reader produced.
struct Recorded {
    name: String,
    version: Option<String>,
    codepoints: usize,
    copied_whole: bool,
}

/// Reads the outputs from the manifest's fixed layout, one field per line.
fn recorded_outputs(manifest: &str) -> Result<Vec<Recorded>, Box<dyn Error>> {
    let unquote = |value: &str| -> Result<String, Box<dyn Error>> {
        let inner = value
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .ok_or("not a string")?;
        if inner.contains('\\') {
            return Err("escaped strings are not expected".into());
        }
        Ok(inner.to_owned())
    };
    let mut outputs = Vec::new();
    let (mut name, mut version, mut codepoints) = (None, None, None);
    for line in manifest.lines() {
        let Some((key, value)) = line.trim().trim_end_matches(',').split_once(": ") else {
            continue;
        };
        match key {
            "\"name\"" => name = Some(unquote(value)?),
            "\"source_version\"" if value == "null" => version = None,
            "\"source_version\"" => version = Some(unquote(value)?),
            "\"codepoints\"" => codepoints = Some(value.parse()?),
            "\"copied_whole\"" => outputs.push(Recorded {
                name: name.take().ok_or("an output without a name")?,
                version: version.take(),
                codepoints: codepoints
                    .take()
                    .ok_or("an output without a codepoint count")?,
                copied_whole: value == "true",
            }),
            _ => {}
        }
    }
    Ok(outputs)
}

/// The committed manifest records each output's codepoint count and, for an unmodified copy,
/// the source's version string, so the reader must reproduce both from the committed files.
#[test]
fn the_committed_fonts_match_their_manifest() -> TestResult {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let outputs = recorded_outputs(&std::fs::read_to_string(dir.join("manifest.json"))?)?;
    assert!(!outputs.is_empty());
    for output in outputs {
        let data = std::fs::read(dir.join(&output.name))?;
        let found = font_codepoints(&data, &output.name)?;
        assert_eq!(found.len(), output.codepoints, "{}", output.name);
        if output.copied_whole {
            assert_eq!(font_version(&data), output.version, "{}", output.name);
        }
    }
    Ok(())
}
