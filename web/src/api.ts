import type { Audit, Board, DropSummary, Proof } from "./types";

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
  ) {
    super(`${status} ${code}`);
  }
}

let operator = "";
export function connected() { return operator.length > 0; }
export function setOperator(key: string) { operator = key; }

export async function request<T>(path: string, token = operator, payload?: object, key?: string): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, {
      headers: {
        Accept: "application/json",
        ...(token && { Authorization: "Bearer " + token }),
        ...(key && { "Idempotency-Key": key }),
        ...(payload && { "Content-Type": "application/json" }),
      },
      method: payload ? "POST" : "GET",
      body: payload ? JSON.stringify(payload) : undefined,
      redirect: "error", cache: "no-store", signal: AbortSignal.timeout(15000),
    });
  } catch {
    throw new ApiError(0, "unreachable");
  }
  const body: unknown = await response.json().catch(() => null);
  if (!response.ok) {
    const code = (body as { error?: { code?: string } } | null)?.error?.code ?? "error";
    throw new ApiError(response.status, code);
  }
  return body as T;
}

const prefix = import.meta.env.DEV ? "/api" : "";
export const listDrops = () => request<{ drops: DropSummary[] }>(prefix + "/v1/drops");
export const readBoard = (id: string) => request<Board>(`${prefix}/v1/drops/${id}/board`);
export const readAudit = (id: string) => request<Audit>(`${prefix}/v1/drops/${id}/audit`);
export const readProof = (id: string) => request<Proof>(`${prefix}/v1/drops/${id}/proof`);

export async function readReport<T>(name: string): Promise<T | null> {
  const response = await fetch(`/data/${name}.json`, { headers: { Accept: "application/json" }, cache: "no-cache" });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`The server returned HTTP ${response.status}.`);
  if (response.headers.get("content-type")?.includes("text/html")) return null;
  const report = await response.json() as T & { kind?: string } | null;
  if (report?.kind !== name) throw new Error("The response did not contain the requested report.");
  return report;
}
