//! BasicIntl against V8's answers, as the C++ suite checks it (packages/desktop/tests/test_main.cpp,
//! `intl_fallback_matches_v8_on_the_basic_cases` and `intl_fallback_refuses_a_date_out_of_range`).

mod common;

use twidget_intl::BasicIntl;
use twidget_json::Json;

/// The three spaces V8 uses (U+00A0, U+202F, U+2009) as one, as the fixture says to compare.
fn spaces(s: &[u8]) -> Vec<u8> {
    let mut out = s.to_vec();
    for sp in ["\u{a0}", "\u{202f}", "\u{2009}"] {
        let sp = sp.as_bytes();
        let mut next = Vec::with_capacity(out.len());
        let mut i = 0;
        while i < out.len() {
            if out[i..].starts_with(sp) {
                next.push(b' ');
                i += sp.len();
            } else {
                next.push(out[i]);
                i += 1;
            }
        }
        out = next;
    }
    out
}

/// The C++'s `intlMismatches`: one line per case whose answer differs from V8's.
fn mismatches(basic_only: bool, checked: &mut usize) -> Vec<String> {
    let intl = BasicIntl;
    let mut bad = Vec::new();
    for c in common::cases() {
        if basic_only && !c.get("basic").as_bool(false) {
            continue;
        }
        *checked += 1;
        let got = intl.format(c.get("request"));
        let want = c.get("expected");
        let ok = if want.is_string() {
            spaces(&got) == spaces(want.as_str())
        } else if let Some(g) = Json::parse(&got) {
            if want.is_array() {
                g.is_array()
                    && g.size() == want.size()
                    && (0..want.size()).all(|i| {
                        g.at(i).get("type").as_str() == want.at(i).get("type").as_str()
                            && spaces(g.at(i).get("value").as_str()) == spaces(want.at(i).get("value").as_str())
                    })
            } else {
                g.is_object() && want.obj().iter().all(|(k, v)| g.get(k).dump() == v.dump())
            }
        } else {
            false
        };
        if !ok {
            bad.push(format!("{} → {}, want {}", c.get("request").dump_lossy(), String::from_utf8_lossy(&got), want.dump_lossy()));
        }
    }
    bad
}

#[test]
fn matches_v8_on_the_basic_cases() {
    let mut checked = 0;
    let bad = mismatches(true, &mut checked);
    assert!(bad.is_empty(), "{} of {checked} basic cases differ:\n{}", bad.len(), bad.join("\n"));
    assert!(checked > 100, "only {checked} basic cases");
    eprintln!("{checked} basic cases match V8");
}

/// The cases the fixture does not mark `basic` are outside what BasicIntl approximates; the C++ does not check
/// them either. They still answer, and the count of those that happen to match is reported.
#[test]
fn the_other_cases_answer() {
    let mut checked_all = 0;
    let all_bad = mismatches(false, &mut checked_all);
    let mut checked_basic = 0;
    mismatches(true, &mut checked_basic);
    eprintln!("{} of {} non-basic cases differ from V8 (not checked, as in the C++)", all_bad.len(), checked_all - checked_basic);
    assert!(checked_all > checked_basic);
}

fn parts(value: &str) -> String {
    let req = Json::parse(format!(
        "{{\"kind\":\"dateParts\",\"value\":{value},\"opts\":{{\"weekday\":\"long\",\"month\":\"long\",\"year\":\"numeric\",\"second\":\"numeric\",\"fractionalSecondDigits\":3}}}}"
    ));
    match req {
        Some(req) => String::from_utf8(BasicIntl.format(&req)).expect("UTF-8"),
        None => "bad request".to_string(),
    }
}

#[test]
fn refuses_a_date_out_of_range() {
    let invalid = "[{\"type\":\"literal\",\"value\":\"Invalid Date\"}]";
    for value in ["1e300", "-1e300", "8640000000000001", "-8640000000000001", "9.3e21", "-9.3e21", "1e999"] {
        assert_eq!(parts(value), invalid, "{value}");
    }
    for value in ["8.64e15", "-8.64e15", "-62198755200000", "-1000000000000", "-1", "32535215999000", "32535216000000", "32535244800000"] {
        let got = parts(value);
        let list = Json::parse(&got).expect("parts are JSON");
        let named = list.at(0).get("type").as_str() == b"weekday"
            && list.at(0).get("value").as_str().len() >= 6
            && list.at(2).get("type").as_str() == b"month"
            && list.at(2).get("value").as_str().len() >= 3;
        // The C++ also accepts "Invalid Date" where the C library converts no such time; the Rust converts every one.
        assert!(named, "{value} is a date with real names → {got}");
    }
    assert!(
        parts("0").starts_with("[{\"type\":\"weekday\",\"value\":\"Thursday\"},{\"type\":\"literal\",\"value\":\", \"},{\"type\":\"month\",\"value\":\"January\"}"),
        "{}",
        parts("0")
    );
    assert!(
        parts("32535215999999").contains(
            "{\"type\":\"month\",\"value\":\"December\"},{\"type\":\"literal\",\"value\":\" \"},{\"type\":\"year\",\"value\":\"3000\"}"
        ),
        "{}",
        parts("32535215999999")
    );
}

#[test]
fn unknown_kinds_answer_nothing() {
    assert!(BasicIntl.format(&Json::parse("{\"kind\":\"nope\"}").unwrap()).is_empty());
    assert!(BasicIntl.format(&Json::Null).is_empty());
}
