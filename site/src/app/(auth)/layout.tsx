import Rain from "@/components/scenery/Rain";
import { Nav } from "@/components/brand";
export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <>
      <Nav />
      <main className="wrap split">
        {children}
        <Rain still />
      </main>
    </>
  );
}
