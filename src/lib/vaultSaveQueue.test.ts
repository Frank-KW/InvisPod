import { describe, expect, it, vi } from "vitest";

import { VaultSaveQueue, type SaveState } from "./vaultSaveQueue";

const deferred = () => {
  let resolve!: () => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<void>((nextResolve, nextReject) => {
    resolve = nextResolve;
    reject = nextReject;
  });
  return { promise, resolve, reject };
};

describe("VaultSaveQueue", () => {
  it("waits for an in-flight save and then persists the newest revision", async () => {
    let payload = "revision-1";
    const first = deferred();
    const saved: string[] = [];
    const queue = new VaultSaveQueue({
      getPayload: () => payload,
      save: async (value) => {
        saved.push(value);
        if (value === "revision-1") await first.promise;
      },
      onState: () => undefined,
      delayMs: 0
    });
    queue.markSaved("revision-0");

    queue.schedule();
    await new Promise((resolve) => setTimeout(resolve, 0));
    payload = "revision-2";
    queue.schedule();
    const flush = queue.flush();
    first.resolve();
    await flush;

    expect(saved).toEqual(["revision-1", "revision-2"]);
  });

  it("keeps a failed revision dirty and retries it", async () => {
    let shouldFail = true;
    const states: SaveState[] = [];
    const saved: string[] = [];
    const queue = new VaultSaveQueue({
      getPayload: () => "revision-1",
      save: async (value) => {
        if (shouldFail) throw new Error("disk full");
        saved.push(value);
      },
      onState: (state) => states.push(state)
    });
    queue.markSaved("revision-0");

    await expect(queue.flush()).rejects.toThrow("disk full");
    expect(states[states.length - 1]).toEqual({ phase: "failed", error: "disk full" });

    shouldFail = false;
    await queue.flush();
    expect(saved).toEqual(["revision-1"]);
    expect(states[states.length - 1]).toEqual({ phase: "saved", error: "" });
  });

  it("debounces ordinary saves", async () => {
    vi.useFakeTimers();
    const saved: string[] = [];
    let payload = "revision-1";
    const queue = new VaultSaveQueue({
      getPayload: () => payload,
      save: async (value) => {
        saved.push(value);
      },
      onState: () => undefined,
      delayMs: 250
    });
    queue.markSaved("revision-0");

    queue.schedule();
    payload = "revision-2";
    queue.schedule();
    await vi.advanceTimersByTimeAsync(250);

    expect(saved).toEqual(["revision-2"]);
    vi.useRealTimers();
  });
});
