//! Virtual clock for deterministic backtesting

use chrono::{DateTime, Duration, Utc};
use log::debug;
use std::collections::VecDeque;

/// Virtual clock for controlling time in backtests
#[derive(Debug, Clone)]
pub struct VirtualClock {
    current_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
    step_size: Duration,
    scheduled_events: VecDeque<ScheduledEvent>,
    speed_multiplier: f64,
    is_paused: bool,
}

/// Scheduled event for future execution
#[derive(Debug, Clone)]
pub struct ScheduledEvent {
    pub time: DateTime<Utc>,
    pub event_type: ScheduledEventType,
    pub data: Vec<u8>, // Serialized event data
}

/// Types of scheduled events
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduledEventType {
    MarketOpen,
    MarketClose,
    CorporateAction,
    Dividend,
    Split,
    Custom,
}

impl VirtualClock {
    pub fn new(start_time: DateTime<Utc>, end_time: DateTime<Utc>) -> Self {
        Self {
            current_time: start_time,
            end_time,
            step_size: Duration::minutes(1),
            scheduled_events: VecDeque::new(),
            speed_multiplier: 1.0,
            is_paused: false,
        }
    }

    pub fn with_step_size(mut self, step_size: Duration) -> Self {
        self.step_size = step_size;
        self
    }

    pub fn with_speed(mut self, multiplier: f64) -> Self {
        self.speed_multiplier = multiplier.max(0.0);
        self
    }

    /// Advance clock by one step
    pub fn step(&mut self) -> bool {
        if self.is_paused || self.current_time >= self.end_time {
            return false;
        }

        self.current_time += self.step_size;

        // Process scheduled events at this time
        while let Some(event) = self.scheduled_events.front() {
            if event.time <= self.current_time {
                let event = self.scheduled_events.pop_front().unwrap();
                // Event would be processed here in a full implementation
                debug!(
                    "Processing scheduled event: {:?} at {}",
                    event.event_type, event.time
                );
            } else {
                break;
            }
        }

        true
    }

    /// Advance to a specific time
    pub fn advance_to(&mut self, target: DateTime<Utc>) -> bool {
        if target <= self.current_time || target > self.end_time {
            return false;
        }
        self.current_time = target;
        true
    }

    /// Get current virtual time
    pub fn now(&self) -> DateTime<Utc> {
        self.current_time
    }

    /// Get start time
    pub fn start_time(&self) -> DateTime<Utc> {
        self.scheduled_events
            .front()
            .map(|e| e.time)
            .unwrap_or(self.current_time)
    }

    /// Get end time
    pub fn end_time(&self) -> DateTime<Utc> {
        self.end_time
    }

    /// Check if clock is at or past end
    pub fn is_finished(&self) -> bool {
        self.current_time >= self.end_time
    }

    /// Schedule an event for future execution
    pub fn schedule(&mut self, time: DateTime<Utc>, event_type: ScheduledEventType, data: Vec<u8>) {
        if time > self.current_time && time <= self.end_time {
            self.scheduled_events.push_back(ScheduledEvent {
                time,
                event_type,
                data,
            });
            // Keep sorted by time
            self.scheduled_events
                .make_contiguous()
                .sort_by_key(|e| e.time);
        }
    }

    /// Get next scheduled event time
    pub fn next_event_time(&self) -> Option<DateTime<Utc>> {
        self.scheduled_events.front().map(|e| e.time)
    }

    /// Pause the clock
    pub fn pause(&mut self) {
        self.is_paused = true;
    }

    /// Resume the clock
    pub fn resume(&mut self) {
        self.is_paused = false;
    }

    /// Check if paused
    pub fn is_paused(&self) -> bool {
        self.is_paused
    }

    /// Set speed multiplier (for fast-forward)
    pub fn set_speed(&mut self, multiplier: f64) {
        self.speed_multiplier = multiplier.max(0.0);
    }

    /// Get speed multiplier
    pub fn speed(&self) -> f64 {
        self.speed_multiplier
    }

    /// Reset clock to start
    pub fn reset(&mut self, start_time: DateTime<Utc>) {
        self.current_time = start_time;
        self.scheduled_events.clear();
        self.is_paused = false;
    }

    /// Get elapsed virtual time
    pub fn elapsed(&self) -> Duration {
        self.current_time
            - self
                .scheduled_events
                .front()
                .map(|e| e.time)
                .unwrap_or(self.current_time)
    }

    /// Get remaining time
    pub fn remaining(&self) -> Duration {
        self.end_time - self.current_time
    }

