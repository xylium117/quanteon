//! Virtual Clock for Backtesting
//!
//! Provides time control for deterministic backtesting with scheduling,
//! speed control, and event-driven time advancement.

use std::collections::BinaryHeap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeDelta, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{BacktestError, BacktestId, Result};

/// Scheduled event for the virtual clock
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEvent {
    pub id: u64,
    pub timestamp: DateTime<Utc>,
    pub event_type: ScheduledEventType,
    pub payload: serde_json::Value,
}

/// Type of scheduled event
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScheduledEventType {
    BarUpdate,
    TickUpdate,
    OrderExpiry,
    MarginCheck,
    RiskCheck,
    Custom(u32),
}

/// Event handler trait
pub trait ClockEventHandler: Send + Sync {
    fn handle_event(&self, event: &ScheduledEvent, clock: &VirtualClock);
}

/// Virtual clock for deterministic time control
#[derive(Debug)]
pub struct VirtualClock {
    /// Current virtual time
    current_time: RwLock<DateTime<Utc>>,
    /// Start time of the backtest
    start_time: DateTime<Utc>,
    /// End time of the backtest
    end_time: DateTime<Utc>,
    /// Scheduled events (min-heap by timestamp)
    event_queue: RwLock<BinaryHeap<ScheduledEventWrapper>>,
    /// Event ID counter
    event_id_counter: AtomicU64,
    /// Speed multiplier (1.0 = real-time, >1 = faster, <1 = slower)
    speed: RwLock<f64>,
    /// Whether clock is running
    running: AtomicBool,
    /// Whether clock is paused
    paused: AtomicBool,
    /// Real time when started (for speed calculation)
    real_start: RwLock<Option<Instant>>,
    /// Virtual time when started
    virtual_start: RwLock<Option<DateTime<Utc>>>,
    /// Event handlers
    handlers: RwLock<Vec<Arc<dyn ClockEventHandler>>>,
    /// Step mode (manual stepping)
    step_mode: AtomicBool,
    /// Step condition variable
    step_notify: Arc<std::sync::Condvar>,
    step_mutex: Arc<std::sync::Mutex<bool>>,
}

/// Wrapper for BinaryHeap ordering (min-heap by timestamp)
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ScheduledEventWrapper {
    event: ScheduledEvent,
    // Reverse ordering for min-heap
    reverse_timestamp: DateTime<Utc>,
}

impl PartialEq for ScheduledEventWrapper {
    fn eq(&self, other: &Self) -> bool {
        self.reverse_timestamp == other.reverse_timestamp
    }
}

impl Eq for ScheduledEventWrapper {}

impl PartialOrd for ScheduledEventWrapper {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        // Reverse for min-heap
        other.reverse_timestamp.partial_cmp(&self.reverse_timestamp)
    }
}

impl Ord for ScheduledEventWrapper {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.reverse_timestamp.cmp(&self.reverse_timestamp)
    }
}

impl VirtualClock {
    /// Create a new virtual clock
    pub fn new(start_time: DateTime<Utc>, end_time: DateTime<Utc>) -> Result<Self> {
        if start_time >= end_time {
            return Err(BacktestError::ConfigError(
                "Start time must be before end time".to_string(),
            ));
        }

        Ok(Self {
            current_time: RwLock::new(start_time),
            start_time,
            end_time,
            event_queue: RwLock::new(BinaryHeap::new()),
            event_id_counter: AtomicU64::new(1),
            speed: RwLock::new(1.0),
            running: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            real_start: RwLock::new(None),
            virtual_start: RwLock::new(None),
            handlers: RwLock::new(Vec::new()),
            step_mode: AtomicBool::new(false),
            step_notify: Arc::new(std::sync::Condvar::new()),
            step_mutex: Arc::new(std::sync::Mutex::new(false)),
        })
    }

    /// Create a clock with default 1-day range
    pub fn new_day(start: DateTime<Utc>) -> Result<Self> {
        Self::new(start, start + TimeDelta::days(1))
    }

    /// Get current virtual time
    pub fn now(&self) -> DateTime<Utc> {
        *self.current_time.read()
    }

