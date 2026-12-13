"use client";
export default function Problem({ reset }: { reset: () => void }) {
  return (
    <section>
      <h1>Workspace unavailable</h1>
      <button onClick={reset}>Try again</button>
    </section>
  );
}
