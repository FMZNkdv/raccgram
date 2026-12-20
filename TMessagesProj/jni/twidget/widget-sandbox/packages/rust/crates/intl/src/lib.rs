//! widget-sandbox's `twidget::BasicIntl` (`packages/desktop/sandbox/src/intl.cpp`): the engine's own answer to
//! the shim's `intl` host call when the platform plugs in nothing better. It answers like V8 in English (en-US)
//! for the cases `tests/fixtures/intl-cases.json` marks `basic`, without locale data, and gives exactly the
//! C++'s bytes for every request.
//!
//! Approximate on purpose, as the C++ is: numbers take the separators of a few dozen languages but place the
//! currency as en-US does; dates, relative times and lists are en-US in every locale; plural rules are CLDR's
//! (as PluralRules.swift has them); dates are always in UTC; collation folds Latin-1 only; case mapping is
//! ASCII.

#![forbid(unsafe_code)]

use twidget_json::{Json, number, quote};

type Parts = Vec<(&'static str, Vec<u8>)>;

const NBSP: &[u8] = "\u{a0}".as_bytes();
const NNBSP: &[u8] = "\u{202f}".as_bytes();

/// Formatting without locale data, as V8 answers in en-US: numbers (with the separators of a few dozen
/// languages), dates in UTC, CLDR plural rules, relative times, lists, a Latin-1 collator, every kind incl.
/// `*Parts` and `*Options`.
#[derive(Clone, Copy, Debug, Default)]
pub struct BasicIntl;

impl BasicIntl {
    /// Request object → formatted bytes (empty when unsupported). Pure, no I/O.
    pub fn format(&self, req: &Json) -> Vec<u8> {
        let kind = req.get("kind").as_str();
        let opts = req.get("opts");
        match kind {
            b"number" => joined(&number_parts(req.get("value").as_number(0.0), opts, &locale_of(req))),
            b"numberParts" => parts_json(&number_parts(req.get("value").as_number(0.0), opts, &locale_of(req))),
            b"numberOptions" => number_options(req),
            b"date" | b"dateMethod" => joined(&date_parts(req.get("value").as_number(0.0), opts, req.get("method").as_str())),
            b"dateParts" => parts_json(&date_parts(req.get("value").as_number(0.0), opts, req.get("method").as_str())),
            b"dateOptions" => date_options(req),
            b"plural" => plural(req).as_bytes().to_vec(),
            b"relative" => relative(req),
            b"list" => list(req),
            b"compare" => compare(req).to_string().into_bytes(),
            b"upper" => req.get("value").as_str().to_ascii_uppercase(),
            b"lower" => req.get("value").as_str().to_ascii_lowercase(),
            _ => Vec::new(),
        }
    }
}

fn cat(pieces: &[&[u8]]) -> Vec<u8> {
    pieces.concat()
}

fn joined(parts: &Parts) -> Vec<u8> {
    let mut out = Vec::new();
    for (_, value) in parts {
        out.extend_from_slice(value);
    }
    out
}

fn parts_json(parts: &Parts) -> Vec<u8> {
    let mut out = b"[".to_vec();
    for (kind, value) in parts {
        if out.len() > 1 {
            out.push(b',');
        }
        out.extend_from_slice(b"{\"type\":");
        out.extend_from_slice(&quote(kind));
        out.extend_from_slice(b",\"value\":");
        out.extend_from_slice(&quote(value));
        out.push(b'}');
    }
    out.push(b']');
    out
}

fn locale_of(req: &Json) -> Vec<u8> {
    let l = req.get("locale");
    if l.is_string() && !l.as_str().is_empty() {
        return l.as_str().to_vec();
    }
    if l.is_array() && l.at(0).is_string() {
        return l.at(0).as_str().to_vec();
    }
    b"en-US".to_vec()
}

/// CLDR's language for the rules: the primary subtag, and pt-PT apart from pt (Brazil).
fn language_key(locale: &[u8]) -> Vec<u8> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut cur = Vec::new();
    for &c in locale {
        if c == b'-' || c == b'_' {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c.to_ascii_lowercase());
        }
    }
    parts.push(cur);
    if parts[0].is_empty() {
        return b"en".to_vec();
    }
    if parts[0] == b"pt" {
        for part in &parts[1..] {
            if part.len() == 2 {
                return if part == b"br" { b"pt".to_vec() } else { b"pt-pt".to_vec() };
            }
        }
    }
    parts.swap_remove(0)
}

fn is_in(key: &[u8], list: &[&str]) -> bool {
    list.iter().any(|k| key == k.as_bytes())
}

fn upper(s: &[u8]) -> Vec<u8> {
    s.to_ascii_uppercase()
}

/// The first byte that is not `c`, as `find_first_not_of` (None for npos).
fn first_not(s: &[u8], c: u8) -> Option<usize> {
    s.iter().position(|&x| x != c)
}

// ───────────────────────── numbers ─────────────────────────

/// Separators by language (V8's for 1234.5 and 12345.5): `min_grouping` 2 leaves four-digit integers ungrouped.
struct Symbols {
    group: &'static [u8],
    decimal: &'static [u8],
    min_grouping: i32,
    percent_space: bool,
    percent_first: bool,
}

fn symbols_for(locale: &[u8]) -> Symbols {
    let lang = language_key(locale);
    let spaced =
        is_in(&lang, &["ru", "be", "cs", "sk", "sv", "nb", "no", "nn", "fi", "fr", "lt", "da", "de", "es", "ro", "hr", "sl", "ca"]);
    let s =
        |group, decimal, min_grouping, percent_space, percent_first| Symbols { group, decimal, min_grouping, percent_space, percent_first };
    if lang == b"fr" {
        return s(NNBSP, b",", 1, true, false);
    }
    if is_in(&lang, &["ru", "uk", "kk", "uz", "cs", "sk", "sv", "nb", "no", "nn", "fi", "lt"]) {
        return s(NBSP, b",", 1, spaced, false);
    }
    if is_in(&lang, &["be", "pl", "pt-pt", "bg", "hu", "lv", "et", "ka", "hy"]) {
        return s(NBSP, b",", 2, spaced, false);
    }
    if is_in(&lang, &["da", "de", "nl", "pt", "tr", "id", "ro", "el", "vi", "sr", "hr", "ca", "az"]) {
        return s(b".", b",", 1, spaced, lang == b"tr");
    }
    if is_in(&lang, &["es", "it", "sl"]) {
        return s(b".", b",", 2, spaced, false);
    }
    s(b",", b".", 1, false, false)
}

