import Library from "@/components/library/Library";
import { workspace } from "@/server/runs/workspace";
import { required } from "@/server/auth";
import { notFound } from "next/navigation";
export default async function Page({
  params,
}: {
  params: Promise<{ folderId?: string[] }>;
}) {
  const { id } = await required();
  const { entries } = await workspace(id);
  const folder = (await params).folderId;
  if (
    folder &&
    (folder.length !== 1 || !entries.some((x) => x.id === folder[0] && !x.run))
  )
    notFound();
  return (
    <Library
      key={folder?.[0] ?? "root"}
      parent={folder?.[0] ?? null}
      guest={id === "guest"}
      entries={entries}
    />
  );
}
