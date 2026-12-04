import type { Metadata } from "next";
import { DownloadsPage } from "@/components/DownloadsPage";

export const revalidate = 300;

export const metadata: Metadata = {
  title: "下载 Plinth · macOS / Linux / Windows 原生安装包",
  description:
    "下载 Plinth 最新正式版桌面安装包，支持 macOS（Apple Silicon / Intel）、Linux（AppImage / deb / rpm / Arch）与 Windows。",
  alternates: {
    canonical: "/zh/downloads",
    languages: {
      en: "/downloads",
      "zh-CN": "/zh/downloads",
      "x-default": "/downloads",
    },
  },
};

export default function ZhDownloadsPage() {
  return <DownloadsPage locale="zh-CN" />;
}