/// C's `atoi`: leading white space, a sign, the digits up to the first other byte.
fn atoi(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let negative = i < s.len() && s[i] == b'-';
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        i += 1;
    }
    let mut v: i64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        v = (v * 10 + i64::from(s[i] - b'0')).min(i64::from(i32::MAX) + 1);
        i += 1;
    }
    (if negative { -v } else { v }) as i32
}

/// C's `atoll` of a string of digits (at most 18 here).
fn atoll(s: &[u8]) -> i64 {
    let mut v: i64 = 0;
    for &c in s {
        if !c.is_ascii_digit() {
            break;
        }
        v = v.wrapping_mul(10).wrapping_add(i64::from(c - b'0'));
    }
    v
}

/// The shortest decimal that reads back as `a` (what V8 rounds from), written out without an exponent.
fn plain_decimal(a: f64) -> Vec<u8> {
    let s = number(a).into_bytes();
    let Some(e) = s.iter().position(|&c| c == b'e' || c == b'E') else { return s };
    let mant = &s[..e];
    let exp = atoi(&s[e + 1..]);
    let dot = mant.iter().position(|&c| c == b'.');
    let digits: Vec<u8> = match dot {
        None => mant.to_vec(),
        Some(d) => cat(&[&mant[..d], &mant[d + 1..]]),
    };
    let point = dot.unwrap_or(mant.len()) as i32 + exp;
    if point <= 0 {
        return cat(&[b"0.", &vec![b'0'; (-point) as usize], &digits]);
    }
    let point = point as usize;
    if point >= digits.len() {
        return cat(&[&digits, &vec![b'0'; point - digits.len()]]);
    }
    cat(&[&digits[..point], b".", &digits[point..]])
}

/// Adds one to the last digit of `digits`; true when it carried out of the first ("99" → "100").
fn increment(digits: &mut Vec<u8>) -> bool {
    let mut i = digits.len();
    while i > 0 && digits[i - 1] == b'9' {
        digits[i - 1] = b'0';
        i -= 1;
    }
    if i == 0 {
        digits.insert(0, b'1');
        return true;
    }
    digits[i - 1] += 1;
    false
}

#[derive(Default)]
struct Digits {
    integer: Vec<u8>,
    fraction: Vec<u8>,
}

fn split(s: &[u8]) -> Digits {
    match s.iter().position(|&c| c == b'.') {
        None => Digits { integer: s.to_vec(), fraction: Vec::new() },
        Some(dot) => Digits { integer: s[..dot].to_vec(), fraction: s[dot + 1..].to_vec() },
    }
}

/// `s` rounded half away from zero (ECMA-402's halfExpand) to `frac` fraction digits, then trimmed of
/// trailing zeros down to `min_frac`.
fn round_fraction(s: &[u8], min_frac: i32, frac: i32) -> Digits {
    let mut d = split(s);
    let frac = frac as usize;
    let up = d.fraction.len() > frac && d.fraction[frac] >= b'5';
    d.fraction.resize(frac, b'0');
    let mut all = cat(&[&d.integer, &d.fraction]);
    if up {
        increment(&mut all);
    }
    let cut = all.len() - frac;
    let mut out = Digits { integer: all[..cut].to_vec(), fraction: all[cut..].to_vec() };
    while out.fraction.len() as i32 > min_frac && out.fraction.last() == Some(&b'0') {
        out.fraction.pop();
    }
    out
}

/// `s` rounded half away from zero to `max_sig` significant digits, padded to `min_sig`.
fn round_significant(s: &[u8], min_sig: i32, max_sig: i32) -> Digits {
    let d = split(s);
    let mut all = cat(&[&d.integer, &d.fraction]);
    let mut point = d.integer.len();
    let Some(first) = first_not(&all, b'0') else {
        return Digits { integer: b"0".to_vec(), fraction: vec![b'0'; (min_sig - 1).max(0) as usize] };
    };
    let keep = first + max_sig as usize;
    if keep < all.len() {
        let up = all[keep] >= b'5';
        all.truncate(keep);
        if up && increment(&mut all) {
            point += 1;
        }
    }
    if all.len() < point {
        all.resize(point, b'0');
    }
    let significant = first_not(&all, b'0').map_or(0, |lead| all.len() - lead);
    if significant < min_sig as usize {
        all.resize(all.len() + (min_sig as usize - significant), b'0');
    }
    let mut out = Digits { integer: all[..point].to_vec(), fraction: all[point..].to_vec() };
    // Trailing fraction zeros go while the minimum stays shown (1.10 with maxSig 3 is 1.1, 1 with minSig 3 is 1.00).
    let shown = |o: &Digits| {
        let x = cat(&[&o.integer, &o.fraction]);
        first_not(&x, b'0').map_or(0, |l| x.len() - l)
    };
    while out.fraction.last() == Some(&b'0') && shown(&out) > min_sig as usize {
        out.fraction.pop();
    }
    let lead = first_not(&out.integer, b'0').unwrap_or(out.integer.len());
    out.integer.drain(..lead);
    if out.integer.is_empty() {
        out.integer = b"0".to_vec();
    }
    out
}

/// ECMA-402's fraction-digit defaults and their interplay (currency 2, percent 0, decimal 0–3).
fn fraction_digits(opts: &Json) -> (i32, i32) {
    let style = opts.get("style").as_str();
    let code = upper(opts.get("currency").as_str());
    let (def_min, def_max) = if style == b"currency" {
        let v = if code == b"JPY" || code == b"KRW" { 0 } else { 2 };
        (v, v)
    } else if style == b"percent" {
        (0, 0)
    } else {
        (0, 3)
    };
    let has_min = opts.get("minimumFractionDigits").is_number();
    let has_max = opts.get("maximumFractionDigits").is_number();
    let mut min_frac = (if has_min { opts.get("minimumFractionDigits").as_int(0) } else { def_min }).clamp(0, 100);
    let max_frac = (if has_max { opts.get("maximumFractionDigits").as_int(0) } else { def_max.max(min_frac) }).clamp(0, 100);
    if has_max && !has_min {
        min_frac = def_min.min(max_frac);
    }
    (min_frac.min(max_frac), max_frac)
}

fn currency_name(code: &[u8], one: bool) -> Vec<u8> {
    let name: &str = match code {
        b"USD" => {
            if one {
                "US dollar"
            } else {
                "US dollars"
            }
        }
        b"EUR" => {
            if one {
                "euro"
            } else {
                "euros"
            }
        }
        b"GBP" => {
            if one {
                "British pound"
            } else {
                "British pounds"
            }
        }
        b"JPY" => "Japanese yen",
        _ => return code.to_vec(),
    };
    name.as_bytes().to_vec()
}

