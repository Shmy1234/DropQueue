"use client";
import Script from "next/script";
import { useRef, useEffect, useState } from "react";
type Widget = {
  render: (node: HTMLElement, options: { sitekey: string }) => string;
  remove: (id: string) => void;
};
export default function Challenge({ siteKey }: { siteKey: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const [ready, set] = useState(false);
  useEffect(() => {
    if (ready && ref.current) {
      const widget = (window as Window & { turnstile?: Widget }).turnstile;
      const id = widget?.render(ref.current, { sitekey: siteKey });
      return () => {
        if (id) widget?.remove(id);
      };
    }
  }, [ready, siteKey]);
  return siteKey ? (
    <>
      <Script
        src="https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit"
        onReady={() => set(true)}
      />
      <div ref={ref} />
    </>
  ) : null;
}
