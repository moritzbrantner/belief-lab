export const mebibyte = 1_048_576;

export function download(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export const pretty = (value: unknown) => JSON.stringify(value, null, 2);

/** Fetches a committed example that is published with the site. */
export async function fetchExample(path: string) {
  const response = await fetch(siteUrl(path), { signal: AbortSignal.timeout(15_000) });
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return response.text();
}

export const siteUrl = (path: string) => `/belief-lab/${path}`;
