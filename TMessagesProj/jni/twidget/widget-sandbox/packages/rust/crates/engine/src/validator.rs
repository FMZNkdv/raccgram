//! `trusted_validator.h`, `trusted_validator.cpp`: the validator / sanitizer (src/host/validator.ts) compiled
//! into validator-bundle.js and run in a trusted Nova context, a runtime that never runs widget code, on its own
//! thread (`widget.validator`; css-tree needs the 8 MB stack). One per widget; every call waits for its answer.
//!
//! Diagnostic `limit` is fatal: a counted cap was passed under strict, the batch came back empty and every later
//! one does too. The owner stops the widget with `stopped()` as the reason, as it does for memory or CPU.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, Weak};

use twidget_bundle_stamp::{BundleStamp, SandboxResources};
use twidget_js::{HostReturn, JS_STACK_LIMIT, JsError, JsThread, NovaContext, Platform};

/// The diagnostics of the validator's bundle, `(kind, detail)`, on the validator's thread.
pub type DiagSink = Arc<dyn Fn(&[u8], &[u8]) + Send + Sync>;
/// The CPU time (ms, the validator thread's clock) of each call made for the widget's messages, on the
/// validator's thread.
pub type CpuSink = Box<dyn Fn(f64) + Send>;

const GLUE: &[u8] = b"globalThis.__v_processOps = (j) => __twValidator.processOps(j);\
globalThis.__v_validateQuery = (j) => __twValidator.validateQuery(j);\
globalThis.__v_validateListen = (j) => __twValidator.validateListen(j);\
globalThis.__v_validatePreventDefault = (j) => __twValidator.validatePreventDefault(j);\
globalThis.__v_validateAnim = (j) => __twValidator.validateAnim(j);\
globalThis.__v_setTheme = (t) => __twValidator.setTheme(t);\
globalThis.__v_rewriteMediaQuery = (q) => __twValidator.rewriteMediaQuery(q);\
globalThis.__v_nodeCount = () => __twValidator.nodeCount();\
globalThis.__v_markLoaded = () => { __twValidator.markLoaded(); return ''; };\
globalThis.__v_create = (t) => { __twValidator.create(t); return ''; };\
globalThis.__v_setPolicy = (p) => __twValidator.setPolicy ? __twValidator.setPolicy(p) : '';";

/// Why a validator could not be built: its thread did not start, or its bundle failed to load.
#[derive(Clone, Debug, PartialEq)]
pub enum ValidatorError {
    Thread(String),
    Js(JsError),
}

struct ValidatorState {
    js: RefCell<Option<NovaContext>>,
    cpu_sink: RefCell<Option<CpuSink>>,
}

/// Where the bundle's diagnostics go: the validator's sink once a validator took the core, the queue `early` before.
struct DiagRoute {
    sink: Option<DiagSink>,
    early: Vec<(Vec<u8>, Vec<u8>)>,
    /// A validator took the core: with no sink of its own, its diagnostics go nowhere.
    taken: bool,
}

impl DiagRoute {
    fn diag(route: &Mutex<DiagRoute>, kind: &[u8], detail: &[u8]) {
        let sink = {
            let mut r = lock(route);
            if r.sink.is_none() {
                if !r.taken {
                    r.early.push((kind.to_vec(), detail.to_vec()));
                }
                return;
            }
            r.sink.clone()
        };
        if let Some(d) = sink {
            d(kind, detail);
        }
    }
}

/// A validator's thread and context with the bundle evaluated and its API flattened into globals: everything but
/// `create(theme)`, the one step that is the widget's.
struct Core {
    thread: JsThread<ValidatorState>,
    route: Arc<Mutex<DiagRoute>>,
    stopped: Arc<Mutex<Option<Vec<u8>>>>,
    platform: Arc<dyn Platform>,
    /// Another release's bundles: no bundle in the context, nothing to create, every call answers empty.
    refused: bool,
}

