//! The bot's profile page (docs/sdk-v1.md §2.17, §2.19, §5.15) in the engine, as test_main.cpp checks the C++ glue:
//! the place reaches the widget, a page is in no chat, the device's edges are a second safe-area layer (0 in a
//! bubble), they change after boot, a page's resize anchor moves nothing, and the geometry of each place.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use twidget_bundle_stamp::SandboxResources;
use twidget_engine::*;
use twidget_js::{Platform, now};
use twidget_json::Json;
use twidget_sdk_policy::{WidgetContext, WidgetSurface};

struct TestPlatform;

impl Platform for TestPlatform {
    fn thread_cpu_seconds(&self) -> f64 {
        now()
    }
    fn time_zone_offset(&self, _: i64) -> i32 {
        0
    }
    fn random(&self, bytes: &mut [u8]) {
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = (i * 13 + 1) as u8;
        }
    }
}

struct NoIntl;

impl IntlProvider for NoIntl {
    fn format(&self, _: &Json) -> Vec<u8> {
        Vec::new()
    }
}

#[derive(Default)]
struct Seen {
    loaded: bool,
    died: Option<String>,
    anchors: Vec<String>,
}

#[derive(Default)]
struct Recorder {
    seen: Mutex<Seen>,
    changed: Condvar,
}

impl Recorder {
    fn wait(&self, what: &str, done: impl Fn(&Seen) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut seen = self.seen.lock().unwrap();
        while !done(&seen) {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "timed out waiting for {what}: died {:?}", seen.died);
            seen = self.changed.wait_timeout(seen, left).unwrap().0;
        }
    }
    fn note(&self, f: impl FnOnce(&mut Seen)) {
        f(&mut self.seen.lock().unwrap());
        self.changed.notify_all();
    }
}

impl EngineDelegate for Recorder {
    fn on_ops(&self, _: &Engine, _: &[u8]) {}
    fn on_query(&self, _: &Engine, _: &[u8]) -> QueryAnswer {
        QueryAnswer { json: b"{\"rects\":[]}".to_vec(), ..QueryAnswer::default() }
    }
    fn on_listen(&self, _: &Engine, _: &[u8]) {}
    fn on_prevent_default(&self, _: &Engine, _: &[u8]) {}
    fn on_request_frame(&self, _: &Engine) {}
    fn on_stats(&self, _: &Engine, _: &SandboxStats) {}
    fn on_log(&self, _: &Engine, _: &[u8], _: &[u8]) {}
    fn on_diag(&self, _: &Engine, _: &[u8], _: &[u8]) {}
    fn on_resize_anchor(&self, _: &Engine, edge: &[u8]) {
        self.note(|s| s.anchors.push(String::from_utf8_lossy(edge).into_owned()));
    }
    fn on_loaded(&self, _: &Engine) {
        self.note(|s| s.loaded = true);
    }
    fn on_died(&self, _: &Engine, reason: &[u8]) {
        self.note(|s| s.died = Some(String::from_utf8_lossy(reason).into_owned()));
    }
}

fn resources() -> Arc<SandboxResources> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../desktop/WidgetJS");
    Arc::new(SandboxResources::from_directory(dir).expect("the desktop bundles (pnpm build:desktop)"))
}

fn booted(surface: WidgetSurface, html: &str) -> (SandboxEngine, Arc<Recorder>) {
    let config = SandboxConfig {
        context: WidgetContext { chat_type: b"group".to_vec(), surface, ..WidgetContext::default() },
        safe_area: WidgetSafeArea { top: 44.0, right: 0.0, bottom: 34.5, left: 0.0 },
        ..SandboxConfig::default()
    };
    let recorder = Arc::new(Recorder::default());
    let engine = SandboxEngine::new(html.as_bytes().to_vec(), config, resources(), Arc::new(NoIntl), Arc::new(TestPlatform)).unwrap();
    engine.set_delegate(recorder.clone());
    engine.start();
    recorder.wait("loaded", |s| s.loaded || s.died.is_some());
    assert!(recorder.seen.lock().unwrap().died.is_none());
    (engine, recorder)
}

