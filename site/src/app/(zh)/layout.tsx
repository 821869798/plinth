import type { ReactNode } from "react";
import { SiteHtmlShell } from "@/components/SiteHtmlShell";
import { buildMetadata } from "@/lib/seo";

export const metadata = buildMetadata("zh-CN");

export default function ZhLayout({ children }: { children: ReactNode }) {
  return <SiteHtmlShell locale="zh-CN">{children}</SiteHtmlShell>;
}