fn currency_symbol(code: &[u8]) -> Vec<u8> {
    match code {
        b"USD" => b"$".to_vec(),
        b"EUR" => "\u{20ac}".as_bytes().to_vec(),
        b"GBP" => "\u{a3}".as_bytes().to_vec(),
        b"JPY" => "\u{a5}".as_bytes().to_vec(),
        _ => cat(&[code, NBSP]),
    }
}

fn number_parts(value: f64, opts: &Json, locale: &[u8]) -> Parts {
    if value.is_nan() {
        return vec![("nan", b"NaN".to_vec())];
    }
    let style = opts.get("style").as_str();
    let negative = value < 0.0 || (value == 0.0 && value.is_sign_negative());
    let mut d = Digits::default();
    if value.is_infinite() {
        d.integer = "\u{221e}".as_bytes().to_vec();
    } else {
        let mut s = plain_decimal(value.abs());
        if style == b"percent" {
            // ×100 on the decimal digits: 0.256 is 25.6, not 25.600000000000001.
            let mut p = split(&s);
            p.fraction.extend_from_slice(b"00");
            s = cat(&[&p.integer, &p.fraction[..2], b".", &p.fraction[2..]]);
            let dot = s.iter().position(|&c| c == b'.').unwrap_or(usize::MAX);
            let cut = first_not(&s, b'0').unwrap_or(usize::MAX).min(dot.wrapping_sub(1));
            s.drain(..cut.min(s.len()));
        }
        if opts.get("minimumSignificantDigits").is_number() || opts.get("maximumSignificantDigits").is_number() {
            let min_sig = opts.get("minimumSignificantDigits").as_int(1).clamp(1, 21);
            let max_sig = opts.get("maximumSignificantDigits").as_int(21).clamp(min_sig, 21);
            d = round_significant(&s, min_sig, max_sig);
        } else {
            let (min_frac, max_frac) = fraction_digits(opts);
            d = round_fraction(&s, min_frac, max_frac);
        }
        let min_int = opts.get("minimumIntegerDigits").as_int(1).clamp(1, 21) as usize;
        if d.integer.len() < min_int {
            let pad = vec![b'0'; min_int - d.integer.len()];
            d.integer.splice(0..0, pad);
        }
    }
    let zero = first_not(&d.integer, b'0').is_none() && first_not(&d.fraction, b'0').is_none();
    let mut sign = opts.get("signDisplay").as_str();
    if sign.is_empty() {
        sign = b"auto";
    }
    let sign_part: &str = if sign == b"auto" {
        if negative { "-" } else { "" }
    } else if sign == b"always" {
        if negative { "-" } else { "+" }
    } else if sign == b"exceptZero" {
        if zero {
            ""
        } else if negative {
            "-"
        } else {
            "+"
        }
    } else if sign == b"negative" && negative && !zero {
        "-"
    } else {
        ""
    };

    let mut out: Parts = Vec::new();
    if !sign_part.is_empty() {
        out.push((if sign_part == "-" { "minusSign" } else { "plusSign" }, sign_part.as_bytes().to_vec()));
    }
    let code = upper(opts.get("currency").as_str());
    let display = opts.get("currencyDisplay").as_str();
    let currency = style == b"currency" && !code.is_empty();
    if currency && display != b"name" {
        if display == b"code" {
            out.push(("currency", code.clone()));
            out.push(("literal", NBSP.to_vec()));
        } else {
            let symbol = currency_symbol(&code);
            if symbol.len() > code.len() {
                out.push(("currency", code.clone()));
                out.push(("literal", NBSP.to_vec()));
            } else {
                out.push(("currency", symbol));
            }
        }
    }
    let sym = symbols_for(locale);
    let percent = style == b"percent";
    if percent && sym.percent_first {
        out.push(("percentSign", b"%".to_vec()));
    }
    if value.is_infinite() {
        out.push(("infinity", d.integer.clone()));
    } else {
        let n = d.integer.len() as i32;
        let use_grouping = opts.get("useGrouping");
        let grouping = (!use_grouping.is_bool() || use_grouping.as_bool(false)) && n >= 3 + sym.min_grouping;
        let head = if grouping { if n % 3 == 0 { 3 } else { n % 3 } } else { n } as usize;
        out.push(("integer", d.integer[..head].to_vec()));
        let mut i = head;
        while i < d.integer.len() {
            out.push(("group", sym.group.to_vec()));
            out.push(("integer", d.integer[i..(i + 3).min(d.integer.len())].to_vec()));
            i += 3;
        }
        if !d.fraction.is_empty() {
            out.push(("decimal", sym.decimal.to_vec()));
            out.push(("fraction", d.fraction.clone()));
        }
    }
    if percent && !sym.percent_first {
        if sym.percent_space {
            out.push(("literal", NBSP.to_vec()));
        }
        out.push(("percentSign", b"%".to_vec()));
    }
    if currency && display == b"name" {
        out.push(("literal", b" ".to_vec()));
        out.push(("currency", currency_name(&code, d.integer == b"1" && d.fraction.is_empty())));
    }
    out
}

fn format_number(value: f64, opts: &Json) -> Vec<u8> {
    joined(&number_parts(value, opts, b"en-US"))
}

fn number_options(req: &Json) -> Vec<u8> {
    let opts = req.get("opts");
    let style: &[u8] = if opts.get("style").as_str().is_empty() { b"decimal" } else { opts.get("style").as_str() };
    let (min_frac, max_frac) = fraction_digits(opts);
    let mut out = Json::object();
    out.set("locale", locale_of(req)).set("numberingSystem", "latn").set("style", style);
    if style == b"currency" && !opts.get("currency").as_str().is_empty() {
        out.set("currency", upper(opts.get("currency").as_str()));
    }
    out.set("minimumIntegerDigits", opts.get("minimumIntegerDigits").as_int(1).clamp(1, 21))
        .set("minimumFractionDigits", min_frac)
        .set("maximumFractionDigits", max_frac);
    let use_grouping = opts.get("useGrouping");
    if use_grouping.is_bool() && !use_grouping.as_bool(false) {
        out.set("useGrouping", false);
    } else {
        out.set("useGrouping", "auto");
    }
    let sign: &[u8] = if opts.get("signDisplay").as_str().is_empty() { b"auto" } else { opts.get("signDisplay").as_str() };
    out.set("signDisplay", sign);
    out.dump()
}

