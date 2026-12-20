//! The Rust BasicIntl against widget-sandbox's intl.cpp (`oracle/intl_oracle`): every request of the fixture and
//! generated variations of every kind, answered byte for byte alike. Skipped without `TWIDGET_ORACLE_DIR`;
//! `tools/gate.py` sets it.

mod common;

use twidget_intl::BasicIntl;
use twidget_json::Json;
use twidget_testkit::{Comparison, Fields, Lcg, Oracle};

/// A request as JSON text plus doubles set after the parse (a NaN, an infinity or -0, which the text cannot carry):
/// a key, or "opts.<name>" for a member of `opts`.
fn case(c: &mut Comparison, req: &Json, overrides: &[(&str, f64)]) {
    let text = req.dump();
    let mut record = Fields::new();
    record.str(&text).u32(overrides.len() as u32);
    for (key, value) in overrides {
        record.str(key.as_bytes()).f64(*value);
    }
    let rust = match Json::parse(&text) {
        None => (0, Vec::new()),
        Some(mut r) => {
            for (key, value) in overrides {
                match key.strip_prefix("opts.") {
                    Some(name) => {
                        let mut opts = r.get("opts").clone();
                        opts.set(name, *value);
                        r.set("opts", opts);
                    }
                    None => {
                        r.set(*key, *value);
                    }
                }
            }
            (1, BasicIntl.format(&r))
        }
    };
    let what = format!("{} {:?}", String::from_utf8_lossy(&text), overrides);
    c.case(&record.framed(b'f'), rust, what);
}

fn pick<'a, T>(random: &mut Lcg, list: &'a [T]) -> &'a T {
    &list[random.below(list.len())]
}

const LOCALES: &[&str] = &[
    "en-US",
    "en",
    "ru",
    "uk",
    "fr",
    "fr-CA",
    "de",
    "de-CH",
    "pt",
    "pt-BR",
    "pt-PT",
    "PT_pt",
    "pt-x-br",
    "pt-Latn-AO",
    "es",
    "es-MX",
    "it",
    "sl",
    "tr",
    "pl",
    "be",
    "cs",
    "sk",
    "lv",
    "lt",
    "ar",
    "ars",
    "he",
    "iw",
    "hr",
    "sr",
    "bs",
    "ro",
    "mo",
    "is",
    "mk",
    "si",
    "fil",
    "tl",
    "da",
    "ka",
    "az",
    "kk",
    "sq",
    "tk",
    "hi",
    "gu",
    "bn",
    "as",
    "mr",
    "ne",
    "hu",
    "sv",
    "ca",
    "ja",
    "zh-Hans-CN",
    "bg",
    "ff",
    "ak",
    "am",
    "nl",
    "id",
    "el",
    "vi",
    "uz",
    "fi",
    "nb",
    "no",
    "nn",
    "et",
    "hy",
    "ga",
    "lo",
    "ms",
    "",
    "-",
    "_x",
    "EN-us",
    "xx-YY",
    "RU_ru",
];

fn locale(random: &mut Lcg) -> Json {
    match random.below(12) {
        0 => Json::from(vec![Json::from(*pick(random, LOCALES)), Json::from("fr")]),
        1 => Json::array(),
        2 => Json::from(7),
        3 => Json::Null,
        _ => Json::from(*pick(random, LOCALES)),
    }
}

/// Doubles at the edges of what the formatting rounds, groups and converts.
fn special_numbers() -> Vec<f64> {
    vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        2.0,
        0.5,
        1.5,
        2.5,
        -2.5,
        0.125,
        0.0005,
        0.00049,
        999.9995,
        999.9994999,
        1.005,
        0.1 + 0.2,
        0.256,
        0.07,
        1234.5,
        12345.5,
        -1234.5678,
        1e6,
        1e15,
        1e15 + 0.5,
        999999999999999.9,
        1e16,
        1e21,
        1.5e21,
        123456789012345680000.0,
        1e100,
        1e300,
        f64::MAX,
        1e-7,
        1.234e-7,
        5e-324,
        f64::MIN_POSITIVE,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        11.0,
        21.0,
        101.0,
        111.0,
        1000000.0,
        2000000.0,
        0.1,
        1.1,
        1.10,
        3.0,
        4.0,
        5.0,
        12.0,
        14.0,
        22.0,
        1.25,
        99.5,
        9.995,
    ]
}