    /// Get start time
    pub fn start_time(&self) -> DateTime<Utc> {
        self.start_time
    }

    /// Get end time
    pub fn end_time(&self) -> DateTime<Utc> {
        self.end_time
    }

    /// Check if backtest is complete
    pub fn is_complete(&self) -> bool {
        let now = self.now();
        now >= self.end_time
    }

    /// Set speed multiplier
    pub fn set_speed(&self, speed: f64) -> Result<()> {
        if speed <= 0.0 {
            return Err(BacktestError::ConfigError(
                "Speed must be positive".to_string(),
            ));
        }
        *self.speed.write() = speed;
        Ok(())
    }

    /// Get current speed
    pub fn speed(&self) -> f64 {
        *self.speed.read()
    }

    /// Start the clock (begin time advancement)
    pub fn start(&self) {
        self.running.store(true, Ordering::Relaxed);
        self.paused.store(false, Ordering::Relaxed);
        *self.real_start.write() = Some(Instant::now());
        *self.virtual_start.write() = Some(self.now());
    }

    /// Pause the clock
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Relaxed);
    }

    /// Resume the clock
    pub fn resume(&self) {
        self.paused.store(false, Ordering::Relaxed);
    }

    /// Stop the clock
    pub fn stop(&self) {
        self.running.store(false, Ordering::Relaxed);
        self.paused.store(false, Ordering::Relaxed);
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// Check if paused
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Enable/disable step mode
    pub fn set_step_mode(&self, enabled: bool) {
        self.step_mode.store(enabled, Ordering::Relaxed);
    }

    /// Check if in step mode
    pub fn is_step_mode(&self) -> bool {
        self.step_mode.load(Ordering::Relaxed)
    }

    /// Step to the next scheduled event
    pub fn step(&self) -> Result<Option<ScheduledEvent>> {
        let mut queue = self.event_queue.write();

        if let Some(wrapper) = queue.pop() {
            let event = wrapper.event;
            let event_time = event.timestamp;

            // Advance time to event time
            if event_time > self.now() {
                *self.current_time.write() = event_time;
            }

            // Notify step mode waiters
            if self.is_step_mode() {
                let mut stepped = self.step_mutex.lock().unwrap();
                *stepped = true;
                self.step_notify.notify_all();
            }

            // Call handlers
            let handlers = self.handlers.read();
            for handler in handlers.iter() {
                handler.handle_event(&event, self);
            }

            Ok(Some(event))
        } else {
            Ok(None)
        }
    }

    /// Step until a specific time
    pub fn step_until(&self, target_time: DateTime<Utc>) -> Result<Vec<ScheduledEvent>> {
        let mut events = Vec::new();

        while !self.is_complete() && self.now() < target_time {
            if let Some(event) = self.step()? {
                events.push(event);
            } else {
                // No more events, advance to target or end
                let new_time = target_time.min(self.end_time);
                if new_time > self.now() {
                    *self.current_time.write() = new_time;
                }
                break;
            }
        }

        Ok(events)
    }

    /// Run the clock until completion (blocking)
    pub fn run(&self) -> Result<()> {
        self.start();

        while self.is_running() && !self.is_complete() {
            if self.is_paused() {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }

            if self.is_step_mode() {
                // Wait for step signal
                let mut stepped = self.step_mutex.lock().unwrap();
                while !*stepped && self.is_running() && !self.is_complete() {
                    stepped = self.step_notify.wait(stepped).unwrap();
                }
                *stepped = false;
            }

            self.step()?;

            // Apply speed control
            let speed = self.speed();
            if speed != 1.0 && speed > 0.0 {
                // Calculate sleep duration based on speed
                // This is a simplified version - real implementation would
                // track virtual time advancement vs real time
                std::thread::sleep(Duration::from_millis(
                    (1000.0 / speed.max(0.001)) as u64
                ));
            }
        }

        Ok(())
    }

    /// Schedule an event
    pub fn schedule(&self, timestamp: DateTime<Utc>, event_type: ScheduledEventType, payload: serde_json::Value) -> Result<u64> {
        if timestamp < self.now() {
            return Err(BacktestError::ConfigError(
                "Cannot schedule event in the past".to_string(),
            ));
        }
        if timestamp > self.end_time {
            return Err(BacktestError::ConfigError(
                "Cannot schedule event after end time".to_string(),
            ));
        }

        let id = self.event_id_counter.fetch_add(1, Ordering::Relaxed);
        let event = ScheduledEvent {
            id,
            timestamp,
            event_type,
            payload,
        };

        let wrapper = ScheduledEventWrapper {
            reverse_timestamp: timestamp,
            event,
        };

        self.event_queue.write().push(wrapper);
        Ok(id)
    }

    /// Schedule a recurring event
    pub fn schedule_recurring(
        &self,
        start: DateTime<Utc>,
        interval: TimeDelta,
        event_type: ScheduledEventType,
        payload: serde_json::Value,
    ) -> Result<Vec<u64>> {
        let mut ids = Vec::new();
        let mut current = start;

        while current <= self.end_time {
            let id = self.schedule(current, event_type, payload.clone())?;
            ids.push(id);
            current = current + interval;
        }

        Ok(ids)
    }

    /// Cancel a scheduled event
    pub fn cancel(&self, event_id: u64) -> Result<bool> {
        let mut queue = self.event_queue.write();
        let len_before = queue.len();

        // BinaryHeap doesn't support efficient removal, so we rebuild
        let events: Vec<_> = queue.drain().filter(|w| w.event.id != event_id).collect();
        for e in events {
            queue.push(e);
        }

        Ok(queue.len() < len_before)
    }

    /// Get next scheduled event time without popping
    pub fn next_event_time(&self) -> Option<DateTime<Utc>> {
        self.event_queue.read().peek().map(|w| w.event.timestamp)
    }

    /// Get number of scheduled events
    pub fn scheduled_count(&self) -> usize {
        self.event_queue.read().len()
    }

    /// Register an event handler
    pub fn register_handler(&self, handler: Arc<dyn ClockEventHandler>) {
        self.handlers.write().push(handler);
    }

    /// Advance time by a duration (for testing/manual control)
    pub fn advance(&self, delta: TimeDelta) -> Result<()> {
        let new_time = self.now() + delta;
        if new_time > self.end_time {
            return Err(BacktestError::ConfigError(
                "Cannot advance past end time".to_string(),
            ));
        }
        *self.current_time.write() = new_time;
        Ok(())
    }

    /// Reset clock to start time
    pub fn reset(&self) -> Result<()> {
        self.stop();
        *self.current_time.write() = self.start_time;
        self.event_queue.write().clear();
        self.event_id_counter.store(1, Ordering::Relaxed);
        Ok(())
    }

    /// Get elapsed virtual time
    pub fn elapsed_virtual(&self) -> TimeDelta {
        self.now() - self.start_time
    }

    /// Get elapsed real time (if running)
    pub fn elapsed_real(&self) -> Option<Duration> {
        self.real_start.read().map(|start| start.elapsed())
    }

    /// Serialize clock state
    pub fn serialize(&self) -> Result<ClockState> {
        Ok(ClockState {
            current_time: self.now(),
            start_time: self.start_time,
            end_time: self.end_time,
            speed: self.speed(),
            running: self.is_running(),
            paused: self.is_paused(),
            step_mode: self.is_step_mode(),
            scheduled_events: self.event_queue.read().iter().map(|w| w.event.clone()).collect(),
            next_event_id: self.event_id_counter.load(Ordering::Relaxed),
        })
    }

    /// Deserialize clock state
    pub fn deserialize(&self, state: ClockState) -> Result<()> {
        *self.current_time.write() = state.current_time;
        *self.speed.write() = state.speed;
        self.running.store(state.running, Ordering::Relaxed);
        self.paused.store(state.paused, Ordering::Relaxed);
        self.step_mode.store(state.step_mode, Ordering::Relaxed);
        self.event_id_counter.store(state.next_event_id, Ordering::Relaxed);

        let mut queue = self.event_queue.write();
        queue.clear();
        for event in state.scheduled_events {
            queue.push(ScheduledEventWrapper {
                reverse_timestamp: event.timestamp,
                event,
            });
        }

        Ok(())
    }
}

