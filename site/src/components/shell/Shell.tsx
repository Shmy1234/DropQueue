"use client";
import { useRef, useState, useEffect } from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import {
  LayoutDashboard,
  Folder,
  Ticket,
  ListOrdered,
  ChartBar,
  BookOpen,
  MessageCircle,
  Settings,
  PanelLeft,
  Search,
  X,
} from "lucide-react";
import { features } from "@/server/runs/model";
import { Brand } from "../brand";
import Ask from "../ai/Ask";
import CountUp from "../motion/CountUp";
import { Theme } from "../ui/controls";
import { leave } from "@/app/app/(shell)/actions";
const links = [
  ["", "Dashboard"],
  ["library", "Library"],
  ...Object.entries(features),
  ["ask", "Ask AI"],
  ["settings", "Settings"],
];
const icons = [
  LayoutDashboard,
  Folder,
  Ticket,
  ListOrdered,
  ChartBar,
  BookOpen,
  MessageCircle,
  Settings,
];
export default function Shell({
  children,
  name,
  left,
  limit,
  siteKey,
}: {
  children: React.ReactNode;
  name: string;
  left: number;
  limit: number;
  siteKey: string;
}) {
  const path = usePathname();
  const [small, collapse] = useState(false),
    [query, search] = useState("");
  const ask = useRef<HTMLDialogElement>(null),
    palette = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (!(e.ctrlKey || e.metaKey)) return;
      const ref =
        e.key.toLowerCase() === "k"
          ? palette
          : e.key.toLowerCase() === "j"
            ? ask
            : null;
      if (ref) {
        e.preventDefault();
        ref.current?.showModal();
      }
    }
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, []);
  function nav(filter = "") {
    return links.map(([slug, label], i) => {
      const Icon = icons[i],
        href = "/app" + (slug ? "/" + slug : "");
      return label.toLowerCase().includes(filter.toLowerCase()) ? (
        <Link
          key={href}
          href={href}
          aria-label={label}
          title={label}
          aria-current={
            path === href || (slug && path.startsWith(href + "/"))
              ? "page"
              : undefined
          }
          onClick={() => palette.current?.close()}
        >
          <Icon size={19} />
          <span>{label}</span>
        </Link>
      ) : null;
    });
  }
  return (
    <div className={"shell " + (small ? "compact" : "")}>
      <header className="nav">
        <button aria-label="Toggle sidebar" onClick={() => collapse(!small)}>
          <PanelLeft />
        </button>
        <Brand />
        <button
          aria-label="Search pages (Ctrl+K)"
          onClick={() => palette.current?.showModal()}
        >
          <Search />
        </button>
        <Theme />
        <button onClick={() => ask.current?.showModal()}>
          Ask <kbd>Ctrl J</kbd>
        </button>
      </header>
      <aside>
        <nav>{nav()}</nav>
        <div>
          <b>{name}</b>
          <p>
            {left} of {limit} questions left
          </p>
          <form action={leave}>
            <button>Sign out</button>
          </form>
        </div>
      </aside>
      <main key={path} className="workspace">
        {children}
      </main>
      <CountUp />
      <dialog ref={palette} aria-label="Find a page">
        <div className="row">
          <input
            aria-label="Search pages"
            placeholder="Find a page"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
          <button
            aria-label="Close search"
            onClick={() => palette.current?.close()}
          >
            <X />
          </button>
        </div>
        <nav>{nav(query)}</nav>
      </dialog>
      <dialog
        ref={ask}
        className="drawer"
        aria-label="Ask AI"
        onClick={(e) => {
          if ((e.target as HTMLElement).closest("a")) ask.current?.close();
        }}
      >
        <div className="row">
          <h2>Ask AI</h2>
          <button aria-label="Close panel" onClick={() => ask.current?.close()}>
            <X />
          </button>
        </div>
        <Ask key={path} initial={path.split("/")[3]} siteKey={siteKey} />
      </dialog>
    </div>
  );
}
