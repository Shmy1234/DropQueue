"use client";
import { useState } from "react";
import Link from "next/link";
import { edit, duplicate } from "@/app/app/(shell)/actions";
import type { Run } from "@/server/runs/model";
export default function Save({ run, guest }: { run: Run; guest: boolean }) {
  const [state, set] = useState("");
  if (guest)
    return (
      <form action={duplicate.bind(null, run.id)}>
        <button>Duplicate to my workspace</button>
      </form>
    );
  return state === "Saved" ? (
    <Link href="/app/library">Saved · Open library</Link>
  ) : (
    <button
      disabled={state === "Saving…"}
      onClick={async () => {
        set("Saving…");
        try {
          await edit("create", {
            run: run.id,
            name: run.name,
            parent: null,
            id: crypto.randomUUID(),
            star: false,
            updated: "",
          });
          set("Saved");
        } catch {
          set("Retry save");
        }
      }}
    >
      {state || "Save to library"}
    </button>
  );
}
