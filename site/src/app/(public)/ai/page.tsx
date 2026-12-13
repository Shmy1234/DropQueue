import { Demo } from "@/components/brand";
export default function Page() {
  return (
    <article>
      <h1>Ask AI</h1>
      <p>
        The copilot receives your question and a selected simulated run,
        including buyer references and ledger rows. With an API key configured,
        OpenAI processes this data. We request no response storage. Avoid
        personal details. Check answers against linked results. Each account
        gets 20 questions daily. Guests share a daily allowance. When AI is
        offline, the recorded result is available instead.
      </p>
      <Demo />
    </article>
  );
}