fn probe(engine: &SandboxEngine, code: &str) -> String {
    String::from_utf8_lossy(&engine.probe(code.as_bytes())).into_owned()
}

#[test]
fn a_page_knows_its_place_has_no_chat_and_gets_the_device_edges() {
    let (engine, _) = booted(WidgetSurface::Profile, "<p>page</p>");
    assert_eq!(probe(&engine, "TelegramWidget.surface"), "profile");
    assert_eq!(probe(&engine, "String(TelegramWidget.chatType)"), "null");
    assert_eq!(probe(&engine, "TelegramWidget.safeAreaInset.top + ',' + TelegramWidget.safeAreaInset.bottom"), "44,34.5");
}

#[test]
fn a_bubble_keeps_its_chat_and_no_device_edges() {
    let (engine, _) = booted(WidgetSurface::Message, "<p>bubble</p>");
    assert_eq!(probe(&engine, "TelegramWidget.surface"), "message");
    assert_eq!(probe(&engine, "String(TelegramWidget.chatType)"), "group");
    assert_eq!(probe(&engine, "TelegramWidget.safeAreaInset.top + ',' + TelegramWidget.safeAreaInset.bottom"), "0,0");
}

#[test]
fn the_device_edges_change_after_boot() {
    let (engine, _) =
        booted(WidgetSurface::Profile, "<p>x</p><script>window.n=0;TelegramWidget.onEvent('safeAreaChanged',()=>{window.n++})</script>");
    engine.safe_area(WidgetSafeArea { top: 24.0, right: 48.0, bottom: 0.0, left: 48.0 });
    let deadline = Instant::now() + Duration::from_secs(10);
    while probe(&engine, "TelegramWidget.safeAreaInset.top") != "24" {
        assert!(Instant::now() < deadline, "the new edges never reached the widget");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(probe(&engine, "TelegramWidget.safeAreaInset.left"), "48");
    assert_eq!(probe(&engine, "String(window.n)"), "1");
}

#[test]
fn a_pages_resize_anchor_moves_nothing() {
    let html = "<p>x</p><script>TelegramWidget.setResizeAnchor('bottom')</script>";
    let (_bubble_engine, bubble) = booted(WidgetSurface::Message, html);
    bubble.wait("the bubble's anchor", |s| !s.anchors.is_empty());
    assert_eq!(bubble.seen.lock().unwrap().anchors, ["bottom"]);
    let (page_engine, page) = booted(WidgetSurface::Profile, html);
    // A probe is a barrier behind the widget's boot tasks: anything they sent the delegate is there.
    probe(&page_engine, "1");
    assert!(page.seen.lock().unwrap().anchors.is_empty());
}

#[test]
fn the_geometry_of_each_place() {
    use surface::*;
    let (m, p) = (WidgetSurface::Message, WidgetSurface::Profile);
    assert_eq!(height(m, 10.0, 0.0), 50.0);
    assert_eq!(height(m, 900.0, 0.0), 600.0);
    assert_eq!(height(m, f64::NAN, 0.0), 50.0);
    assert_eq!(height(p, 300.0, 812.0), 812.0);
    assert_eq!(height(p, 2000.0, 812.0), 2000.0);
    assert_eq!(height(p, 9000.0, 812.0), 4000.0);
    assert_eq!(height(p, 10.0, 0.0), 50.0);
    assert_eq!(check_viewport_height(p, 812.456), 812.46);
    assert_eq!(check_viewport_height(p, 4000.5), 0.0);
    assert_eq!(check_viewport_height(p, -1.0), 0.0);
    assert_eq!(check_viewport_height(p, f64::INFINITY), 0.0);
    assert_eq!(check_viewport_height(m, 812.0), 0.0);
    assert!(keeps_resize_anchor(m) && !keeps_resize_anchor(p));
    let edges = WidgetSafeArea { top: f64::NAN, right: 1.5, bottom: f64::INFINITY, left: -2.0 }.json();
    assert_eq!(String::from_utf8_lossy(&edges.dump()), r#"{"top":0,"right":1.5,"bottom":0,"left":-2}"#);
}
