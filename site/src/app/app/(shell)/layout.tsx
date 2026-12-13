import Shell from "@/components/shell/Shell";
import { required } from "@/server/auth";
import { cap, used, siteKey } from "@/server/ai/limits";
export default async function Layout({
  children,
}: {
  children: React.ReactNode;
}) {
  const user = await required();
  return (
    <Shell
      name={user.name}
      left={Math.max(0, cap(user.id) - (await used(user.id)))}
      limit={cap(user.id)}
      siteKey={user.id === "guest" ? siteKey() : ""}
    >
      {children}
    </Shell>
  );
}
