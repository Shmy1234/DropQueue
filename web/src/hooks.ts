import { useEffect, useState } from "react";

export interface Polled<T> {
  data: T | null;
  error: Error | null;
  loading: boolean;
  receivedAt: string | null;
}

export function usePolling<T>(load: (() => Promise<T>) | null, key: string, intervalMs: number): Polled<T> & { retry: () => void } {
  const initial = { key, data: null, error: null, loading: load !== null, receivedAt: null };
  const [state, setState] = useState<Polled<T> & { key: string }>(initial);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!load) {
      setState(initial);
      return;
    }
    let live = true;
    let inFlight = false;
    setState((previous) => previous.key === key ? { ...previous, loading: previous.data === null } : initial);
    const tick = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const data = await load();
        if (live) setState({ key, data, error: null, loading: false, receivedAt: new Date().toISOString() });
      } catch (error) {
        if (live) {
          setState((previous) =>
            previous.key === key
              ? { ...previous, error: error as Error, loading: false }
              : { key, data: null, error: error as Error, loading: false, receivedAt: null },
          );
        }
      } finally {
        inFlight = false;
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), intervalMs);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [key, intervalMs, attempt]);

  return { ...(state.key === key ? state : initial), retry: () => setAttempt((value) => value + 1) };
}

export function useNow(intervalMs: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), intervalMs);
    return () => clearInterval(timer);
  }, [intervalMs]);
  return now;
}