// ───────────────────────── dates (en-US, UTC) ─────────────────────────

/// `snprintf("%02d", v)`.
fn two(v: i32) -> Vec<u8> {
    format!("{v:02}").into_bytes()
}

/// The fields of `struct tm` that `gmtime` fills and the formatting reads.
struct Tm {
    year: i64,
    mon: i32,
    mday: i32,
    hour: i32,
    min: i32,
    sec: i32,
    wday: i32,
}

/// `gmtime_r`: proleptic Gregorian calendar, no leap seconds (days from civil, Howard Hinnant's algorithm).
fn gmtime(t: i64) -> Tm {
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let mday = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Tm {
        year,
        mon: (month - 1) as i32,
        mday: mday as i32,
        hour: (secs / 3600) as i32,
        min: (secs / 60 % 60) as i32,
        sec: (secs % 60) as i32,
        wday: (days + 4).rem_euclid(7) as i32,
    }
}

fn s<'a>(opts: &'a Json, key: &str) -> &'a [u8] {
    opts.get(key).as_str()
}

fn has(opts: &Json, key: &str) -> bool {
    !opts.get(key).is_null()
}

struct Builder {
    out: Parts,
}

impl Builder {
    fn field(&mut self, kind: &'static str, text: Vec<u8>) {
        self.out.push((kind, text));
    }

    fn lit(&mut self, text: &[u8]) {
        match self.out.last_mut() {
            Some((kind, value)) if *kind == "literal" => value.extend_from_slice(text),
            _ => self.out.push(("literal", text.to_vec())),
        }
    }
}

fn invalid_date() -> Parts {
    vec![("literal", b"Invalid Date".to_vec())]
}

fn date_parts(epoch_ms: f64, raw_opts: &Json, method: &[u8]) -> Parts {
    const MONTHS: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    // Past ECMAScript's time range (8.64e15 ms) there is no date, and the conversions below need a value they can hold.
    if !(epoch_ms.abs() <= 8.64e15) {
        return invalid_date();
    }
    let seconds = (epoch_ms / 1000.0).floor();
    if seconds < i64::MIN as f64 || seconds >= 2f64.powi(63) {
        return invalid_date();
    }
    let millis = (epoch_ms - seconds * 1000.0) as i32;
    let tmv = gmtime(seconds as i64);
    let tm_year = (tmv.year - 1900) as i32;
    let mut opts = if raw_opts.is_object() { raw_opts.clone() } else { Json::object() };
    // The shim sends explicit fields; a request without any (another caller) gets ECMA-402's defaults.
    if ["weekday", "era", "year", "month", "day", "hour", "minute", "second", "fractionalSecondDigits", "dateStyle", "timeStyle"]
        .iter()
        .all(|k| !has(&opts, k))
    {
        if method != b"toLocaleTimeString" {
            opts.set("year", "numeric").set("month", "numeric").set("day", "numeric");
        }
        if method == b"toLocaleTimeString" || method == b"toLocaleString" {
            opts.set("hour", "numeric").set("minute", "numeric").set("second", "numeric");
        }
    }
    let date_style = s(&opts, "dateStyle").to_vec();
    let time_style = s(&opts, "timeStyle").to_vec();
    if !date_style.is_empty() || !time_style.is_empty() {
        let mut f = Json::object();
        let ds = date_style.as_slice();
        let ts = time_style.as_slice();
        if ds == b"full" {
            f.set("weekday", "long");
        }
        if ds == b"full" || ds == b"long" {
            f.set("month", "long");
        }
        if ds == b"medium" {
            f.set("month", "short");
        }
        if ds == b"short" {
            f.set("month", "numeric").set("year", "2-digit");
        } else if !ds.is_empty() {
            f.set("year", "numeric");
        }
        if !ds.is_empty() {
            f.set("day", "numeric");
        }
        if !ts.is_empty() {
            f.set("hour", "numeric").set("minute", "2-digit");
        }
        if ts == b"full" || ts == b"long" || ts == b"medium" {
            f.set("second", "2-digit");
        }
        if ts == b"full" {
            f.set("timeZoneName", "long");
        }
        if ts == b"long" {
            f.set("timeZoneName", "short");
        }
        for k in ["hour12", "hourCycle"] {
            if has(&opts, k) {
                f.set(k, opts.get(k).clone());
            }
        }
        opts = f;
    }
    let opts = &opts;

    let mut b = Builder { out: Vec::new() };
    let month = s(opts, "month");
    let text_month = month == b"long" || month == b"short" || month == b"narrow";
    let year = tm_year.wrapping_add(1900);
    let year_text = || if s(opts, "year") == b"2-digit" { two(year % 100) } else { year.to_string().into_bytes() };
    let day_text = || if s(opts, "day") == b"2-digit" { two(tmv.mday) } else { tmv.mday.to_string().into_bytes() };
    let any_date = has(opts, "weekday") || has(opts, "era") || has(opts, "year") || has(opts, "month") || has(opts, "day");
    if has(opts, "weekday") {
        let w = DAYS[tmv.wday as usize].as_bytes();
        let weekday = s(opts, "weekday");
        b.field(
            "weekday",
            if weekday == b"long" {
                w.to_vec()
            } else if weekday == b"narrow" {
                w[..1].to_vec()
            } else {
                w[..3].to_vec()
            },
        );
        if has(opts, "year") || has(opts, "month") || has(opts, "day") {
            b.lit(b", ");
        }
    }
    if text_month {
        let m = MONTHS[tmv.mon as usize].as_bytes();
        b.field(
            "month",
            if month == b"long" {
                m.to_vec()
            } else if month == b"narrow" {
                m[..1].to_vec()
            } else {
                m[..3].to_vec()
            },
        );
        if has(opts, "day") {
            b.lit(b" ");
            b.field("day", day_text());
        }
        if has(opts, "year") {
            b.lit(if has(opts, "day") { b", " } else { b" " });
            b.field("year", year_text());
        }
    } else {
        let mut first = true;
        let mut next = |b: &mut Builder| {
            if !first {
                b.lit(b"/");
            }
            first = false;
        };
        if has(opts, "month") {
            next(&mut b);
            b.field("month", if month == b"2-digit" { two(tmv.mon + 1) } else { (tmv.mon + 1).to_string().into_bytes() });
        }
        if has(opts, "day") {
            next(&mut b);
            b.field("day", day_text());
        }
        if has(opts, "year") {
            next(&mut b);
            b.field("year", year_text());
        }
    }
    if has(opts, "era") {
        b.lit(b" ");
        let era = s(opts, "era");
        let text: &str = if era == b"long" {
            if year > 0 { "Anno Domini" } else { "Before Christ" }
        } else if era == b"narrow" {
            if year > 0 { "A" } else { "B" }
        } else if year > 0 {
            "AD"
        } else {
            "BC"
        };
        b.field("era", text.as_bytes().to_vec());
    }

    let any_time = has(opts, "hour") || has(opts, "minute") || has(opts, "second") || has(opts, "fractionalSecondDigits");
    if any_date && any_time {
        b.lit(if month == b"long" { b" at " } else { b", " });
    }
    let mut cycle = s(opts, "hourCycle");
    let hour12 = opts.get("hour12");
    let h12 = if hour12.is_bool() { hour12.as_bool(false) } else { !(cycle == b"h23" || cycle == b"h24") };
    if hour12.is_bool() && hour12.as_bool(false) {
        cycle = b"h12";
    }
    if has(opts, "hour") {
        let h = tmv.hour;
        let text = if h12 {
            let v = if cycle == b"h11" {
                h % 12
            } else if h % 12 == 0 {
                12
            } else {
                h % 12
            };
            if s(opts, "hour") == b"2-digit" { two(v) } else { v.to_string().into_bytes() }
        } else {
            two(if cycle == b"h24" && h == 0 { 24 } else { h })
        };
        b.field("hour", text);
    }
    if has(opts, "minute") {
        if has(opts, "hour") {
            b.lit(b":");
        }
        let padded = has(opts, "hour") || s(opts, "minute") == b"2-digit";
        b.field("minute", if padded { two(tmv.min) } else { tmv.min.to_string().into_bytes() });
    }
    if has(opts, "second") {
        if has(opts, "hour") || has(opts, "minute") {
            b.lit(b":");
        }
        let padded = has(opts, "hour") || has(opts, "minute") || s(opts, "second") == b"2-digit";
        b.field("second", if padded { two(tmv.sec) } else { tmv.sec.to_string().into_bytes() });
    }
    let fraction = opts.get("fractionalSecondDigits").as_int(0);
    if (1..=3).contains(&fraction) {
        if has(opts, "second") {
            b.lit(b".");
        }
        let ms = format!("{millis:03}").into_bytes();
        b.field("fractionalSecond", ms[..fraction as usize].to_vec());
    }
    if has(opts, "hour") && h12 {
        b.lit(NNBSP);
        b.field("dayPeriod", if tmv.hour < 12 { b"AM".to_vec() } else { b"PM".to_vec() });
    }
    if has(opts, "timeZoneName") {
        let z = s(opts, "timeZoneName");
        b.lit(b" ");
        let name: &str = if z == b"long" || z == b"longGeneric" {
            "Coordinated Universal Time"
        } else if z == b"shortOffset" || z == b"longOffset" {
            "GMT"
        } else {
            "UTC"
        };
        b.field("timeZoneName", name.as_bytes().to_vec());
    }
    b.out
}

