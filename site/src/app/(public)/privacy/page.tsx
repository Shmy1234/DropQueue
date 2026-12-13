import { Demo } from "@/components/brand";
export default function Page() {
  return (
    <article>
      <h1>Privacy</h1>
      <p>
        We store your profile, sign-in sessions, linked providers and library in
        Postgres. Abuse limits use a keyed digest of your network address.
        Guests share a read-only workspace. We use essential session cookies and
        save your theme in this browser. There are no analytics. Sign out on
        shared devices.
      </p>
      <Demo />
    </article>
  );
}
