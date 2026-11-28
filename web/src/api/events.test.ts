import { QueryClient } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { connectEvents, type EventsState, type EventSourceLike } from "./events";
import { keys } from "./keys";

class FakeSource implements EventSourceLike {
  static all: FakeSource[] = [];
  closed = false;
  private listeners = new Map<string, Array<(event: Event) => void>>();

  constructor(readonly url: string) {
    FakeSource.all.push(this);
  }
  addEventListener(type: string, listener: (event: Event) => void) {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener]);
  }
  close() {
    this.closed = true;
  }
  emit(type: string, event: Event) {
    for (const listener of this.listeners.get(type) ?? []) listener(event);
  }
  message(type: string, data: unknown) {
    this.emit(type, new MessageEvent(type, { data: JSON.stringify(data) }));
  }
}

const last = () => FakeSource.all[FakeSource.all.length - 1]!;

function setup() {
  const client = new QueryClient();
  const states: EventsState[] = [];
  const stop = connectEvents(client, (state) => states.push(state), {
    createSource: (url) => new FakeSource(url),
    baseDelay: 1000,
    maxDelay: 4000,
  });
  return { client, states, stop, state: () => states[states.length - 1]! };
}

const invalidated = (client: QueryClient, key: readonly unknown[]) =>
  client.getQueryState(key)?.isInvalidated === true;

beforeEach(() => {
  FakeSource.all = [];
  vi.useFakeTimers();
});
afterEach(() => vi.useRealTimers());

describe("events", () => {
  it("an items event refetches the queries it touches", () => {
    const { client, stop } = setup();
    client.setQueryData(keys.items.get("tasks/CS-4"), {});
    client.setQueryData(keys.items.list({ type: "task" }), []);
    client.setQueryData(keys.code("find", { target: "X" }), {});

    last().message("items", { ids: ["tasks/CS-4"] });

    expect(invalidated(client, keys.items.get("tasks/CS-4"))).toBe(true);
    expect(invalidated(client, keys.items.list({ type: "task" }))).toBe(true);
    stop();
  });

  it("a reconnect refetches everything", () => {
    const { client, stop } = setup();
    last().emit("open", new Event("open"));
    client.setQueryData(keys.config(), {});
    last().emit("error", new Event("error"));
    vi.advanceTimersByTime(60_000);
    last().emit("open", new Event("open"));
    expect(invalidated(client, keys.config())).toBe(true);
    stop();
  });
});