fn date_options(req: &Json) -> Vec<u8> {
    let opts = req.get("opts");
    let mut out = Json::object();
    let zone: &[u8] = if opts.get("timeZone").as_str().is_empty() { b"UTC" } else { opts.get("timeZone").as_str() };
    out.set("locale", locale_of(req)).set("calendar", "gregory").set("numberingSystem", "latn").set("timeZone", zone);
    for k in [
        "hourCycle",
        "hour12",
        "weekday",
        "era",
        "year",
        "month",
        "day",
        "hour",
        "minute",
        "second",
        "fractionalSecondDigits",
        "timeZoneName",
        "dateStyle",
        "timeStyle",
    ] {
        let v = opts.get(k);
        if v.is_string() || v.is_number() || v.is_bool() {
            out.set(k, v.clone());
        }
    }
    out.dump()
}

// ───────────────────────── plural rules (CLDR, as PluralRules.swift) ─────────────────────────

struct Operands {
    n: f64,
    i: i64,
    v: i64,
    f: i64,
    t: i64,
}

impl Operands {
    fn integral(&self) -> bool {
        self.t == 0
    }
}

/// The number as `Intl.NumberFormat` would show it (default 0–3 fraction digits), read as CLDR operands.
fn operands(value: f64, opts: &Json) -> Operands {
    let min_frac = opts.get("minimumFractionDigits").as_int(0).clamp(0, 15);
    let max = opts.get("maximumFractionDigits");
    let max_frac = (if max.is_number() { max.as_int(0) } else { min_frac.max(3) }).clamp(min_frac, 15);
    let d = round_fraction(&plain_decimal(value.abs()), min_frac, max_frac);
    let mut significant = d.fraction.clone();
    while significant.last() == Some(&b'0') {
        significant.pop();
    }
    let integer = if d.integer.len() > 18 { &d.integer[d.integer.len() - 18..] } else { &d.integer[..] };
    let text = cat(&[&d.integer, b".", if d.fraction.is_empty() { b"0" } else { &d.fraction }]);
    let n = std::str::from_utf8(&text).ok().and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
    Operands {
        n,
        i: atoll(integer),
        v: d.fraction.len() as i64,
        f: if d.fraction.is_empty() { 0 } else { atoll(&d.fraction) },
        t: if significant.is_empty() { 0 } else { atoll(&significant) },
    }
}

fn between(x: i64, lo: i64, hi: i64) -> bool {
    x >= lo && x <= hi
}

