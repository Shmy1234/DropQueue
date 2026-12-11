export type Theme = "dark" | "light";

export const THEME_STORAGE_KEY = "dropqueue-theme";

export function parseTheme(value: string | null | undefined): Theme | null {
  if (value === "dark" || value === "light") return value;
  return null;
}

export function resolveInitialTheme(
  search: string,
  stored: string | null,
  prefersLight: boolean,
): Theme {
  const fromQuery = parseTheme(new URLSearchParams(search).get("theme"));
  if (fromQuery) return fromQuery;
  const fromStorage = parseTheme(stored);
  if (fromStorage) return fromStorage;
  return prefersLight ? "light" : "dark";
}

export function readInitialTheme(): Theme {
  if (typeof window === "undefined") return "dark";
  let stored: string | null = null;
  try {
    stored = window.localStorage.getItem(THEME_STORAGE_KEY);
  } catch {
    stored = null;
  }
  const prefersLight =
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: light)").matches;
  return resolveInitialTheme(window.location.search, stored, prefersLight);
}

export function nextTheme(theme: Theme): Theme {
  return theme === "dark" ? "light" : "dark";
}

export function themeToggleLabel(theme: Theme): string {
  return theme === "dark" ? "Switch to light theme" : "Switch to dark theme";
}

export function applyTheme(theme: Theme): void {
  if (typeof document !== "undefined") {
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme = theme;
  }
  if (typeof window !== "undefined") {
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      return;
    }
  }
}
