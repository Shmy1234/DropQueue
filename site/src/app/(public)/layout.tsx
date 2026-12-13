import Link from "next/link";
import { Nav } from "@/components/brand";
export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <>
      <Nav />
      <main className="wrap">{children}</main>
      <footer className="wrap nav">
        <span>DropQueue</span>
        <Link href="/privacy">Privacy</Link>
        <Link href="/terms">Terms</Link>
        <Link href="/ai">AI</Link>
      </footer>
    </>
  );
}
