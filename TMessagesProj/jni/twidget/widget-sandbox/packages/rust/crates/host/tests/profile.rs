//! The bot's profile page in an in-process hosted runtime (an embedder that calls `SandboxHostedRuntime` directly, as
//! Telegram Android does): the renderer hears the place before both safe-area layers, a page's height is at least its
//! viewport and reaches the sink, the device's edges and the viewport change after the start, and a bubble keeps its
//! bounds.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use twidget_bundle_stamp::SandboxResources;
use twidget_engine::{QueryAnswer, SandboxConfig, SandboxHostedStart, SandboxStats, WidgetSafeArea};
use twidget_host::*;
use twidget_js::{Platform, now};
use twidget_json::Json;
use twidget_sdk_policy::{WidgetContext, WidgetSurface};
use twidget_server::{HostedRuntime, SandboxRemoteSink};

struct TestPlatform;

impl Platform for TestPlatform {
    fn thread_cpu_seconds(&self) -> f64 {
        now()
    }
    fn time_zone_offset(&self, _: i64) -> i32 {
        0
    }
    fn random(&self, bytes: &mut [u8]) {
        bytes.fill(7);
    }
}

fn resources() -> Arc<SandboxResources> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../desktop/WidgetJS");
    Arc::new(SandboxResources::from_directory(dir).expect("the desktop bundles (pnpm build:desktop)"))
}

/// What the runtime told its host: the heights, whether it loaded, how it died.
#[derive(Default)]
struct Sink {
    seen: Mutex<(Vec<f64>, bool, Option<String>)>,
    changed: Condvar,
}

impl Sink {
    fn wait(&self, what: &str, done: impl Fn(&(Vec<f64>, bool, Option<String>)) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut seen = self.seen.lock().unwrap();
        while !done(&seen) {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "timed out waiting for {what}: heights {:?}, died {:?}", seen.0, seen.2);
            seen = self.changed.wait_timeout(seen, left).unwrap().0;
        }
    }
}

