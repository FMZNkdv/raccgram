//! An in-process hosted runtime (an embedder that calls `SandboxHostedRuntime` directly, as Telegram Android does)
//! reports the height the glue lays a bubble out at to its sink, within the bubble's bounds [50, 600].

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use twidget_bundle_stamp::SandboxResources;
use twidget_engine::{QueryAnswer, SandboxConfig, SandboxHostedStart, SandboxStats};
use twidget_host::*;
use twidget_js::{Platform, now};
use twidget_json::Json;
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
struct BubbleRenderer {
    link: Mutex<Option<RendererLink>>,
    sent: Arc<Mutex<Vec<String>>>,
    content: f64,
}

impl BubbleRenderer {
    fn tell(&self, json: &str) {
        let link = self.link.lock().unwrap().clone();
        if let Some(link) = link {
            link.message(json.as_bytes());
        }
    }
}

impl Renderer for BubbleRenderer {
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

fn runtime(content: f64) -> (SandboxHostedRuntime, Arc<Sink>) {
    let sink = Arc::new(Sink::default());
    let factory: HostedRendererFactory = Arc::new(move |_, _, _, _| {
        Ok(Some(Box::new(BubbleRenderer { link: Mutex::new(None), sent: Arc::new(Mutex::new(Vec::new())), content }) as Box<dyn Renderer>))
    });
    let runtime =
        SandboxHostedRuntime::new(Arc::clone(&sink) as Arc<dyn SandboxRemoteSink>, resources(), Some(factory), Arc::new(TestPlatform));
    let config = SandboxConfig { inner_width: 390.0, ..SandboxConfig::default() };
    runtime.start(b"<p>bubble</p>", config, SandboxHostedStart::default());
    sink.wait("loaded", |s| s.1 || s.2.is_some());
    (runtime, sink)
}

#[test]
fn a_bubble_reports_its_height_within_its_bounds() {
    for (content, height) in [(900.0, 600.0), (10.0, 50.0), (321.5, 321.5)] {
        let (runtime, sink) = runtime(content);
        sink.wait("the bubble's height", |s| !s.0.is_empty());
        assert_eq!(sink.seen.lock().unwrap().0, [height], "content {content}");
        runtime.close();
    }
}