fn random_number(random: &mut Lcg) -> f64 {
    let sign = if random.chance(3) { -1.0 } else { 1.0 };
    let v = match random.below(6) {
        0 => f64::from(random.next()) / 10f64.powi(random.below(9) as i32),
        1 => f64::from_bits((u64::from(random.next()) << 33) ^ (u64::from(random.next()) << 2) ^ u64::from(random.next())),
        2 => (random.below(4000) as f64) / 2.0 / 10f64.powi(random.below(5) as i32),
        3 => f64::from(random.next()) * 10f64.powi(random.below(25) as i32),
        4 => random.below(130) as f64,
        _ => special_numbers()[random.below(special_numbers().len())],
    };
    sign * v
}

const PUNCT_STRINGS: &[&str] = &["auto", "always", "exceptZero", "negative", "never", "", "bogus"];

fn number_opts(random: &mut Lcg, overrides: &mut Vec<(&'static str, f64)>) -> Json {
    let mut o = Json::object();
    if random.chance(2) {
        o.set("style", *pick(random, &["decimal", "percent", "currency", "currency", "", "unit"]));
    }
    if random.chance(2) {
        o.set("currency", *pick(random, &["USD", "EUR", "GBP", "JPY", "KRW", "usd", "eur", "jpy", "XYZ", "X", "", "chf"]));
    }
    if random.chance(3) {
        o.set("currencyDisplay", *pick(random, &["symbol", "code", "name", "narrowSymbol", ""]));
    }
    let digits = [-1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 8.0, 15.0, 16.0, 20.0, 100.0, 101.0, 2.7, 1e10, -1e10];
    for key in ["minimumFractionDigits", "maximumFractionDigits"] {
        if random.chance(3) {
            o.set(key, *pick(random, &digits));
        }
    }
    if random.chance(4) {
        for key in ["minimumSignificantDigits", "maximumSignificantDigits"] {
            if random.chance(2) {
                o.set(key, *pick(random, &[0.0, 1.0, 2.0, 3.0, 5.0, 17.0, 21.0, 22.0, -3.0, 1.9]));
            }
        }
    }
    if random.chance(4) {
        o.set("minimumIntegerDigits", *pick(random, &[0.0, 1.0, 2.0, 5.0, 21.0, 22.0, 30.0]));
    }
    if random.chance(4) {
        match random.below(3) {
            0 => o.set("useGrouping", true),
            1 => o.set("useGrouping", false),
            _ => o.set("useGrouping", *pick(random, &["always", "min2", ""])),
        };
    }
    if random.chance(3) {
        o.set("signDisplay", *pick(random, PUNCT_STRINGS));
    }
    if random.chance(12) {
        let key = *pick(
            random,
            &["opts.maximumFractionDigits", "opts.minimumFractionDigits", "opts.maximumSignificantDigits", "opts.minimumIntegerDigits"],
        );
        overrides.push((key, *pick(random, &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.0])));
    }
    o
}

