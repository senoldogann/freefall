//! What the service writes down: one line per event, with the time and the values as fields. What the owner says, reads or
//! writes is never among them.

use tracing::Level;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, writer: &mut Writer<'_>) -> std::fmt::Result {
        write!(writer, "{}", jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S%.3f"))
    }
}

pub fn start() {
    let lines = tracing_subscriber::fmt::layer().with_timer(LocalTime).with_target(false).with_ansi(false);
    tracing_subscriber::registry().with(lines).with(Targets::new().with_target("freefall", Level::INFO)).init();
}
