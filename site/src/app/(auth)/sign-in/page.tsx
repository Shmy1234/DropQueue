import Access from "@/components/ui/Access";
import { providers } from "@/server/auth";
import { siteKey } from "@/server/ai/limits";
export default async function Page({
  searchParams,
}: {
  searchParams: Promise<{ copy?: string }>;
}) {
  return (
    <Access
      signup={false}
      providers={providers}
      siteKey={siteKey()}
      copy={(await searchParams).copy}
    />
  );
}
