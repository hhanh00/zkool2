use std::sync::OnceLock;

use tracing::level_filters::LevelFilter;
#[cfg(feature = "flutter")]
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::{
    fmt::{self, format::FmtSpan},
    layer::Layered,
    reload,
    EnvFilter, Layer, Registry,
};

#[cfg(feature = "flutter")]
use tracing_subscriber::{
    field::MakeVisitor,
    fmt::format::Writer,
    layer::{Context, SubscriberExt as _},
    registry::LookupSpan,
    util::SubscriberInitExt as _,
};

#[cfg(feature = "flutter")]
use std::sync::Mutex;

#[cfg(feature = "flutter")]
use crate::frb_generated::StreamSink;
#[cfg(feature = "flutter")]
use flutter_rust_bridge::frb;

/// The subscriber type at the point where the reload filter layer is applied
/// (after `default_layer` but before `frb_layer`).
type FilterSub = Layered<BoxedLayer<Registry>, Registry>;

static FILTER_HANDLE: OnceLock<reload::Handle<EnvFilter, FilterSub>> = OnceLock::new();

#[cfg(feature = "flutter")]
#[cfg_attr(feature = "flutter", frb(init))]
pub fn init_app() {
    // Console logging only: flutter_rust_bridge's backtrace setup is left
    // out. Release builds carry no symbols, so every frame of a Rust error's
    // backtrace was <unknown>; without RUST_BACKTRACE an error captures none
    // and the error's message, with its "Cannot …" context, is all Dart gets.
    flutter_rust_bridge::setup_log_to_console(log::LevelFilter::Trace);
    let _ = env_logger::builder().try_init();

    let (filter_layer, reload_handle) = reload::Layer::new(base_filter());
    FILTER_HANDLE.set(reload_handle).ok();

    let _ = Registry::default()
        .with(default_layer())
        .with(filter_layer)
        .with(frb_layer())
        .try_init();
    let _ = rustls::crypto::ring::default_provider().install_default();
    tracing::info!("Rust logging initialized");
}

/// Enable expert mode, which lowers the log filter to allow
/// sync, mempool, and memo target debug messages
/// while keeping everything else at `info`.
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn set_expert_mode(enabled: bool) {
    if let Some(handle) = FILTER_HANDLE.get() {
        let filter = if enabled {
            EnvFilter::new("warp=debug,rlz=debug,shardtree=warn,info")
        } else {
            base_filter()
        };
        let _ = handle.modify(|f| *f = filter);
    }
}

pub type BoxedLayer<S> = Box<dyn Layer<S> + Send + Sync + 'static>;

/// The base log filter: INFO by default, RUST_LOG overrides per target, and
/// the `shardtree` crate pinned at WARN. Every vote-commitment-tree append
/// runs a `prune_excess_checkpoints` span, and the fmt layer emits its
/// enter/exit events at the span's level — at INFO that floods the log with
/// hundreds of lines per tree sync. An explicit RUST_LOG directive for
/// `shardtree` still wins (this directive is appended last, so user-provided
/// directives match first).
fn base_filter() -> EnvFilter {
    EnvFilter::builder()
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy()
        .add_directive("shardtree=warn".parse().expect("static shardtree filter"))
}

pub fn default_layer<S>() -> BoxedLayer<S>
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
{
    fmt::layer()
        .with_ansi(false)
        .with_span_events(FmtSpan::ACTIVE)
        .compact()
        .boxed()
}

#[cfg(feature = "flutter")]
fn frb_layer<S>() -> BoxedLayer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    FrbLogger {}.boxed()
}

#[cfg(feature = "flutter")]
struct FrbLogger;

#[cfg(feature = "flutter")]
impl<S> Layer<S> for FrbLogger
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_event(&self, event: &Event, ctx: Context<S>) {
        let mut message = String::new();
        let writer = Writer::new(&mut message);
        let mut visitor =
            tracing_subscriber::fmt::format::DefaultFields::default().make_visitor(writer);
        event.record(&mut visitor);
        let level: u8 = match *event.metadata().level() {
            Level::ERROR => 4,
            Level::WARN => 3,
            Level::INFO => 2,
            Level::DEBUG => 1,
            Level::TRACE => 0,
        };
        let span = ctx.lookup_current().map(|s| s.name().to_string());
        let log = LogMessage {
            level,
            message,
            span,
        };
        if let Some(sink) = LOG_SINK.get() {
            let _ = sink.lock().unwrap().add(log);
        }
    }
}

#[cfg_attr(feature = "flutter", frb(dart_metadata = ("freezed")))]
pub struct LogMessage {
    pub level: u8,
    pub message: String,
    pub span: Option<String>,
}

#[cfg(feature = "flutter")]
#[cfg_attr(feature = "flutter", frb(sync))]
pub fn set_log_stream(s: StreamSink<LogMessage>) {
    println!("Setting log stream");
    let _ = LOG_SINK.set(Mutex::new(s));
}

#[cfg(feature = "flutter")]
static LOG_SINK: OnceLock<Mutex<StreamSink<LogMessage>>> = OnceLock::new();
