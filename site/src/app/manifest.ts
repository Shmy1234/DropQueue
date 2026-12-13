export default function manifest() {
  return {
    name: "DropQueue",
    short_name: "DropQueue",
    start_url: "/",
    display: "standalone" as const,
    background_color: "#f6efe6",
    theme_color: "#a64025",
    icons: [192, 512].map((n) => ({
      src: "/brand/" + n + ".png",
      sizes: n + "x" + n,
      type: "image/png",
    })),
  };
}
