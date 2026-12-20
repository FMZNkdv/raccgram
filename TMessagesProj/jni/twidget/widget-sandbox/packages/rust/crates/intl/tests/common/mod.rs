//! What the Intl tests share: the fixture of V8's answers (`packages/core/tests/fixtures/intl-cases.json`, the one
//! `pnpm build:desktop` copies to the C++ tests).

use std::path::PathBuf;

use twidget_json::Json;

pub fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../core/tests/fixtures/intl-cases.json")
}

/// The fixture's cases: each has `request`, `expected` and, for the ones BasicIntl answers, `basic`.
pub fn cases() -> Vec<Json> {
    let path = fixture_path();
    let text = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let root = Json::parse(&text).expect("the fixture is JSON");
    root.get("cases").arr().to_vec()
}
