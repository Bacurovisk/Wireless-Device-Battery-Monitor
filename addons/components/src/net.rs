//! The network's speed: what is kept of the last five minutes, and how a speed is written.
use crate::words::decimal;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How often the sensors are read.
pub const INTERVAL_MS: u64 = 2000;
/// Readings kept for the hover card: the last five minutes.
const LOG_WINDOW: Duration = Duration::from_secs(5 * 60);
pub const LOG_LEN: usize = (LOG_WINDOW.as_millis() as u64 / INTERVAL_MS) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    start: Instant,
    end: Instant,
    bytes: (u64, u64),
    pub rate: (u64, u64),
}

impl Sample {
    pub fn new(start: Instant, end: Instant, bytes: (u64, u64)) -> Option<Self> {
        let secs = end.saturating_duration_since(start).as_secs_f64();
        let per_second = |bytes: u64| (bytes as f64 / secs).round() as u64;
        (secs > 0.0).then(|| Self { start, end, bytes, rate: (per_second(bytes.0), per_second(bytes.1)) })
    }
}

#[derive(Default)]
pub struct History(VecDeque<Sample>);

impl History {
    pub fn record(&mut self, sample: Sample) {
        // Keep complete measured intervals. Do not apportion bytes in the interval that straddles
        // the start of the window or report an interval longer than the window after a sleep.
        self.expire(sample.end);
        if sample.end.saturating_duration_since(sample.start) <= LOG_WINDOW {
            self.0.push_back(sample);
        }
        if self.0.len() > LOG_LEN {
            self.0.pop_front();
        }
    }

    pub fn expire(&mut self, now: Instant) {
        while self.0.front().is_some_and(|old| now.saturating_duration_since(old.start) > LOG_WINDOW) {
            self.0.pop_front();
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn rates(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.0.iter().map(|sample| sample.rate)
    }

    pub fn total(&self) -> Option<(u64, u64)> {
        let mut samples = self.0.iter();
        let first = samples.next()?.bytes;
        Some(samples.fold(first, |(down, up), sample| (down.saturating_add(sample.bytes.0), up.saturating_add(sample.bytes.1))))
    }
}

pub fn traffic_text(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let units = ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    let exponent = ((bytes.ilog2() / 10) as usize).min(units.len());
    let value = bytes as f64 / (1u64 << (exponent * 10)) as f64;
    format!("{} {}", decimal(value, 1), units[exponent - 1])
}

/// The user reads speeds in bits, as Task Manager and the internet providers count them.
pub fn in_bits() -> bool {
    crate::shared::number("SpeedUnit", 0) == 1
}

pub fn speed_text(bytes: u64) -> String {
    speed_in(bytes, in_bits())
}

/// "0 B/s", "55.0 KB/s", "1.2 MB/s", "112 MB/s", or with `bits` "1.2 Mb/s": thousands, as network
/// speeds are counted, and one decimal while the figure is below 100.
fn speed_in(bytes: u64, bits: bool) -> String {
    let (mut value, b) = if bits { (bytes as f64 * 8.0, "b") } else { (bytes as f64, "B") };
    if value < 999.5 {
        return format!("{value:.0} {b}/s");
    }
    let mut unit = "";
    for next in ["K", "M", "G"] {
        if value < 999.5 {
            break;
        }
        (value, unit) = (value / 1000.0, next);
    }
    if value < 99.95 { format!("{} {unit}{b}/s", decimal(value, 1)) } else { format!("{value:.0} {unit}{b}/s") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_speed_is_counted_between_two_reads() {
        let bytes = |v| speed_in(v, false);
        assert_eq!([0, 949_000, 1_200_000, 112_000_000].map(bytes), ["0 B/s", "949 KB/s", "1.2 MB/s", "112 MB/s"]);
        assert_eq!(bytes(5_000_000_000), "5.0 GB/s");
        // Below 100 the figure keeps one decimal, at or above it none.
        assert_eq!([55_000, 100_000_000, 999_600].map(bytes), ["55.0 KB/s", "100 MB/s", "1.0 MB/s"]);
        // A line of 100 megabits.
        assert_eq!([0, 125, 12_500_000].map(|v| speed_in(v, true)), ["0 b/s", "1.0 Kb/s", "100 Mb/s"]);
        assert_eq!(bytes(12_500_000), "12.5 MB/s");
        assert_eq!(traffic_text(3 << 20), "3.0 MiB");
    }

    #[test]
    fn traffic_expires_by_elapsed_time_and_does_not_integrate_rounded_rates() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut history = History::default();
        history.record(Sample::new(at(0), at(2), (11, 9)).unwrap());
        history.record(Sample::new(at(2), at(7), (7, 13)).unwrap());
        assert_eq!(history.total(), Some((18, 22)));
        assert_eq!(history.rates().collect::<Vec<_>>(), [(6, 5), (1, 3)]);
        history.record(Sample::new(at(300), at(301), (2, 3)).unwrap());
        assert_eq!(history.total(), Some((9, 16)));
        history.expire(at(303)); // no new sample arrived
        assert_eq!(history.total(), Some((2, 3)));
        history.clear();
        assert_eq!(history.total(), None);
    }
}