fn date_opts(random: &mut Lcg) -> Json {
    let mut o = Json::object();
    let text = ["long", "short", "narrow"];
    let numeric = ["numeric", "2-digit"];
    let fields: [(&str, &[&str]); 8] = [
        ("weekday", &text),
        ("era", &text),
        ("year", &numeric),
        ("month", &["numeric", "2-digit", "long", "short", "narrow"]),
        ("day", &numeric),
        ("hour", &numeric),
        ("minute", &numeric),
        ("second", &numeric),
    ];
    let density = 2 + random.below(4);
    for (key, values) in fields {
        if random.chance(density) {
            if random.chance(20) {
                o.set(key, 1);
            } else {
                o.set(key, *pick(random, values));
            }
        }
    }
    if random.chance(5) {
        o.set("fractionalSecondDigits", *pick(random, &[0.0, 1.0, 2.0, 3.0, 4.0, 2.5, -1.0]));
    }
    if random.chance(6) {
        o.set("timeZoneName", *pick(random, &["long", "short", "shortOffset", "longOffset", "longGeneric", "shortGeneric", ""]));
    }
    if random.chance(4) {
        o.set("hour12", random.chance(2));
    }
    if random.chance(4) {
        o.set("hourCycle", *pick(random, &["h11", "h12", "h23", "h24", ""]));
    }
    if random.chance(6) {
        o.set("dateStyle", *pick(random, &["full", "long", "medium", "short", ""]));
    }
    if random.chance(6) {
        o.set("timeStyle", *pick(random, &["full", "long", "medium", "short", ""]));
    }
    if random.chance(6) {
        o.set("timeZone", *pick(random, &["UTC", "Europe/Berlin", ""]));
    }
    if random.chance(25) {
        return Json::from(vec![Json::from("year")]);
    }
    o
}

fn special_epochs() -> Vec<f64> {
    vec![
        0.0,
        -0.0,
        -1.0,
        1.0,
        0.5,
        -0.5,
        999.9,
        -999.9,
        -1e-14,
        1e-14,
        8.64e15,
        -8.64e15,
        8.64e15 + 1.0,
        -8.64e15 - 1.0,
        8_639_999_999_999_999.0,
        -62198755200000.0,
        -62198755200001.0,
        -62135596800000.0,
        -62135596800001.0,
        -1000000000000.0,
        951782400000.0,
        951868800000.0,
        4107542400000.0,
        32535215999000.0,
        32535215999999.0,
        32535216000000.0,
        32535244800000.0,
        253402300799999.0,
        253402300800000.0,
        -2208988800000.0,
        -12219292800000.0,
        1e300,
        -1e300,
        9.3e21,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1700000000123.456,
        86399999.0,
        43200000.0,
        43199999.0,
    ]
}

fn random_epoch(random: &mut Lcg) -> f64 {
    match random.below(5) {
        0 => *pick(random, &special_epochs()),
        1 => (f64::from(random.next()) / f64::from(u32::MAX) * 2.0 - 1.0) * 8.64e15,
        2 => (f64::from(random.next()) / f64::from(u32::MAX) * 2.0 - 1.0) * 4e12 + f64::from(random.next() % 1000) / 7.0,
        3 => f64::from(random.next() % 86_400_000) * if random.chance(2) { -1.0 } else { 1.0 },
        _ => (f64::from(random.next()) / f64::from(u32::MAX)) * 4.2e12,
    }
}

fn compare_string(random: &mut Lcg) -> Json {
    let pool: &[&[u8]] = &[
        b"a",
        b"A",
        b"b",
        b"Z",
        b"z",
        "é".as_bytes(),
        "É".as_bytes(),
        "è".as_bytes(),
        "ß".as_bytes(),
        "æ".as_bytes(),
        "Æ".as_bytes(),
        "ñ".as_bytes(),
        "Ø".as_bytes(),
        "ÿ".as_bytes(),
        "þ".as_bytes(),
        "×".as_bytes(),
        "÷".as_bytes(),
        "€".as_bytes(),
        "Ж".as_bytes(),
        "😀".as_bytes(),
        b"0",
        b"1",
        b"9",
        b"09",
        b"10",
        b"007",
        b"12345678901234",
        b" ",
        b"-",
        b"_",
        b"~",
        b"$",
        b".",
        b"\t",
        b"\x80",
        b"\xff",
        b"\xc3",
        b"\xe2\x82",
        b"\xf0\x9f",
        b"\xf8",
        "\u{a0}".as_bytes(),
        "¿".as_bytes(),
        b"\x00",
    ];
    let n = random.below(7);
    let mut s = Vec::new();
    for _ in 0..n {
        s.extend_from_slice(pick(random, pool));
    }
    Json::from(s)
}

