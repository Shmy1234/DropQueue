import Ask from "@/components/ai/Ask";
import { required } from "@/server/auth";
import { siteKey } from "@/server/ai/limits";
export default async function Page() {
  return (
    <>
      <h1>Ask AI</h1>
      <p>
        Check a hold decision or compare win shares. Each answer links to its
        source.
      </p>
      <Ask siteKey={(await required()).id === "guest" ? siteKey() : ""} />
    </>
  );
}