impl Core {
    /// A core whose bundle's diagnostics go to `sink` from the start, or wait for a validator without one.
    fn new(resources: &SandboxResources, platform: Arc<dyn Platform>, sink: Option<DiagSink>) -> Result<Core, ValidatorError> {
        let thread = JsThread::new("widget.validator", || ValidatorState { js: RefCell::new(None), cpu_sink: RefCell::new(None) })
            .map_err(ValidatorError::Thread)?;
        let route = Arc::new(Mutex::new(DiagRoute { sink, early: Vec::new(), taken: false }));
        let stopped = Arc::new(Mutex::new(None));
        let (diag_route, refusal_route, flag, boot_platform) =
            (Arc::clone(&route), Arc::clone(&route), Arc::clone(&stopped), Arc::clone(&platform));
        let refusal = BundleStamp::refusal_of(resources);
        let refused = refusal.is_some();
        let bundle = resources.validator_bundle.clone();
        let booted = thread.sync(move |s: &ValidatorState| -> Result<(), JsError> {
            // Kept local until the boot is over: a boot that fails frees the context here, on its own thread.
            let mut js = NovaContext::new(256 << 20, JS_STACK_LIMIT, boot_platform)?;
            js.register_function(
                "__diag",
                Box::new(move |args| {
                    let empty = Vec::new();
                    let (kind, detail) = (args.first().unwrap_or(&empty), args.get(1).unwrap_or(&empty));
                    if kind == b"limit" {
                        // Fatal: the owner reads it once the call returns and stops the widget.
                        let mut stopped = lock(&flag);
                        if stopped.is_none() {
                            *stopped = Some(detail.clone());
                        }
                    }
                    DiagRoute::diag(&diag_route, kind, detail);
                    Ok(HostReturn::Undefined)
                }),
            )?;
            // Bundles of another release are refused before anything runs: no bundle, every call answers empty
            // (`validator-error`).
            if let Some(refusal) = refusal {
                DiagRoute::diag(&refusal_route, b"bundle-mismatch", &refusal);
                *s.js.borrow_mut() = Some(js);
                return Ok(());
            }
            js.evaluate_bundle(&bundle, "validator-bundle.js")?;
            // Flatten the API into globals so `call` can reach it.
            js.evaluate(GLUE, false)?;
            *s.js.borrow_mut() = Some(js);
            Ok(())
        });
        let core = Core { thread, route, stopped, platform, refused };
        match booted {
            Some(Ok(())) => Ok(core),
            Some(Err(e)) => Err(ValidatorError::Js(e)),
            None => Err(ValidatorError::Thread("JSThread widget.validator: stopped".into())),
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.thread.sync(|s: &ValidatorState| *s.js.borrow_mut() = None);
        self.thread.join();
    }
}

/// The core made ahead ([`TrustedValidator::prepare`]) and the resources it is of; one at a time.
static PREPARED: Mutex<Option<(Weak<SandboxResources>, Core)>> = Mutex::new(None);

/// One widget's validator.
pub struct TrustedValidator {
    core: Core,
    on_diag: Option<DiagSink>,
}

impl std::fmt::Debug for TrustedValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrustedValidator").field("thread", &self.core.thread).finish()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl TrustedValidator {
    /// Makes the widget-independent part of a validator now: its thread and its context with the bundle evaluated
    /// (most of a validator's start). The next validator of the same resources takes it over and only runs
    /// `create(theme)`. One is kept at a time; a client that keeps a process ready for the next widget calls this
    /// while the process waits. A part that cannot be made is not kept: that validator makes its own and fails or
    /// reports as before.
    pub fn prepare(resources: Arc<SandboxResources>, platform: Arc<dyn Platform>) {
        if lock(&PREPARED).as_ref().is_some_and(|(of, _)| of.upgrade().is_some_and(|r| Arc::ptr_eq(&r, &resources))) {
            return;
        }
        let Ok(core) = Core::new(&resources, platform, None) else { return };
        let old = lock(&PREPARED).replace((Arc::downgrade(&resources), core));
        // The core it replaces goes outside the lock (its thread is joined).
        drop(old);
    }

    /// Drops the part made ahead, if any.
    pub fn discard_prepared() {
        let old = lock(&PREPARED).take();
        drop(old);
    }

    /// The bundle's error when it fails to load, the thread's refusal when it cannot start.
    pub fn new(
        theme: &[u8],
        resources: Arc<SandboxResources>,
        on_diag: Option<DiagSink>,
        platform: Arc<dyn Platform>,
    ) -> Result<TrustedValidator, ValidatorError> {
        let on_diag_for_core = on_diag.clone();
        let prepared = {
            let mut slot = lock(&PREPARED);
            if slot.as_ref().is_some_and(|(of, _)| of.upgrade().is_some_and(|r| Arc::ptr_eq(&r, &resources))) {
                slot.take().map(|(_, core)| core)
            } else {
                None
            }
        };
        let core = match prepared {
            Some(core) => core,
            // Made now, its diagnostics reach the sink as they come (a `bundle-mismatch` also when a later part fails).
            None => Core::new(&resources, platform, on_diag.clone())?,
        };
        let (route, refused, theme) = (Arc::clone(&core.route), core.refused, theme.to_vec());
        // On the validator's thread: the diagnostics from before this validator took the core first, in their order,
        // then `create(theme)` unless the bundle was refused.
        let created = core.thread.sync(move |s: &ValidatorState| -> Result<(), JsError> {
            let (sink, early) = {
                let mut r = lock(&route);
                if r.sink.is_none() {
                    r.sink = on_diag_for_core;
                }
                r.taken = true;
                (r.sink.clone(), std::mem::take(&mut r.early))
            };
            if let Some(d) = &sink {
                for (kind, detail) in &early {
                    d(kind, detail);
                }
            }
            if refused {
                return Ok(());
            }
            match s.js.borrow_mut().as_mut() {
                Some(js) => js.call("__v_create", &[&theme]).map(|_| ()),
                None => Ok(()),
            }
        });
        match created {
            Some(Ok(())) => {}
            Some(Err(e)) => return Err(ValidatorError::Js(e)),
            None => return Err(ValidatorError::Thread("JSThread widget.validator: stopped".into())),
        }
        Ok(TrustedValidator { core, on_diag })
    }