    /// Progress as 0.0 to 1.0
    pub fn progress(&self) -> f64 {
        let total = (self.end_time
            - self
                .scheduled_events
                .front()
                .map(|e| e.time)
                .unwrap_or(self.current_time))
        .num_milliseconds() as f64;
        let elapsed = (self.current_time
            - self
                .scheduled_events
                .front()
                .map(|e| e.time)
                .unwrap_or(self.current_time))
        .num_milliseconds() as f64;
        if total > 0.0 {
            (elapsed / total).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// Clock builder for fluent configuration
pub struct ClockBuilder {
    start_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
    step_size: Duration,
    speed: f64,
}

impl ClockBuilder {
    pub fn new(start_time: DateTime<Utc>, end_time: DateTime<Utc>) -> Self {
        Self {
            start_time,
            end_time,
            step_size: Duration::minutes(1),
            speed: 1.0,
        }
    }

    pub fn step_size(mut self, step_size: Duration) -> Self {
        self.step_size = step_size;
        self
    }

    pub fn speed(mut self, multiplier: f64) -> Self {
        self.speed = multiplier;
        self
    }

    pub fn build(self) -> VirtualClock {
        VirtualClock::new(self.start_time, self.end_time)
            .with_step_size(self.step_size)
            .with_speed(self.speed)
    }
}

/// Trading session helpers
pub mod session {
    use chrono::{DateTime, Datelike, Duration, TimeZone, Timelike, Utc, Weekday};

    /// Check if a timestamp is during regular trading hours (US)
    pub fn is_us_market_hours(dt: DateTime<Utc>) -> bool {
        // Convert to US Eastern (UTC-5/-4)
        // Simplified: 9:30 AM - 4:00 PM ET = 13:30 - 20:00 UTC (standard) / 13:30 - 20:00 UTC (DST)
        let hour = dt.hour();
        let minute = dt.minute();
        let weekday = dt.weekday();

        // Skip weekends
        if weekday == Weekday::Sat || weekday == Weekday::Sun {
            return false;
        }

        // Regular hours: 13:30 - 20:00 UTC
        let mins = hour * 60 + minute;
        (13 * 60 + 30..20 * 60).contains(&mins)
    }

    /// Check if timestamp is during pre-market (4:00 - 9:30 AM ET)
    pub fn is_pre_market(dt: DateTime<Utc>) -> bool {
        let hour = dt.hour();
        let minute = dt.minute();
        let weekday = dt.weekday();

        if weekday == Weekday::Sat || weekday == Weekday::Sun {
            return false;
        }

        let mins = hour * 60 + minute;
        (8 * 60..13 * 60 + 30).contains(&mins)
    }

    /// Check if timestamp is during after-hours (4:00 - 8:00 PM ET)
    pub fn is_after_hours(dt: DateTime<Utc>) -> bool {
        let hour = dt.hour();
        let minute = dt.minute();
        let weekday = dt.weekday();

        if weekday == Weekday::Sat || weekday == Weekday::Sun {
            return false;
        }

        let mins = hour * 60 + minute;
        (20 * 60..24 * 60).contains(&mins)
    }

    /// Get next market open time
    pub fn next_market_open(from: DateTime<Utc>) -> DateTime<Utc> {
        let mut next = from;
        loop {
            next += Duration::days(1);
            // 9:30 AM ET = 13:30 UTC
            next = Utc
                .with_ymd_and_hms(next.year(), next.month(), next.day(), 13, 30, 0)
                .unwrap();
            if next.weekday() != Weekday::Sat && next.weekday() != Weekday::Sun {
                return next;
            }
        }
    }

    /// Get next market close time
    pub fn next_market_close(from: DateTime<Utc>) -> DateTime<Utc> {
        // 4:00 PM ET = 20:00 UTC
        let close = Utc
            .with_ymd_and_hms(from.year(), from.month(), from.day(), 20, 0, 0)
            .unwrap();
        if close > from && from.weekday() != Weekday::Sat && from.weekday() != Weekday::Sun {
            close
        } else {
            next_market_open(from) + Duration::hours(6) + Duration::minutes(30)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn test_clock_step() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap();
        let mut clock = VirtualClock::new(start, end).with_step_size(Duration::minutes(15));

        assert_eq!(clock.now(), start);
        assert!(clock.step());
        assert_eq!(clock.now(), start + Duration::minutes(15));
        assert!(clock.step());
        assert_eq!(clock.now(), start + Duration::minutes(30));
    }

    #[test]
    fn test_clock_finished() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 1, 9, 45, 0).unwrap();
        let mut clock = VirtualClock::new(start, end).with_step_size(Duration::minutes(15));

        assert!(!clock.is_finished());
        clock.step(); // 9:45
        assert!(clock.is_finished());
    }

    #[test]
    fn test_session_hours() {
        let dt = Utc.with_ymd_and_hms(2024, 1, 15, 14, 0, 0).unwrap(); // Monday 9 AM ET
        assert!(session::is_us_market_hours(dt));

        let dt = Utc.with_ymd_and_hms(2024, 1, 15, 8, 0, 0).unwrap(); // Monday 3 AM ET
        assert!(!session::is_us_market_hours(dt));
        assert!(session::is_pre_market(dt));

        let dt = Utc.with_ymd_and_hms(2024, 1, 13, 14, 0, 0).unwrap(); // Saturday
        assert!(!session::is_us_market_hours(dt));
    }
}
