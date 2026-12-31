import { afterEach, expect, test } from "bun:test";

import { openStorage } from "../../lib/people/storage";
import type { Project } from "../../lib/people/types";

/** How the browser ends a write, with the events in the order the IndexedDB specification gives. */
type Ending =
  | { kind: "committed" }
  /** The commit fails, for example on a full disk: `abort` alone, with the error. */
  | { kind: "commit failed"; error: DOMException }
  /** The request fails: its `error` bubbles while the transaction has no error yet, then `abort`. */
  | { kind: "request failed"; error: DOMException }
  /** Something called `abort()`: `abort` without an error. */
  | { kind: "aborted" };

type Handler = (() => void) | null;

/** An `indexedDB` whose one write ends as told. Counts how often the database was closed. */
function browserThatEnds(ending: Ending) {
  const seen = { closed: 0 };
  const transaction = {
    error: null as DOMException | null,
    oncomplete: null as Handler,
    onerror: null as Handler,
    onabort: null as Handler,
    objectStore: () => ({
      put: () => {
        queueMicrotask(end);
        return { result: undefined };
      },
    }),
  };
  const end = () => {
    if (ending.kind === "committed") return transaction.oncomplete?.();
    if (ending.kind === "request failed") transaction.onerror?.();
    transaction.error = "error" in ending ? ending.error : null;
    transaction.onabort?.();
  };
  const database = { transaction: () => transaction, close: () => seen.closed++ };
  const indexedDB = {
    open: () => {
      const request = { result: database, onsuccess: null as Handler };
      queueMicrotask(() => request.onsuccess?.());
      return request;
    },
  };
  Object.assign(globalThis, { indexedDB });
  return seen;
}

afterEach(() => Reflect.deleteProperty(globalThis, "indexedDB"));

const project = {
  investigation: { id: "one", name: "One", createdAt: "2026-01-01T00:00:00.000Z" },
} as Project;
const save = () => openStorage(null).put(project, "{}");
const full = () => new DOMException("The quota has been exceeded.", "QuotaExceededError");

test("a save counts once the browser has committed it", async () => {
  const seen = browserThatEnds({ kind: "committed" });
  await save();
  expect(seen.closed).toBe(1);
});

test("a save the browser cannot commit fails with the reason", async () => {
  const error = full();
  const seen = browserThatEnds({ kind: "commit failed", error });
  await expect(save()).rejects.toBe(error);
  expect(seen.closed).toBe(1);
});

test("a refused write fails with the reason, which the browser sets only when it aborts", async () => {
  const error = full();
  browserThatEnds({ kind: "request failed", error });
  await expect(save()).rejects.toBe(error);
});

test("an abort without a reason still fails with an error", async () => {
  browserThatEnds({ kind: "aborted" });
  await expect(save()).rejects.toMatchObject({ name: "AbortError" });
});