/// Serializable clock state for checkpointing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockState {
    pub current_time: DateTime<Utc>,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub speed: f64,
    pub running: bool,
    pub paused: bool,
    pub step_mode: bool,
    pub scheduled_events: Vec<ScheduledEvent>,
    pub next_event_id: u64,
}

/// Clock configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockConfig {
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub initial_speed: f64,
    pub step_mode: bool,
    pub schedule_bars: bool,
    pub bar_interval: Option<TimeDelta>,
    pub schedule_ticks: bool,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            start_time: Utc::now(),
            end_time: Utc::now() + TimeDelta::days(1),
            initial_speed: 1.0,
            step_mode: false,
            schedule_bars: true,
            bar_interval: Some(TimeDelta::minutes(1)),
            schedule_ticks: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_clock_creation() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);
        let clock = VirtualClock::new(start, end).unwrap();

        assert_eq!(clock.now(), start);
        assert_eq!(clock.start_time(), start);
        assert_eq!(clock.end_time(), end);
        assert!(!clock.is_complete());
    }

    #[test]
    fn test_clock_advance() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);
        let clock = VirtualClock::new(start, end).unwrap();

        clock.advance(TimeDelta::minutes(30)).unwrap();
        assert_eq!(clock.now(), start + TimeDelta::minutes(30));
    }

    #[test]
    fn test_schedule_event() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);
        let clock = VirtualClock::new(start, end).unwrap();

        let id = clock.schedule(
            start + TimeDelta::minutes(15),
            ScheduledEventType::BarUpdate,
            serde_json::json!({"symbol": "AAPL"}),
        ).unwrap();

        assert_eq!(clock.scheduled_count(), 1);
        assert_eq!(clock.next_event_time(), Some(start + TimeDelta::minutes(15)));

        clock.cancel(id).unwrap();
        assert_eq!(clock.scheduled_count(), 0);
    }

    #[test]
    fn test_step_mode() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);
        let clock = VirtualClock::new(start, end).unwrap();

        clock.set_step_mode(true);
        assert!(clock.is_step_mode());

        clock.schedule(
            start + TimeDelta::minutes(5),
            ScheduledEventType::BarUpdate,
            serde_json::Value::Null,
        ).unwrap();

        let event = clock.step().unwrap().unwrap();
        assert_eq!(event.timestamp, start + TimeDelta::minutes(5));
        assert_eq!(clock.now(), start + TimeDelta::minutes(5));
    }

    #[test]
    fn test_speed_control() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);
        let clock = VirtualClock::new(start, end).unwrap();

        clock.set_speed(10.0).unwrap();
        assert_eq!(clock.speed(), 10.0);

        clock.set_speed(0.5).unwrap();
        assert_eq!(clock.speed(), 0.5);
    }

    #[test]
    fn test_recurring_schedule() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(1);
        let clock = VirtualClock::new(start, end).unwrap();

        let ids = clock.schedule_recurring(
            start,
            TimeDelta::minutes(15),
            ScheduledEventType::BarUpdate,
            serde_json::Value::Null,
        ).unwrap();

        // Should have 5 events (0, 15, 30, 45, 60 minutes)
        assert_eq!(ids.len(), 5);
        assert_eq!(clock.scheduled_count(), 5);
    }

    #[test]
    fn test_serialization() {
        let start = Utc.with_ymd_and_hms(2024, 1, 1, 9, 30, 0).unwrap();
        let end = start + TimeDelta::hours(6);
        let clock = VirtualClock::new(start, end).unwrap();

        clock.schedule(
            start + TimeDelta::minutes(30),
            ScheduledEventType::BarUpdate,
            serde_json::json!({"test": true}),
        ).unwrap();

        let state = clock.serialize().unwrap();
        assert_eq!(state.current_time, start);
        assert_eq!(state.scheduled_events.len(), 1);

        // Create new clock and deserialize
        let clock2 = VirtualClock::new(start, end).unwrap();
        clock2.deserialize(state).unwrap();

        assert_eq!(clock2.now(), start);
        assert_eq!(clock2.scheduled_count(), 1);
    }
}