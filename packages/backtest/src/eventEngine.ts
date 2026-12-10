/**
 * @quanteon/backtest - Event Engine
 *
 * Deterministic event-driven engine for backtesting.
 */

import { MarketEvent } from "./types";

/** Scheduled event with priority */
export interface ScheduledEvent {
  event: MarketEvent;
  priority: number;
  scheduledAt: Date;
  scheduledMs: number;
  sequence: number;
}

/** Event handler type */
export type EventHandler = (event: MarketEvent) => Promise<void> | void;

/** Event priority levels */
export const EventPriority = {
  IMMEDIATE: 0,
  HIGH: 10,
  NORMAL: 50,
  LOW: 100,
} as const;

/**
 * Deterministic Event Engine
 * Uses a binary min-heap ordered by (timestamp, priority, sequence)
 * for O(log N) scheduling and O(log N) dequeue.
 */
export class EventEngine {
  private heap: ScheduledEvent[] = [];
  private sequence: number = 0;
  private handlers: Map<string, EventHandler[]> = new Map();
  private maxEvents: number;
  private currentTime: Date;

  constructor(options: { maxEvents?: number; initialTime?: Date } = {}) {
    this.maxEvents = options.maxEvents ?? 1000000;
    this.currentTime = options.initialTime ?? new Date();
  }

  /** Compare two scheduled events: returns < 0 if a comes before b */
  private compare(a: ScheduledEvent, b: ScheduledEvent): number {
    if (a.scheduledMs !== b.scheduledMs) {
      return a.scheduledMs - b.scheduledMs;
    }
    if (a.priority !== b.priority) {
      return a.priority - b.priority;
    }
    return a.sequence - b.sequence;
  }

  private siftUp(index: number): void {
    const item = this.heap[index]!;
    while (index > 0) {
      const parentIdx = (index - 1) >> 1;
      const parent = this.heap[parentIdx]!;
      if (this.compare(item, parent) >= 0) break;
      this.heap[index] = parent;
      index = parentIdx;
    }
    this.heap[index] = item;
  }

  private siftDown(index: number): void {
    const len = this.heap.length;
    const item = this.heap[index]!;
    const half = len >> 1;
    while (index < half) {
      let childIdx = (index << 1) + 1;
      let child = this.heap[childIdx]!;
      const rightIdx = childIdx + 1;
      if (rightIdx < len) {
        const right = this.heap[rightIdx]!;
        if (this.compare(right, child) < 0) {
          childIdx = rightIdx;
          child = right;
        }
      }
      if (this.compare(item, child) <= 0) break;
      this.heap[index] = child;
      index = childIdx;
    }
    this.heap[index] = item;
  }

  /** Schedule an event for processing */
  scheduleEvent(
    event: MarketEvent,
    priority: number = EventPriority.NORMAL,
  ): void {
    if (this.heap.length >= this.maxEvents) {
      throw new Error(`Event queue full (max: ${this.maxEvents})`);
    }

    const scheduled: ScheduledEvent = {
      event,
      priority,
      scheduledAt: event.timestamp,
      scheduledMs: event.timestamp.getTime(),
      sequence: this.sequence++,
    };

    this.heap.push(scheduled);
    this.siftUp(this.heap.length - 1);
  }

  /** Peek at next event without removing it */
  peek(): MarketEvent | null {
    return this.heap[0]?.event ?? null;
  }

  /** Get next event */
  nextEvent(): MarketEvent | null {
    if (this.heap.length === 0) return null;
    const top = this.heap[0]!;
    const last = this.heap.pop()!;
    if (this.heap.length > 0) {
      this.heap[0] = last;
      this.siftDown(0);
    }
    this.currentTime = top.scheduledAt;
    return top.event;
  }

  /** Dispatch an event to registered handlers */
  async dispatch(event: MarketEvent): Promise<void> {
    const typeHandlers = this.handlers.get(event.type);
    if (typeHandlers) {
      for (const handler of typeHandlers) {
        await handler(event);
      }
    }
    const wildcardHandlers = this.handlers.get("*");
    if (wildcardHandlers) {
      for (const handler of wildcardHandlers) {
        await handler(event);
      }
    }
  }

  /** Check if queue has events */
  hasEvents(): boolean {
    return this.heap.length > 0;
  }

  /** Get current event count */
  getEventCount(): number {
    return this.heap.length;
  }

  /** Get current simulation time */
  getCurrentTime(): Date {
    return this.currentTime;
  }

  /** Register event handler */
  on(eventType: string, handler: EventHandler): void {
    const handlers = this.handlers.get(eventType) ?? [];
    handlers.push(handler);
    this.handlers.set(eventType, handlers);
  }

  /** Remove event handler */
  off(eventType: string, handler: EventHandler): void {
    const handlers = this.handlers.get(eventType);
    if (!handlers) return;
    const index = handlers.indexOf(handler);
    if (index >= 0) handlers.splice(index, 1);
  }

  /** Clear all events */
  clear(): void {
    this.heap = [];
    this.sequence = 0;
  }

  /** Reset with new initial time */
  reset(initialTime: Date): void {
    this.clear();
    this.currentTime = initialTime;
  }
}

/**
 * Event Engine Builder for fluent configuration
 */
export class EventEngineBuilder {
  private maxEvents: number = 1000000;
  private initialTime: Date = new Date();

  withMaxEvents(max: number): this {
    this.maxEvents = max;
    return this;
  }

  withTimestamp(time: Date): this {
    this.initialTime = time;
    return this;
  }

  withDeterministic(_enabled: boolean = true): this {
    // Deterministic is always enabled
    return this;
  }

  build(): EventEngine {
    return new EventEngine({
      maxEvents: this.maxEvents,
      initialTime: this.initialTime,
    });
  }
}
