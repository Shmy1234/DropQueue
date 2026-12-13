import local from "next/font/local";
import "@/theme/tokens.css";
import { Boot } from "@/components/ui/controls";
const display = local({
  src: "../../node_modules/@fontsource-variable/fraunces/files/fraunces-latin-wght-normal.woff2",
  variable: "--display",
});
const body = local({
  src: "../../node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2",
  variable: "--body",
});
const mono = local({
  src: "../../node_modules/@fontsource-variable/jetbrains-mono/files/jetbrains-mono-latin-wght-normal.woff2",
  variable: "--mono",
  preload: false,
});
export const metadata = {
  metadataBase: new URL(process.env.BETTER_AUTH_URL || "http://localhost:3000"),
  title: "DropQueue | Fair admission, one ticket at a time",
  description:
    "Replay a limited drop and see how latency changes who gets a hold.",
  icons: {
    icon: ["/brand/16.png", "/brand/32.png", "/brand/mark.svg"],
    apple: "/brand/180.png",
  },
  openGraph: { images: ["/brand/share.png"] },
};
export default function Root({ children }: { children: React.ReactNode }) {
  return (
    <html
      lang="en"
      suppressHydrationWarning
      className={[display.variable, body.variable, mono.variable].join(" ")}
    >
      <body>
        <script
          dangerouslySetInnerHTML={{
            __html:
              "try{document.documentElement.dataset.theme=localStorage.theme||(matchMedia('(prefers-color-scheme:dark)').matches?'dark':'light')}catch{}",
          }}
        />
        <Boot />
        {children}
      </body>
    </html>
  );
}
