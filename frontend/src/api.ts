/**
 * Call only the local application's same-origin JSON API and retain actionable failure text.
 */
export async function request<T>(
  path: string,
  body?: unknown,
  signal?: AbortSignal,
): Promise<T> {
  const response = await fetch(path, {
    method: body === undefined ? "GET" : "POST",
    signal,
    headers:
      body === undefined
        ? {}
        : { "Content-Type": "application/json", "X-Ripplemap-Request": "1" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const value = await response.json().catch(() => {
    throw new Error(`Local request failed (${response.status}).`);
  });
  if (!response.ok)
    throw new Error(
      value.error?.message ?? `Local request failed (${response.status}).`,
    );
  return value;
}

/**
 * Preserve full revision and document identity in shareable local source links.
 */
export function sourceUrl(target: import("./types").SourceTarget): string {
  const params = new URLSearchParams({
    view: "source",
    repository: target.repository,
    commit: target.commit,
    path: target.path,
    line: String(target.line),
  });
  return `/?${params}`;
}
