export function money(minor: number, currency: string): string {
  return new Intl.NumberFormat("en-US", { style: "currency", currency }).format(minor / 100);
}

export function clock(iso: string | null): string {
  if (!iso) return "none";
  return new Date(iso).toLocaleTimeString("en-US", { hour12: false });
}

export function secondsUntil(iso: string | null, now: number): number | null {
  if (!iso) return null;
  return Math.max(0, Math.round((new Date(iso).getTime() - now) / 1000));
}

export function percent(value: number): string {
  return `${(value * 100).toFixed(1)}%`;
}

export function signedPoints(delta: number): string {
  const points = delta * 100;
  if (Math.abs(points) < 0.05) return "0.0 pp";
  const sign = points > 0 ? "+" : "";
  return `${sign}${points.toFixed(1)} pp`;
}

export function hexToBytes(hex: string): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(new ArrayBuffer(hex.length / 2));
  for (let index = 0; index < bytes.length; index += 1) {
    bytes[index] = Number.parseInt(hex.slice(index * 2, index * 2 + 2), 16);
  }
  return bytes;
}

export async function commitmentOf(seedHex: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", hexToBytes(seedHex));
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export function tally<T>(items: T[], key: (item: T) => string): Record<string, number> {
  const counts: Record<string, number> = {};
  for (const item of items) counts[key(item)] = (counts[key(item)] ?? 0) + 1;
  return counts;
}