fn cardinal(lang: &[u8], o: &Operands) -> &'static str {
    let (i, v, f, t, n) = (o.i, o.v, o.f, o.t, o.n);
    let n1 = n == 1.0;
    let millions = i != 0 && i % 1000000 == 0 && v == 0;
    if is_in(
        lang,
        &[
            "id", "in", "ja", "ko", "ms", "th", "vi", "zh", "lo", "km", "my", "jv", "yue", "su", "bo", "dz", "ig", "kea", "sah", "ses",
            "sg", "to", "wo", "yo", "ii", "nqo", "osa", "kde",
        ],
    ) {
        return "other";
    }
    if is_in(
        lang,
        &[
            "af", "an", "asa", "az", "bal", "bem", "bez", "bg", "brx", "ce", "cgg", "chr", "ckb", "dv", "ee", "el", "eo", "eu", "fo",
            "fur", "gsw", "ha", "haw", "hu", "jgo", "jmc", "ka", "kaj", "kcg", "kk", "kkj", "kl", "ks", "ksb", "ku", "ky", "lb", "lg",
            "mas", "mgo", "ml", "mn", "mr", "nah", "nb", "nd", "ne", "nn", "nnh", "no", "nr", "ny", "nyn", "om", "or", "os", "pap", "ps",
            "rm", "rof", "rwk", "saq", "sd", "sdh", "seh", "sn", "so", "sq", "ss", "ssy", "st", "syr", "ta", "te", "teo", "tig", "tk",
            "tn", "tr", "ts", "ug", "uz", "ve", "vo", "vun", "wae", "xh", "xog",
        ],
    ) {
        return if n1 { "one" } else { "other" };
    }
    if lang == b"es" {
        return if n1 {
            "one"
        } else if millions {
            "many"
        } else {
            "other"
        };
    }
    if is_in(lang, &["ca", "it", "pt-pt"]) {
        return if i == 1 && v == 0 {
            "one"
        } else if millions {
            "many"
        } else {
            "other"
        };
    }
    if is_in(lang, &["fr", "pt"]) {
        return if i == 0 || i == 1 {
            "one"
        } else if millions {
            "many"
        } else {
            "other"
        };
    }
    if is_in(lang, &["ff", "hy", "kab"]) {
        return if i == 0 || i == 1 { "one" } else { "other" };
    }
    if is_in(lang, &["am", "as", "bn", "doi", "fa", "gu", "hi", "kn", "pcm", "zu"]) {
        return if i == 0 || n1 { "one" } else { "other" };
    }
    if is_in(lang, &["ak", "bho", "guw", "ln", "mg", "nso", "pa", "ti", "wa"]) {
        return if n == 0.0 || n == 1.0 { "one" } else { "other" };
    }
    if lang == b"da" {
        return if n1 || (t != 0 && (i == 0 || i == 1)) { "one" } else { "other" };
    }
    if lang == b"is" {
        return if (t == 0 && i % 10 == 1 && i % 100 != 11) || (t % 10 == 1 && t % 100 != 11) { "one" } else { "other" };
    }
    if lang == b"mk" {
        return if (v == 0 && i % 10 == 1 && i % 100 != 11) || (f % 10 == 1 && f % 100 != 11) { "one" } else { "other" };
    }
    if lang == b"si" {
        return if n == 0.0 || n == 1.0 || (i == 0 && f == 1) { "one" } else { "other" };
    }
    if is_in(lang, &["fil", "tl"]) {
        let bad = |x: i64| x == 4 || x == 6 || x == 9;
        return if (v == 0 && between(i, 1, 3)) || (v == 0 && !bad(i % 10)) || (v != 0 && !bad(f % 10)) { "one" } else { "other" };
    }
    if is_in(lang, &["ru", "uk"]) {
        if v != 0 {
            return "other";
        }
        if i % 10 == 1 && i % 100 != 11 {
            return "one";
        }
        if between(i % 10, 2, 4) && !between(i % 100, 12, 14) {
            return "few";
        }
        return "many";
    }
    if lang == b"be" {
        if !o.integral() {
            return "other";
        }
        if i % 10 == 1 && i % 100 != 11 {
            return "one";
        }
        if between(i % 10, 2, 4) && !between(i % 100, 12, 14) {
            return "few";
        }
        return "many";
    }
    if lang == b"pl" {
        if v != 0 {
            return "other";
        }
        if i == 1 {
            return "one";
        }
        if between(i % 10, 2, 4) && !between(i % 100, 12, 14) {
            return "few";
        }
        return "many";
    }
    if is_in(lang, &["cs", "sk"]) {
        if i == 1 && v == 0 {
            return "one";
        }
        if between(i, 2, 4) && v == 0 {
            return "few";
        }
        return if v != 0 { "many" } else { "other" };
    }
    if is_in(lang, &["hr", "sr", "bs", "sh"]) {
        if (v == 0 && i % 10 == 1 && i % 100 != 11) || (f % 10 == 1 && f % 100 != 11) {
            return "one";
        }
        if (v == 0 && between(i % 10, 2, 4) && !between(i % 100, 12, 14)) || (between(f % 10, 2, 4) && !between(f % 100, 12, 14)) {
            return "few";
        }
        return "other";
    }
    if is_in(lang, &["ro", "mo"]) {
        if i == 1 && v == 0 {
            return "one";
        }
        return if v != 0 || n == 0.0 || (!n1 && o.integral() && between(i % 100, 1, 19)) { "few" } else { "other" };
    }
    if lang == b"lt" {
        if o.integral() && i % 10 == 1 && !between(i % 100, 11, 19) {
            return "one";
        }
        if o.integral() && between(i % 10, 2, 9) && !between(i % 100, 11, 19) {
            return "few";
        }
        return if f != 0 { "many" } else { "other" };
    }
    if lang == b"lv" {
        if (o.integral() && (i % 10 == 0 || between(i % 100, 11, 19))) || (v == 2 && between(f % 100, 11, 19)) {
            return "zero";
        }
        if (o.integral() && i % 10 == 1 && i % 100 != 11) || (v == 2 && f % 10 == 1 && f % 100 != 11) || (v != 2 && f % 10 == 1) {
            return "one";
        }
        return "other";
    }
    if is_in(lang, &["ar", "ars"]) {
        if !o.integral() {
            return "other";
        }
        if n == 0.0 {
            return "zero";
        }
        if n == 1.0 {
            return "one";
        }
        if n == 2.0 {
            return "two";
        }
        if between(i % 100, 3, 10) {
            return "few";
        }
        if between(i % 100, 11, 99) {
            return "many";
        }
        return "other";
    }
    if is_in(lang, &["he", "iw"]) {
        if (i == 1 && v == 0) || (i == 0 && v != 0) {
            return "one";
        }
        if i == 2 && v == 0 {
            return "two";
        }
        return "other";
    }
    if lang == b"sl" {
        if v == 0 && i % 100 == 1 {
            return "one";
        }
        if v == 0 && i % 100 == 2 {
            return "two";
        }
        if (v == 0 && between(i % 100, 3, 4)) || v != 0 {
            return "few";
        }
        return "other";
    }
    if i == 1 && v == 0 { "one" } else { "other" }
}

