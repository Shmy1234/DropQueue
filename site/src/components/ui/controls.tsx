"use client";
import { useEffect } from "react";
import { Sun, Moon, ArrowRight } from "lucide-react";
import { motion, useReducedMotion } from "motion/react";
export function Boot() {
  useEffect(() => {
    if ("serviceWorker" in navigator && process.env.NODE_ENV === "production")
      navigator.serviceWorker.register("/sw.js").catch(() => {});
    const media = matchMedia("(prefers-color-scheme:dark)");
    const update = () => {
      if (!localStorage.theme)
        document.documentElement.dataset.theme = media.matches
          ? "dark"
          : "light";
    };
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, []);
  return null;
}
export function Theme() {
  return (
    <button
      className="theme"
      aria-label="Switch color theme"
      onClick={() => {
        const root = document.documentElement;
        root.dataset.theme = localStorage.theme =
          root.dataset.theme === "dark" ? "light" : "dark";
      }}
    >
      <Sun />
      <Moon />
    </button>
  );
}
export function Primary({
  children,
  disabled = false,
}: {
  children: React.ReactNode;
  disabled?: boolean;
}) {
  const reduce = useReducedMotion();
  return (
    <motion.button
      disabled={disabled}
      className="primary"
      whileHover={reduce ? { opacity: 0.85 } : { y: -2 }}
      whileTap={reduce ? { opacity: 0.7 } : { scale: 0.97 }}
      transition={{ type: "spring", duration: 0.17, bounce: 0.18 }}
    >
      {children}
      <ArrowRight size={19} />
    </motion.button>
  );
}
