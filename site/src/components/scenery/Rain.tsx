"use client";
import { useRef, useEffect } from "react";
const path = "M-20 330H430a48 48 0 0 0 0-96H166a48 48 0 0 1 0-96h430";
const drop = "M0 -42C-7 -25 -26 -8 -26 7a26 26 0 1 0 52 0C26 -8 7 -25 0 -42";
export default function Rain({ still = false }: { still?: boolean }) {
  const ref = useRef<SVGSVGElement>(null);
  useEffect(() => {
    const el = ref.current!;
    if (still) return;
    const media = matchMedia("(prefers-reduced-motion:reduce)");
    let visible = false;
    function scroll() {
      el.style.setProperty("--drift", Math.min(scrollY * 0.09, 46) + "px");
    }
    function update() {
      const active = visible && !media.matches && !document.hidden;
      el.classList.toggle("active", active);
      if (active) {
        scroll();
        window.addEventListener("scroll", scroll, { passive: true });
      } else window.removeEventListener("scroll", scroll);
    }
    const io = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      update();
    });
    io.observe(el);
    document.addEventListener("visibilitychange", update);
    media.addEventListener("change", update);
    return () => {
      io.disconnect();
      window.removeEventListener("scroll", scroll);
      document.removeEventListener("visibilitychange", update);
      media.removeEventListener("change", update);
    };
  }, [still]);
  return (
    <svg
      ref={ref}
      aria-hidden="true"
      className={"rain " + (still ? "still" : "")}
      viewBox="0 0 580 415"
    >
      <defs>
        <pattern id="dots" width="9" height="9" patternUnits="userSpaceOnUse">
          <circle cx="2" cy="2" r="1.4" fill="currentColor" />
        </pattern>
      </defs>
      <g className="sky">
        <circle cx="320" cy="205" r="191" fill="url(#dots)" opacity=".25" />
        {Array.from({ length: 32 }, (_, i) => (
          <path
            key={i}
            d={drop}
            transform={
              "translate(" +
              (27 + ((i * 89) % 535)) +
              " " +
              (12 + ((i * 67) % 295)) +
              ") scale(" +
              (i % 4 === 0 ? 0.35 : 0.15) +
              ")"
            }
            opacity={i % 3 === 0 ? 0.7 : 0.32}
            fill="var(--accent)"
          />
        ))}
      </g>
      <g transform="rotate(-12 290 210)" fill="none" strokeLinecap="round">
        {[72, 68, 2].map((w, i) => (
          <path
            key={w}
            d={path}
            stroke={["currentColor", "var(--paper)", "currentColor"][i]}
            strokeWidth={w}
            strokeDasharray={i === 2 ? "4 9" : undefined}
          />
        ))}
        <path
          className="line"
          d={path}
          stroke="var(--accent)"
          strokeWidth="47"
          strokeDasharray="0 61"
          pathLength="1403"
        />
      </g>
      <g transform="translate(368 130)">
        <path
          d={drop}
          transform="translate(7 9) scale(1.9)"
          fill="currentColor"
        />
        <path
          d={drop}
          transform="scale(1.9)"
          fill="var(--accent)"
          stroke="var(--paper)"
          strokeWidth="2"
        />
        <path
          d="M-26 6q-4 20 15 27"
          stroke="var(--paper)"
          strokeWidth="8"
          fill="none"
          strokeLinecap="round"
        />
      </g>
      <g transform="translate(88 194) scale(.95)">
        <path d={drop} fill="var(--ink)" />
      </g>
    </svg>
  );
}