fn ordinal(lang: &[u8], o: &Operands) -> &'static str {
    let n = o.i;
    let any = |x: i64, list: &[i64]| list.contains(&x);
    if lang == b"ka" {
        if n == 1 {
            return "one";
        }
        return if n == 0 || between(n % 100, 2, 20) || any(n % 100, &[40, 60, 80]) { "many" } else { "other" };
    }
    if lang == b"az" {
        if any(n % 10, &[1, 2, 5, 7, 8]) || any(n % 100, &[20, 50, 70, 80]) {
            return "one";
        }
        if any(n % 10, &[3, 4]) || any(n % 1000, &[100, 200, 300, 400, 500, 600, 700, 800, 900]) {
            return "few";
        }
        return if n == 0 || n % 10 == 6 || any(n % 100, &[40, 60, 90]) { "many" } else { "other" };
    }
    if lang == b"mk" {
        if n % 10 == 1 && n % 100 != 11 {
            return "one";
        }
        if n % 10 == 2 && n % 100 != 12 {
            return "two";
        }
        return if any(n % 10, &[7, 8]) && !any(n % 100, &[17, 18]) { "many" } else { "other" };
    }
    if !o.integral() {
        return "other";
    }
    if lang == b"en" {
        if n % 10 == 1 && n % 100 != 11 {
            return "one";
        }
        if n % 10 == 2 && n % 100 != 12 {
            return "two";
        }
        if n % 10 == 3 && n % 100 != 13 {
            return "few";
        }
        return "other";
    }
    if is_in(lang, &["fr", "ro", "mo", "ms", "hy", "fil", "tl", "vi", "ga", "lo"]) {
        return if n == 1 { "one" } else { "other" };
    }
    if lang == b"ca" {
        return match n {
            1 | 3 => "one",
            2 => "two",
            4 => "few",
            _ => "other",
        };
    }
    if lang == b"it" {
        return if any(n, &[8, 11, 80, 800]) { "many" } else { "other" };
    }
    if lang == b"sv" {
        return if any(n % 10, &[1, 2]) && !any(n % 100, &[11, 12]) { "one" } else { "other" };
    }
    if lang == b"hu" {
        return if n == 1 || n == 5 { "one" } else { "other" };
    }
    if lang == b"kk" {
        return if n % 10 == 6 || n % 10 == 9 || (n % 10 == 0 && o.n != 0.0) { "many" } else { "other" };
    }
    if lang == b"uk" {
        return if n % 10 == 3 && n % 100 != 13 { "few" } else { "other" };
    }
    if lang == b"be" {
        return if any(n % 10, &[2, 3]) && !any(n % 100, &[12, 13]) { "few" } else { "other" };
    }
    if lang == b"sq" {
        return if n == 1 {
            "one"
        } else if n % 10 == 4 && n % 100 != 14 {
            "many"
        } else {
            "other"
        };
    }
    if lang == b"tk" {
        return if any(n % 10, &[6, 9]) || n == 10 { "few" } else { "other" };
    }
    if is_in(lang, &["hi", "gu"]) {
        return match n {
            1 => "one",
            2 | 3 => "two",
            4 => "few",
            6 => "many",
            _ => "other",
        };
    }
    if is_in(lang, &["bn", "as"]) {
        return match n {
            1 | 5 | 7 | 8 | 9 | 10 => "one",
            2 | 3 => "two",
            4 => "few",
            6 => "many",
            _ => "other",
        };
    }
    if lang == b"mr" {
        return match n {
            1 => "one",
            2 | 3 => "two",
            4 => "few",
            _ => "other",
        };
    }
    if lang == b"ne" {
        return if between(n, 1, 4) { "one" } else { "other" };
    }
    "other"
}

fn plural(req: &Json) -> &'static str {
    let value = req.get("value").as_number(0.0);
    if !value.is_finite() {
        return "other";
    }
    let opts = req.get("opts");
    let o = operands(value, opts);
    let lang = language_key(&locale_of(req));
    if opts.get("type").as_str() == b"ordinal" { ordinal(&lang, &o) } else { cardinal(&lang, &o) }
}

// ───────────────────────── relative time, lists (English) ─────────────────────────

fn relative(req: &Json) -> Vec<u8> {
    let opts = req.get("opts");
    let value = req.get("value").as_number(0.0);
    let mut unit = req.get("unit").as_str().to_vec();
    if unit.last() == Some(&b's') {
        unit.pop();
    }
    let unit = unit.as_slice();
    let style = opts.get("style").as_str();
    let narrow = style == b"narrow";
    let short_style = style == b"short";
    if opts.get("numeric").as_str() == b"auto" && value == value.floor() && value.abs() <= 1.0 {
        let v = value as i32;
        if unit == b"day" {
            return (if v < 0 {
                "yesterday"
            } else if v > 0 {
                "tomorrow"
            } else {
                "today"
            })
            .as_bytes()
            .to_vec();
        }
        if v == 0 && unit == b"second" {
            return b"now".to_vec();
        }
        if v == 0 && (unit == b"minute" || unit == b"hour") {
            return cat(&[b"this ", unit]);
        }
        if unit == b"week" || unit == b"month" || unit == b"quarter" || unit == b"year" {
            let word: &[u8] = if narrow || short_style {
                match unit {
                    b"week" => b"wk.",
                    b"month" => b"mo.",
                    b"quarter" => b"qtr.",
                    _ => b"yr.",
                }
            } else {
                unit
            };
            let lead: &[u8] = if v < 0 {
                b"last "
            } else if v > 0 {
                b"next "
            } else {
                b"this "
            };
            return cat(&[lead, word]);
        }
    }
    let count = format_number(value.abs(), &Json::object());
    let one = count == b"1";
    let amount = if narrow {
        let suffix: &[u8] = match unit {
            b"second" => b"s",
            b"minute" => b"m",
            b"hour" => b"h",
            b"day" => b"d",
            b"week" => b"w",
            b"month" => b"mo",
            b"quarter" => b"q",
            _ => b"y",
        };
        cat(&[&count, suffix])
    } else if short_style {
        let word: &[u8] = match unit {
            b"second" => b"sec.",
            b"minute" => b"min.",
            b"hour" => b"hr.",
            b"day" => {
                if one {
                    b"day"
                } else {
                    b"days"
                }
            }
            b"week" => b"wk.",
            b"month" => b"mo.",
            b"quarter" => {
                if one {
                    b"qtr."
                } else {
                    b"qtrs."
                }
            }
            _ => b"yr.",
        };
        cat(&[&count, b" ", word])
    } else {
        cat(&[&count, b" ", unit, if one { b"" } else { b"s" }])
    };
    if value < 0.0 || (value == 0.0 && value.is_sign_negative()) { cat(&[&amount, b" ago"]) } else { cat(&[b"in ", &amount]) }
}

