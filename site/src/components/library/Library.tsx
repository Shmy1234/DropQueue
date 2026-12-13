"use client";
import { useOptimistic, useState, useTransition } from "react";
import Link from "next/link";
import { Star, Folder, FileChartColumn, LayoutGrid, List } from "lucide-react";
import { catalog, canMove, route, type Entry } from "@/server/runs/model";
import { edit, duplicate } from "@/app/app/(shell)/actions";
const folder = (id: string | null) => "/app/library" + (id ? "/" + id : "");
export default function Library({
  entries,
  parent,
  guest,
}: {
  entries: Entry[];
  parent: string | null;
  guest: boolean;
}) {
  const [list, update] = useOptimistic(entries, (old, item: Entry) => [
    item,
    ...old.filter((x) => x.id !== item.id),
  ]);
  const [pending, start] = useTransition();
  const [grid, toggle] = useState(true),
    [filter, set] = useState("Folder"),
    [selected, pick] = useState(""),
    [issue, error] = useState("");
  const [undo, remember] = useState<Entry | null>(null);
  const folders = list.filter((x) => !x.run);
  const trail: Entry[] = [];
  let cursor = folders.find((x) => x.id === parent);
  while (cursor) {
    trail.unshift(cursor);
    const next = cursor.parent;
    cursor = folders.find((x) => x.id === next);
  }
  function change(
    action: Parameters<typeof edit>[0],
    item: Entry,
    reverse = false,
  ) {
    if (guest || pending) return;
    const before = list.find((x) => x.id === item.id);
    start(async () => {
      update(item);
      error("");
      try {
        await edit(action, item);
        remember(action === "move" && !reverse ? (before ?? null) : null);
      } catch {
        error("Could not save. Refresh the library and try again.");
      }
    });
  }
  function move(id: string, to: string | null) {
    const item = list.find((x) => x.id === id);
    if (item && item.parent !== to && canMove(id, to, list))
      change("move", { ...item, parent: to });
  }
  function target(id: string | null) {
    return {
      onDragOver: (e: React.DragEvent) => e.preventDefault(),
      onDrop: (e: React.DragEvent) => {
        e.preventDefault();
        move(e.dataTransfer.getData("text/plain"), id);
      },
    };
  }
  const shown = list.filter((x) =>
    filter === "Recent"
      ? x.run
      : filter === "Starred"
        ? x.star
        : x.parent === parent,
  );
  const choice = list.find((x) => x.id === selected);
  return (
    <>
      <h1>Library</h1>
      <nav className="tools" aria-label="Breadcrumb">
        <Link {...target(null)} href={folder(null)}>
          Library
        </Link>
        {trail.map((x) => (
          <Link {...target(x.id)} key={x.id} href={folder(x.id)}>
            {" "}
            / {x.name}
          </Link>
        ))}
      </nav>
      <div className="tools">
        {["Folder", "Recent", "Starred"].map((x) => (
          <button
            key={x}
            aria-pressed={filter === x}
            onClick={() => {
              set(x);
              pick("");
            }}
          >
            {x}
          </button>
        ))}
        <button
          aria-label="Grid"
          aria-pressed={grid}
          onClick={() => toggle(true)}
        >
          <LayoutGrid />
        </button>
        <button
          aria-label="List"
          aria-pressed={!grid}
          onClick={() => toggle(false)}
        >
          <List />
        </button>
      </div>
      {guest ? (
        <p>Read-only demo · Open a folder to duplicate a run.</p>
      ) : (
        <form
          className="tools"
          onSubmit={(e) => {
            e.preventDefault();
            const name = String(
              new FormData(e.currentTarget).get("folder"),
            ).trim();
            if (name) {
              set("Folder");
              change("create", {
                id: crypto.randomUUID(),
                run: null,
                name,
                parent,
                updated: "",
                star: false,
              });
              e.currentTarget.reset();
            }
          }}
        >
          <input
            required
            name="folder"
            aria-label="Folder name"
            maxLength={80}
            placeholder="Folder name"
          />
          <button disabled={pending}>New folder</button>
        </form>
      )}
      {issue && <p role="alert">{issue}</p>}
      {undo && (
        <button onClick={() => change("move", undo, true)}>Undo move</button>
      )}
      {choice && !guest && (
        <form
          key={choice.id}
          className="tools"
          onSubmit={(e) => {
            e.preventDefault();
            change("rename", {
              ...choice,
              name: String(new FormData(e.currentTarget).get("name")),
            });
          }}
        >
          <input
            required
            name="name"
            aria-label="Name"
            defaultValue={choice.name}
            maxLength={80}
          />
          <button disabled={pending}>Rename</button>
          <label>
            Move to
            <select
              value={choice.parent ?? ""}
              disabled={pending}
              onChange={(e) => move(choice.id, e.target.value || null)}
            >
              <option value="">Library</option>
              {folders
                .filter((x) => canMove(choice.id, x.id, list))
                .map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name}
                  </option>
                ))}
            </select>
          </label>
        </form>
      )}
      <div className={grid ? "gridView" : ""}>
        {shown.map((item) => {
          const run = catalog.find((x) => x.id === item.run);
          return (
            <section
              key={item.id}
              className="file"
              draggable={!guest}
              onDragStart={(e) => e.dataTransfer.setData("text/plain", item.id)}
              {...(!run ? target(item.id) : {})}
            >
              <Link href={run ? route(run) : folder(item.id)}>
                {run ? <FileChartColumn /> : <Folder />}
                {item.name}
              </Link>
              {guest ? (
                run && (
                  <form action={duplicate.bind(null, run.id)}>
                    <button>Duplicate to my workspace</button>
                  </form>
                )
              ) : (
                <div className="tools">
                  <button
                    aria-pressed={selected === item.id}
                    onClick={() => pick(item.id)}
                  >
                    Select
                  </button>
                  <button
                    disabled={pending}
                    aria-label={"Star " + item.name}
                    aria-pressed={item.star}
                    onClick={() =>
                      change("star", { ...item, star: !item.star })
                    }
                  >
                    <Star fill={item.star ? "currentColor" : "none"} />
                  </button>
                </div>
              )}
            </section>
          );
        })}
      </div>
      {!shown.length && (
        <p>
          No items here. <Link href="/app/drops">Explore drops</Link>
        </p>
      )}
    </>
  );
}
