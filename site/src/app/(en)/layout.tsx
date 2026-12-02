import type { ReactNode } from "react";
import { SiteHtmlShell } from "@/components/SiteHtmlShell";
import { buildMetadata } from "@/lib/seo";

export const metadata = buildMetadata("en");

export default function EnLayout({ children }: { children: ReactNode }) {
  return <SiteHtmlShell locale="en">{children}</SiteHtmlShell>;
}