fn list(req: &Json) -> Vec<u8> {
    let opts = req.get("opts");
    let kind = opts.get("type").as_str();
    let style = opts.get("style").as_str();
    let items = req.get("value").arr();
    // The separator before the last item.
    let last: &[u8] = if kind == b"unit" {
        if style == b"narrow" { b" " } else { b", " }
    } else if kind == b"disjunction" {
        if items.len() == 2 { b" or " } else { b", or " }
    } else if style == b"narrow" {
        b", "
    } else if style == b"short" {
        if items.len() == 2 { b" & " } else { b", & " }
    } else if items.len() == 2 {
        b" and "
    } else {
        b", and "
    };
    let middle: &[u8] = if kind == b"unit" && style == b"narrow" { b" " } else { b", " };
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(if i == items.len() - 1 { last } else { middle });
        }
        out.extend_from_slice(item.as_str());
    }
    out
}

// ───────────────────────── collation ─────────────────────────

/// One collation element: primary (class, then value), the accent and whether it is upper case.
#[derive(Clone, Copy)]
struct Element {
    klass: i32,
    primary: i64,
    accent: i32,
    upper: i32,
}

fn element(klass: i32, primary: i64, accent: i32, upper: i32) -> Element {
    Element { klass, primary, accent, upper }
}

/// UTF-8 decoded leniently, as the C++ does: a stray byte is its own code point, a cut sequence what it has.
fn code_points(s: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let n = if c < 0x80 {
            1
        } else if c >> 5 == 6 {
            2
        } else if c >> 4 == 14 {
            3
        } else if c >> 3 == 30 {
            4
        } else {
            1
        };
        let mut cp = u32::from(match n {
            1 => c,
            2 => c & 0x1F,
            3 => c & 0x0F,
            _ => c & 0x07,
        });
        let mut k = 1;
        while k < n && i + k < s.len() {
            cp = (cp << 6) | u32::from(s[i + k] & 0x3F);
            k += 1;
        }
        out.push(cp);
        i += n;
    }
    out
}

/// Latin-1 letters as base letter + accent (1 grave, 2 acute, 3 circumflex, 4 tilde, 5 diaeresis, 6 ring, 7 cedilla, 8 stroke).
fn latin1(cp: u32) -> Option<(u8, i32)> {
    const MAP: &[u8; 30] = b"AAAAAAACEEEEIIIIDNOOOOO*OUUUUY";
    const ACCENTS: [i32; 30] = [1, 2, 3, 4, 5, 6, 0, 7, 1, 2, 3, 5, 1, 2, 3, 5, 9, 4, 1, 2, 3, 4, 5, 0, 8, 1, 2, 3, 5, 2];
    let upper = if (0xE0..=0xFE).contains(&cp) { cp - 0x20 } else { cp };
    if !(0xC0..=0xDD).contains(&upper) || upper == 0xD7 || upper == 0xC6 {
        return None;
    }
    let at = (upper - 0xC0) as usize;
    Some((MAP[at], ACCENTS[at]))
}

fn is_digit(cp: u32) -> bool {
    cp < 0x80 && (cp as u8).is_ascii_digit()
}

fn elements(s: &[u8], numeric: bool) -> Vec<Element> {
    const PUNCTUATION: &[u8] = b" \t\n\r_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let mut out = Vec::new();
    let cps = code_points(s);
    let mut i = 0;
    while i < cps.len() {
        let cp = cps[i];
        if is_digit(cp) {
            if numeric {
                // A run of digits is one element ordered by its value: leading zeros dropped, longer is larger.
                let mut j = i;
                let mut run = Vec::new();
                while j < cps.len() && is_digit(cps[j]) {
                    run.push(cps[j] as u8);
                    j += 1;
                }
                let lead = first_not(&run, b'0').unwrap_or(usize::MAX).min(run.len() - 1);
                run.drain(..lead);
                let mut key = (run.len() as i64) << 40;
                for k in 0..run.len().min(10) {
                    key += i64::from(run[k] - b'0') << (36 - 4 * k);
                }
                out.push(element(1, key, 0, 0));
                i = j;
            } else {
                out.push(element(1, i64::from(cp) - i64::from(b'0'), 0, 0));
                i += 1;
            }
            continue;
        }
        i += 1;
        if cp < 0x80 && (cp as u8).is_ascii_alphabetic() {
            let c = cp as u8;
            out.push(element(2, i64::from(c.to_ascii_lowercase() - b'a'), 0, i32::from(c.is_ascii_uppercase())));
            continue;
        }
        if let Some((base, accent)) = latin1(cp) {
            if base == b'*' {
                out.push(element(3, i64::from(cp), 0, 0));
                continue;
            }
            out.push(element(2, i64::from(base.to_ascii_lowercase() - b'a'), accent, i32::from(cp < 0xE0)));
            continue;
        }
        if cp == 0xDF {
            // ß as ss
            out.push(element(2, i64::from(b's' - b'a'), 0, 0));
            out.push(element(2, i64::from(b's' - b'a'), 0, 0));
            continue;
        }
        if cp == 0xC6 || cp == 0xE6 {
            // æ as ae
            let up = i32::from(cp == 0xC6);
            out.push(element(2, 0, 0, up));
            out.push(element(2, i64::from(b'e' - b'a'), 0, up));
            continue;
        }
        let p = if cp < 0x80 { PUNCTUATION.iter().position(|&c| u32::from(c) == cp) } else { None };
        if let Some(p) = p {
            out.push(element(0, p as i64, 0, 0));
            continue;
        }
        out.push(element(if cp < 0xC0 { 0 } else { 3 }, i64::from(cp) + 0x100, 0, 0));
    }
    out
}

fn compare(req: &Json) -> i32 {
    let opts = req.get("opts");
    let sensitivity = opts.get("sensitivity").as_str();
    let numeric = opts.get("numeric").as_bool(false);
    let a = elements(req.get("a").as_str(), numeric);
    let b = elements(req.get("b").as_str(), numeric);
    fn level<K: PartialOrd>(a: &[Element], b: &[Element], key: impl Fn(&Element) -> K) -> i32 {
        for (x, y) in a.iter().zip(b) {
            let (x, y) = (key(x), key(y));
            if x != y {
                return if x < y { -1 } else { 1 };
            }
        }
        match a.len().cmp(&b.len()) {
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Greater => 1,
        }
    }
    let c = level(&a, &b, |e| (e.klass, e.primary));
    if c != 0 || sensitivity == b"base" {
        return c;
    }
    if sensitivity != b"case" {
        let c = level(&a, &b, |e| e.accent);
        if c != 0 || sensitivity == b"accent" {
            return c;
        }
    }
    level(&a, &b, |e| e.upper)
}
