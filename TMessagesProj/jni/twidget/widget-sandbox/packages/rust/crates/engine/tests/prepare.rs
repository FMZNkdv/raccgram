//! `TrustedValidator::prepare` (ae8e800 on the Android line's C++): the widget-independent part made ahead, taken
//! over by the next validator of the same resources only, which then validates as one made from scratch. One test
//! function: the prepared part is process-wide.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use twidget_bundle_stamp::SandboxResources;
use twidget_engine::*;
use twidget_js::{Platform, now};

struct TestPlatform;

impl Platform for TestPlatform {
    fn thread_cpu_seconds(&self) -> f64 {
        now()
    }
    fn time_zone_offset(&self, _: i64) -> i32 {
        0
    }
    fn random(&self, bytes: &mut [u8]) {
        bytes.fill(3);
    }
}

fn resources() -> Arc<SandboxResources> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../desktop/WidgetJS");
    Arc::new(SandboxResources::from_directory(dir).expect("the desktop bundles (pnpm build:desktop)"))
}

fn validator(resources: &Arc<SandboxResources>) -> (TrustedValidator, Arc<Mutex<Vec<String>>>, f64) {
    let diags = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&diags);
    let started = Instant::now();
    let v = TrustedValidator::new(
        b"light",
        Arc::clone(resources),
        Some(Arc::new(move |k: &[u8], d: &[u8]| {
            sink.lock().unwrap().push(format!("{}: {}", String::from_utf8_lossy(k), String::from_utf8_lossy(d)))
        })),
        Arc::new(TestPlatform),
    )
    .unwrap();
    (v, diags, started.elapsed().as_secs_f64() * 1000.0)
}

const OPS: &[u8] = br#"[{"op":"el","id":1,"tag":"div","attrs":[["onclick","x()"],["class","a"]]},{"op":"append","parent":0,"child":1}]"#;

#[test]
fn a_prepared_part_is_taken_by_the_same_resources_only() {
    let res = resources();
    // Warm: Nova compiles the bundle once a process; neither measurement below pays for it.
    drop(validator(&res));

    let (_, _, cold) = validator(&res);
    TrustedValidator::prepare(Arc::clone(&res), Arc::new(TestPlatform));
    let (taken, diags, warm) = validator(&res);
    assert!(warm < cold, "the prepared validator took {warm:.1} ms, one from scratch {cold:.1} ms");
    let from_scratch = validator(&res).0;
    assert_eq!(taken.process_ops(OPS), from_scratch.process_ops(OPS));
    assert!(!String::from_utf8_lossy(&taken.process_ops(OPS)).contains("onclick"));
    assert!(diags.lock().unwrap().iter().all(|d| !d.starts_with("validator-error")), "{:?}", diags.lock().unwrap());

    // Other resources (equal bytes, another object) make their own and leave the prepared part.
    TrustedValidator::prepare(Arc::clone(&res), Arc::new(TestPlatform));
    let other = resources();
    let (_, _, other_ms) = validator(&other);
    let (_, _, still_warm) = validator(&res);
    assert!(still_warm < other_ms, "the part made ahead went to other resources: {still_warm:.1} vs {other_ms:.1} ms");
    TrustedValidator::discard_prepared();
}
