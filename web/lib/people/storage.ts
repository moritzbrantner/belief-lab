import type { Project } from "./types";

export type Saved = { id: string; name: string; updatedAt?: string };
export type Storage = {
  label: string;
  list(): Promise<Saved[]>;
  get(id: string): Promise<string | null>;
  put(project: Project, text: string): Promise<unknown>;
  remove(id: string): Promise<unknown>;
};

/** Browser database on the public site, files on this computer in the local workbench. */
export const openStorage = (token: string | null) =>
  token ? nativeStorage(token) : browserStorage();

const store = "investigations";

function browserStorage(): Storage {
  const open = () =>
    new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("belief-lab", 1);
      request.onupgradeneeded = () => request.result.createObjectStore(store, { keyPath: "id" });
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  const run = async <T>(
    mode: IDBTransactionMode,
    action: (items: IDBObjectStore) => IDBRequest<T>,
  ) => {
    const database = await open();
    try {
      return await new Promise<T>((resolve, reject) => {
        const transaction = database.transaction(store, mode);
        const request = action(transaction.objectStore(store));
        // Every transaction ends in exactly one of these two. A failed request and a failed
        // commit (a full disk, for example) both end in `abort`. The `error` event that a
        // failed request sends first comes before the transaction knows its error.
        transaction.oncomplete = () => resolve(request.result);
        transaction.onabort = () =>
          reject(
            transaction.error ??
              new DOMException("The browser stopped saving without giving a reason.", "AbortError"),
          );
      });
    } finally {
      database.close();
    }
  };
  type Entry = Saved & { text: string };
  return {
    label: "Saved in this browser (IndexedDB). Export a project file to move it to another device.",
    list: async () => (await run<Entry[]>("readonly", (items) => items.getAll())).map(summary),
    get: async (id) =>
      (await run<Entry | undefined>("readonly", (items) => items.get(id)))?.text ?? null,
    put: ({ investigation }, text) =>
      run("readwrite", (items) =>
        items.put({ ...investigation, updatedAt: new Date().toISOString(), text }),
      ),
    remove: (id) => run("readwrite", (items) => items.delete(id)),
  };
}

const summary = ({ id, name, updatedAt }: Saved): Saved => ({ id, name, updatedAt });

function nativeStorage(token: string): Storage {
  const call = async (path: string, options: RequestInit = {}) => {
    const response = await fetch(`/api/investigations${path}`, {
      ...options,
      headers: { "Content-Type": "application/json", "X-Belief-Token": token },
    });
    if (!response.ok) {
      const failure = (await response.json().catch(() => null)) as {
        error?: { message?: string };
      } | null;
      throw new Error(
        failure?.error?.message ?? `Local storage request failed: ${response.status}`,
      );
    }
    return response;
  };
  return {
    label: "Saved on this computer by the local workbench.",
    list: async () => (await call("")).json() as Promise<Saved[]>,
    get: async (id) => (await call(`/${id}`)).text(),
    put: ({ investigation }, text) => call(`/${investigation.id}`, { method: "PUT", body: text }),
    remove: (id) => call(`/${id}`, { method: "DELETE" }),
  };
}