    fn str(&self, name: &'static str, args: Vec<Vec<u8>>) -> Vec<u8> {
        let on_diag = self.on_diag.clone();
        self.core.thread.sync(move |s: &ValidatorState| call(s, name, &args, on_diag.as_ref())).unwrap_or_default()
    }

    /// `str` measured for the CPU sink.
    fn metered(&self, name: &'static str, args: Vec<Vec<u8>>) -> Vec<u8> {
        let on_diag = self.on_diag.clone();
        let platform = Arc::clone(&self.core.platform);
        self.core
            .thread
            .sync(move |s: &ValidatorState| {
                if s.cpu_sink.borrow().is_none() {
                    return call(s, name, &args, on_diag.as_ref());
                }
                let t0 = platform.thread_cpu_seconds();
                let out = call(s, name, &args, on_diag.as_ref());
                let ms = (platform.thread_cpu_seconds() - t0) * 1000.0;
                if let Some(sink) = s.cpu_sink.borrow().as_ref() {
                    sink(ms);
                }
                out
            })
            .unwrap_or_default()
    }

    /// Untrusted ops batch (JSON) → validated RenderOps (JSON array; "[]" if nothing survived).
    pub fn process_ops(&self, json: &[u8]) -> Vec<u8> {
        or_empty_list(self.metered("__v_processOps", vec![json.to_vec()]))
    }

    /// Untrusted query → clean query JSON, or none if rejected.
    pub fn validate_query(&self, json: &[u8]) -> Option<Vec<u8>> {
        Some(self.metered("__v_validateQuery", vec![json.to_vec()])).filter(|s| !s.is_empty())
    }

    pub fn validate_listen(&self, json: &[u8]) -> Vec<u8> {
        or_empty_list(self.metered("__v_validateListen", vec![json.to_vec()]))
    }

    pub fn validate_prevent_default(&self, json: &[u8]) -> Vec<u8> {
        or_empty_list(self.metered("__v_validatePreventDefault", vec![json.to_vec()]))
    }

    pub fn set_policy(&self, policy: &[u8]) {
        self.str("__v_setPolicy", vec![policy.to_vec()]);
    }

    pub fn validate_anim(&self, json: &[u8]) -> Vec<u8> {
        or_empty_list(self.metered("__v_validateAnim", vec![json.to_vec()]))
    }

    /// RenderOps re-styling the document for the new theme.
    pub fn set_theme(&self, theme: &[u8]) -> Vec<u8> {
        or_empty_list(self.str("__v_setTheme", vec![theme.to_vec()]))
    }

    pub fn rewrite_media_query(&self, query: &[u8]) -> Vec<u8> {
        self.metered("__v_rewriteMediaQuery", vec![query.to_vec()])
    }

    pub fn node_count(&self) -> i32 {
        self.core
            .thread
            .sync(|s: &ValidatorState| {
                let mut js = s.js.borrow_mut();
                match js.as_mut().map(|js| js.call("__v_nodeCount", &[])) {
                    Some(Ok(r)) => r.number.unwrap_or(0.0) as i32,
                    _ => 0,
                }
            })
            .unwrap_or(0)
    }

    /// The loading tasks are over (their ops are in): text changes are rate-limited from now on.
    pub fn mark_loaded(&self) {
        self.str("__v_markLoaded", Vec::new());
    }

    /// Set once a counted cap was passed under strict (the first `limit` diagnostic's detail): the reason the
    /// owner stops the widget with. Read it after the call that passed the cap returns.
    pub fn stopped(&self) -> Option<Vec<u8>> {
        lock(&self.core.stopped).clone()
    }

    /// The sink of the CPU time of each call made for the widget's messages: `process_ops`, `validate_query`,
    /// `rewrite_media_query`, `validate_listen`, `validate_prevent_default`, `validate_anim`. None: nothing is
    /// measured.
    pub fn set_cpu_sink(&self, sink: Option<CpuSink>) {
        self.core.thread.sync(move |s: &ValidatorState| *s.cpu_sink.borrow_mut() = sink);
    }
}

fn or_empty_list(s: Vec<u8>) -> Vec<u8> {
    if s.is_empty() { b"[]".to_vec() } else { s }
}

fn call(s: &ValidatorState, name: &str, args: &[Vec<u8>], on_diag: Option<&DiagSink>) -> Vec<u8> {
    let argv: Vec<&[u8]> = args.iter().map(Vec::as_slice).collect();
    let r = {
        let mut js = s.js.borrow_mut();
        match js.as_mut() {
            Some(js) => js.call(name, &argv),
            None => return Vec::new(),
        }
    };
    match r {
        Ok(r) => r.string.unwrap_or_default(),
        Err(e) => {
            if let Some(d) = on_diag {
                d(b"validator-error", format!("{name}: {}", e.text).as_bytes());
            }
            Vec::new()
        }
    }
}