impl SandboxRemoteSink for Sink {
    fn remote_task_started(&self) {}
    fn remote_task_completed(&self) {}
    fn remote_ops(&self, _: &[u8]) {}
    fn remote_query(&self, _: &[u8]) -> QueryAnswer {
        QueryAnswer::default()
    }
    fn remote_intl(&self, _: &[u8]) -> Vec<u8> {
        Vec::new()
    }
    fn remote_listen(&self, _: &[u8]) {}
    fn remote_prevent_default(&self, _: &[u8]) {}
    fn remote_anim(&self, _: &[u8]) {}
    fn remote_requests_frame(&self) {}
    fn remote_log(&self, _: &[u8], _: &[u8]) {}
    fn remote_diag(&self, _: &[u8], _: &[u8]) {}
    fn remote_bridge(&self, _: &[u8], _: &[u8]) {}
    fn remote_copy_text(&self, _: &[u8]) {}
    fn remote_request(&self, _: i64, _: &[u8], _: bool) {}
    fn remote_wallet(&self, _: i64, _: &[u8]) {}
    fn remote_storage(&self, _: &[u8]) {}
    fn remote_resize_anchor(&self, _: &[u8]) {}
    fn remote_watches_public_data(&self, _: bool) {}
    fn remote_loaded(&self) {
        self.seen.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
    fn remote_stats(&self, _: &SandboxStats) {}
    fn remote_died(&self, reason: &[u8]) {
        self.seen.lock().unwrap().2 = Some(String::from_utf8_lossy(reason).into_owned());
        self.changed.notify_all();
    }
    fn remote_disconnected(&self) {}
    fn remote_height(&self, height: f64) {
        self.seen.lock().unwrap().0.push(height);
        self.changed.notify_all();
    }
}

/// `ready` on load, every query answered with an empty rect list, a size report of `content` CSS px after every
/// batch of ops; the glue's messages kept.
struct PageRenderer {
    link: Mutex<Option<RendererLink>>,
    sent: Arc<Mutex<Vec<String>>>,
    content: f64,
}

impl PageRenderer {
    fn tell(&self, json: &str) {
        let link = self.link.lock().unwrap().clone();
        if let Some(link) = link {
            link.message(json.as_bytes());
        }
    }
}

impl Renderer for PageRenderer {
    fn connect(&self, link: RendererLink) {
        *self.link.lock().unwrap() = Some(link);
    }
    fn load(&self) {
        self.tell("{\"type\":\"ready\"}");
    }
    fn send(&self, json: &[u8]) {
        self.sent.lock().unwrap().push(String::from_utf8_lossy(json).into_owned());
        let Some(m) = Json::parse(json) else { return };
        match m.get("type").as_str() {
            b"query" => {
                let qid = m.get("qid").as_int(0);
                self.tell(&format!("{{\"type\":\"result\",\"qid\":{qid},\"result\":{{\"rects\":[]}}}}"));
            }
            b"ops" => self.tell(&format!("{{\"type\":\"size\",\"height\":{}}}", self.content)),
            _ => {}
        }
    }
    fn set_theme(&self, _: &[u8]) {}
    fn set_width(&self, _: f64) {}
    fn destroy(&self) {}
}

fn runtime(surface: WidgetSurface, viewport_height: f64, content: f64) -> (SandboxHostedRuntime, Arc<Sink>, Arc<Mutex<Vec<String>>>) {
    let sink = Arc::new(Sink::default());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let for_factory = Arc::clone(&sent);
    let factory: HostedRendererFactory = Arc::new(move |_, _, _, _| {
        Ok(Some(Box::new(PageRenderer { link: Mutex::new(None), sent: Arc::clone(&for_factory), content }) as Box<dyn Renderer>))
    });
    let runtime =
        SandboxHostedRuntime::new(Arc::clone(&sink) as Arc<dyn SandboxRemoteSink>, resources(), Some(factory), Arc::new(TestPlatform));
    let config = SandboxConfig {
        inner_width: 390.0,
        context: WidgetContext { surface, ..WidgetContext::default() },
        safe_area: WidgetSafeArea { top: 47.0, right: 0.0, bottom: 34.0, left: 0.0 },
        ..SandboxConfig::default()
    };
    runtime.start(b"<p>page</p>", config, SandboxHostedStart { viewport_height, ..SandboxHostedStart::default() });
    sink.wait("loaded", |s| s.1 || s.2.is_some());
    (runtime, sink, sent)
}

fn kinds(sent: &[String]) -> Vec<String> {
    sent.iter().filter_map(|m| Json::parse(m.as_bytes())).map(|m| String::from_utf8_lossy(m.get("type").as_str()).into_owned()).collect()
}

#[test]
fn a_page_hears_its_place_first_and_is_at_least_its_viewport() {
    let (runtime, sink, sent) = runtime(WidgetSurface::Profile, 812.456, 300.0);
    sink.wait("the page's height", |s| !s.0.is_empty());
    assert_eq!(sink.seen.lock().unwrap().0, [812.46]);
    let sent = sent.lock().unwrap().clone();
    assert_eq!(kinds(&sent)[..5], ["theme", "surface", "safeArea", "deviceSafeArea", "policy"]);
    assert_eq!(sent[1], r#"{"type":"surface","surface":"profile","viewportHeight":812.46}"#);
    assert_eq!(sent[3], r#"{"type":"deviceSafeArea","inset":{"top":47,"right":0,"bottom":34,"left":0}}"#);
    runtime.close();
}

#[test]
fn a_bubble_keeps_its_bounds_and_no_viewport() {
    let (runtime, sink, sent) = runtime(WidgetSurface::Message, 812.0, 900.0);
    sink.wait("the bubble's height", |s| !s.0.is_empty());
    assert_eq!(sink.seen.lock().unwrap().0, [600.0]);
    assert_eq!(sent.lock().unwrap()[1], r#"{"type":"surface","surface":"message","viewportHeight":0}"#);
    runtime.close();
}

#[test]
fn the_device_edges_and_the_viewport_change_after_the_start() {
    let (runtime, sink, sent) = runtime(WidgetSurface::Profile, 812.0, 300.0);
    sink.wait("the page's height", |s| !s.0.is_empty());
    runtime.safe_area(WidgetSafeArea { top: 0.0, right: 59.0, bottom: 21.0, left: 59.0 });
    runtime.viewport_height(390.0);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let sent = sent.lock().unwrap().clone();
        let device = sent.iter().any(|m| m == r#"{"type":"deviceSafeArea","inset":{"top":0,"right":59,"bottom":21,"left":59}}"#);
        let surface = sent.iter().any(|m| m == r#"{"type":"surface","surface":"profile","viewportHeight":390}"#);
        if device && surface {
            break;
        }
        assert!(Instant::now() < deadline, "the changes never reached the renderer: {sent:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    runtime.close();
}
