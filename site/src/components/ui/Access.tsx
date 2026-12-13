"use client";
import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { createAuthClient } from "better-auth/react";
import { Demo } from "../brand";
import Challenge from "./Challenge";
import { Primary } from "./controls";
import { clearDemo } from "@/app/app/(shell)/actions";
export default function Access({
  signup,
  providers,
  siteKey,
  copy,
}: {
  signup: boolean;
  providers: string[];
  siteKey: string;
  copy?: string;
}) {
  const [error, set] = useState(""),
    [busy, start] = useState(false),
    [attempt, retry] = useState(0);
  const router = useRouter();
  const title = signup ? "Create account" : "Sign in";
  const suffix = copy ? "?copy=" + encodeURIComponent(copy) : "";
  const target = "/app" + suffix;
  return (
    <section className="access">
      <h1>{title}</h1>
      <Demo />
      {providers.map((provider) => (
        <button
          key={provider}
          onClick={async () => {
            await clearDemo();
            await createAuthClient().signIn.social({
              provider,
              callbackURL: target,
            });
          }}
        >
          Continue with {provider === "github" ? "GitHub" : "Google"}
        </button>
      ))}
      <form
        className="stack"
        onSubmit={async (e) => {
          e.preventDefault();
          start(true);
          set("");
          const data = new FormData(e.currentTarget);
          try {
            const res = await fetch(
              "/api/auth/" + (signup ? "sign-up" : "sign-in") + "/email",
              {
                method: "POST",
                headers: {
                  "Content-Type": "application/json",
                  "x-turnstile": String(
                    data.get("cf-turnstile-response") || "",
                  ),
                },
                body: JSON.stringify(Object.fromEntries(data)),
              },
            );
            if (!res.ok)
              throw Error(
                (await res.json()).message ||
                  "Check your details and try again.",
              );
            await clearDemo();
            router.push(target);
            router.refresh();
          } catch (err) {
            set(err instanceof Error ? err.message : "Try again.");
            retry(attempt + 1);
            start(false);
          }
        }}
      >
        {signup && (
          <label>
            Name
            <input name="name" autoComplete="name" required maxLength={80} />
          </label>
        )}
        <label>
          Email
          <input name="email" type="email" required autoComplete="email" />
        </label>
        <label>
          Password
          <input
            name="password"
            type="password"
            required
            minLength={8}
            autoComplete={signup ? "new-password" : "current-password"}
          />
        </label>
        {signup && <Challenge key={attempt} siteKey={siteKey} />}
        {error && <p role="alert">{error}</p>}
        <Primary disabled={busy}>{busy ? "Working…" : title}</Primary>
      </form>
      <Link href={(signup ? "/sign-in" : "/sign-up") + suffix}>
        {signup ? "Already registered? Sign in" : "Create account"}
      </Link>
    </section>
  );
}
