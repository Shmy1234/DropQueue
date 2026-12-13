import Link from "next/link";
import Image from "next/image";
import { Theme, Primary } from "../ui/controls";
export function Brand() {
  return (
    <Link href="/" className="brand">
      <Image alt="" src="/brand/mark.svg" width={37} height={40} />
      DropQueue
    </Link>
  );
}
export function Nav() {
  return (
    <header className="nav wrap">
      <Brand />
      <Theme />
      <Link href="/sign-in">Sign in</Link>
    </header>
  );
}
export function Demo({ id }: { id?: string }) {
  return (
    <form method="post" action={"/api/demo" + (id ? "?run=" + id : "")}>
      <Primary>{id ? "Open in demo" : "Try the demo"}</Primary>
    </form>
  );
}