fn requests(random: &mut Lcg, c: &mut Comparison) {
    // Numbers.
    for value in special_numbers() {
        for kind in ["number", "numberParts"] {
            for style in ["decimal", "percent", "currency"] {
                let mut req = Json::object();
                req.set("kind", kind).set("locale", "en-US");
                let mut opts = Json::object();
                opts.set("style", style).set("currency", "EUR");
                req.set("opts", opts);
                case(c, &req, &[("value", value)]);
            }
        }
    }
    for _ in 0..1500 {
        let mut overrides = Vec::new();
        let mut req = Json::object();
        req.set("kind", *pick(random, &["number", "numberParts", "numberOptions"]));
        req.set("locale", locale(random));
        req.set("opts", number_opts(random, &mut overrides));
        overrides.insert(0, ("value", random_number(random)));
        case(c, &req, &overrides);
    }
    // Dates.
    for value in special_epochs() {
        for kind in ["dateParts", "date"] {
            let mut req = Json::object();
            let mut opts = Json::object();
            opts.set("weekday", "long").set("era", "short").set("month", "long").set("day", "numeric").set("year", "numeric");
            opts.set("hour", "2-digit")
                .set("minute", "numeric")
                .set("second", "numeric")
                .set("fractionalSecondDigits", 3)
                .set("timeZoneName", "short");
            req.set("kind", kind).set("opts", opts);
            case(c, &req, &[("value", value)]);
            let mut bare = Json::object();
            bare.set("kind", kind).set("method", "toLocaleString");
            case(c, &bare, &[("value", value)]);
        }
    }
    for _ in 0..1500 {
        let mut req = Json::object();
        req.set("kind", *pick(random, &["date", "dateMethod", "dateParts", "dateOptions"]));
        req.set("locale", locale(random));
        if random.chance(2) {
            req.set("method", *pick(random, &["toLocaleDateString", "toLocaleTimeString", "toLocaleString", ""]));
        }
        req.set("opts", date_opts(random));
        case(c, &req, &[("value", random_epoch(random))]);
    }
    // Plural rules.
    for lang in LOCALES {
        for value in [
            0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 19.0, 20.0, 21.0, 22.0, 40.0, 80.0, 100.0,
            101.0, 111.0, 800.0, 1000000.0, 0.1, 1.1, 1.5, 0.01, 2.11, 0.0005, 1.0005,
        ] {
            for kind in ["cardinal", "ordinal"] {
                let mut req = Json::object();
                let mut opts = Json::object();
                opts.set("type", kind);
                req.set("kind", "plural").set("locale", *lang).set("opts", opts);
                case(c, &req, &[("value", value)]);
            }
        }
    }
    for _ in 0..1200 {
        let mut req = Json::object();
        let mut opts = Json::object();
        if random.chance(2) {
            opts.set("type", *pick(random, &["cardinal", "ordinal", ""]));
        }
        if random.chance(3) {
            opts.set("minimumFractionDigits", *pick(random, &[-1.0, 0.0, 1.0, 2.0, 3.0, 15.0, 16.0, 2.5]));
        }
        if random.chance(3) {
            opts.set("maximumFractionDigits", *pick(random, &[-1.0, 0.0, 1.0, 2.0, 3.0, 15.0, 16.0, 2.5]));
        }
        req.set("kind", "plural").set("locale", locale(random)).set("opts", opts);
        case(c, &req, &[("value", random_number(random))]);
    }
    // Relative times.
    let units = [
        "second",
        "seconds",
        "minute",
        "minutes",
        "hour",
        "hours",
        "day",
        "days",
        "week",
        "weeks",
        "month",
        "months",
        "quarter",
        "quarters",
        "year",
        "years",
        "",
        "s",
        "fortnight",
    ];
    for _ in 0..1200 {
        let mut req = Json::object();
        let mut opts = Json::object();
        if random.chance(3) {
            opts.set("style", *pick(random, &["long", "short", "narrow", ""]));
        }
        if random.chance(2) {
            opts.set("numeric", *pick(random, &["auto", "always", ""]));
        }
        req.set("kind", "relative").set("unit", *pick(random, &units)).set("opts", opts);
        let value = match random.below(3) {
            0 => *pick(
                random,
                &[0.0, -0.0, 1.0, -1.0, 2.0, -2.0, 0.5, -0.5, 1.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e21, 1234.5678],
            ),
            1 => random.below(5) as f64 - 2.0,
            _ => random_number(random),
        };
        case(c, &req, &[("value", value)]);
    }
    // Lists.
    let words = ["a", "b", "c", "apples", "\u{e9}t\u{e9}", "", "x y", "\"q\""];
    for _ in 0..500 {
        let mut req = Json::object();
        let mut opts = Json::object();
        if random.chance(2) {
            opts.set("type", *pick(random, &["conjunction", "disjunction", "unit", ""]));
        }
        if random.chance(2) {
            opts.set("style", *pick(random, &["long", "short", "narrow", ""]));
        }
        let n = random.below(6);
        let items: Vec<Json> = (0..n).map(|_| if random.chance(10) { Json::from(3) } else { Json::from(*pick(random, &words)) }).collect();
        req.set("kind", "list").set("opts", opts);
        if random.chance(15) {
            req.set("value", "abc");
        } else {
            req.set("value", items);
        }
        case(c, &req, &[]);
    }
    // Collation.
    for _ in 0..1500 {
        let mut req = Json::object();
        let mut opts = Json::object();
        if random.chance(2) {
            opts.set("sensitivity", *pick(random, &["base", "accent", "case", "variant", ""]));
        }
        if random.chance(2) {
            opts.set("numeric", random.chance(2));
        }
        req.set("kind", "compare").set("a", compare_string(random)).set("b", compare_string(random)).set("opts", opts);
        case(c, &req, &[]);
    }
    // Case mapping and kinds without an answer.
    for _ in 0..200 {
        let mut req = Json::object();
        req.set("kind", *pick(random, &["upper", "lower", "nope", "", "Number"])).set("value", compare_string(random));
        case(c, &req, &[]);
    }
    for text in [
        "null",
        "[]",
        "5",
        "\"number\"",
        "{}",
        "{\"kind\":5}",
        "{\"kind\":\"number\",\"value\":\"12\"}",
        "{\"kind\":\"number\",\"value\":1e999}",
    ] {
        case(c, &Json::parse(text).unwrap_or_default(), &[]);
    }
}

#[test]
fn answers_alike() {
    let Some(oracle) = Oracle::find("intl_oracle") else { return };
    let mut c = Comparison::new();
    // Every request of the fixture, as it is and with its value through an override (also -0 and the non-finite ones).
    let cases = common::cases();
    for entry in &cases {
        let req = entry.get("request");
        case(&mut c, req, &[]);
        if req.get("value").is_number() {
            for v in
                [-0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -req.get("value").as_number(0.0), req.get("value").as_number(0.0) + 0.5]
            {
                case(&mut c, req, &[("value", v)]);
            }
        }
    }
    let fixture = c.len();
    let mut random = Lcg::new(0x001A_7E57_A7E5);
    requests(&mut random, &mut c);
    let total = c.len();
    let tally = c.check(&oracle);
    eprintln!(
        "intl: {total} cases ({fixture} from the fixture's {} requests), byte-identical; {} unparsed, {} formatted",
        cases.len(),
        tally[0],
        tally[1]
    );
    assert!(tally[1] > 5000);
}
