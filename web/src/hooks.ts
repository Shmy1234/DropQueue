import { useEffect, useState } from "react";

export interface Polled<T> {
  data: T | null;
  error: Error | null;
  loading: boolean;
}

export function usePolling<T>(load: (() => Promise<T>) | null, key: string, intervalMs: number): Polled<T> & { retry: () => void } {
  const [state, setState] = useState<Polled<T>>({ data: null, error: null, loading: load !== null });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!load) {
      setState({ data: null, error: null, loading: false });
      return;
    }
    let live = true;
    setState((previous) => ({ ...previous, loading: previous.data === null }));
    const tick = async () => {
      try {
        const data = await load();
        if (live) setState({ data, error: null, loading: false });
      } catch (error) {
        if (live) setState((previous) => ({ data: previous.data, error: error as Error, loading: false }));
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), intervalMs);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [key, intervalMs, attempt]);

  return { ...state, retry: () => setAttempt((value) => value + 1) };
}

export function useNow(intervalMs: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), intervalMs);
    return () => clearInterval(timer);
  }, [intervalMs]);
  return now;
}
