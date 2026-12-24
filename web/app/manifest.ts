import type { MetadataRoute } from "next";

export default function manifest(): MetadataRoute.Manifest {
  return {
    id: "/",
    name: "Schenary",
    short_name: "Schenary",
    description: "Tugas dan jadwal pribadi",
    lang: "id",
    start_url: "/",
    scope: "/",
    display: "standalone",
    background_color: "#010911",
    theme_color: "#010911",
    icons: [
      { src: "/icons/192.png", sizes: "192x192", type: "image/png" },
      { src: "/icons/512.png", sizes: "512x512", type: "image/png" },
      { src: "/icons/maskable.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
    ],
  };
}
