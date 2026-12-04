import type { Metadata } from "next";
import { DownloadsPage } from "@/components/DownloadsPage";

export const revalidate = 300;

export const metadata: Metadata = {
  title: "Download Plinth · Native Installers for macOS, Linux & Windows",
  description:
    "Download the latest Plinth desktop installer for macOS (Apple Silicon & Intel), Linux (AppImage, deb, rpm, Arch), and Windows.",
  alternates: {
    canonical: "/downloads",
    languages: {
      en: "/downloads",
      "zh-CN": "/zh/downloads",
      "x-default": "/downloads",
    },
  },
};

export default function EnDownloadsPage() {
  return <DownloadsPage locale="en" />;
}
