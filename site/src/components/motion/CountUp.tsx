"use client";
import { useEffect } from "react";
import { usePathname } from "next/navigation";
export default function CountUp() {
  const path = usePathname();
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion:reduce)").matches) return;
    const frames: number[] = [];
    document.querySelectorAll<HTMLElement>(".stats b").forEach((el) => {
      const text = el.textContent ?? "";
      if (!/^\d{1,6}$/.test(text)) return;
      const target = Number(text),
        start = performance.now();
      function step(now: number) {
        const t = Math.min((now - start) / 900, 1);
        el.textContent = String(Math.round(target * (1 - (1 - t) ** 3)));
        if (t < 1) frames.push(requestAnimationFrame(step));
      }
      el.style.minWidth = el.offsetWidth + "px";
      frames.push(requestAnimationFrame(step));
    });
    return () => frames.forEach(cancelAnimationFrame);
  }, [path]);
  return null;
}
