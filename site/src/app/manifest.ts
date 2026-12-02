import type { MetadataRoute } from "next";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Plinth",
    short_name: "Plinth",
    description:
      "Local-first Markdown writing app built on a native Rust foundation with real folders and CPU rasterization.",
    start_url: "/",
    display: "standalone",
    background_color: "#ffffff",
    theme_color: "#111113",
    icons: [
      {
        src: "/icon.svg",
        sizes: "any",
        type: "image/svg+xml",
      },
    ],
  };
}
