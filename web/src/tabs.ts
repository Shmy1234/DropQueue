export type Tab = "live" | "results";

export const TABS: readonly { id: Tab; label: string }[] = [
  { id: "live", label: "Live drop" },
  { id: "results", label: "Harness results" },
];

export function resolveInitialTab(search: string): Tab {
  return new URLSearchParams(search).get("tab") === "results" ? "results" : "live";
}

export function readInitialTab(): Tab {
  if (typeof window === "undefined") return "live";
  return resolveInitialTab(window.location.search);
}

export function nextTabForKey(current: Tab, key: string): Tab | null {
  const index = TABS.findIndex((item) => item.id === current);
  if (index < 0) return null;
  if (key === "ArrowRight") return TABS[(index + 1) % TABS.length].id;
  if (key === "ArrowLeft") return TABS[(index - 1 + TABS.length) % TABS.length].id;
  if (key === "Home") return TABS[0].id;
  if (key === "End") return TABS[TABS.length - 1].id;
  return null;
}
