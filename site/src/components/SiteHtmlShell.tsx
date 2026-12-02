import { Inter, JetBrains_Mono } from "next/font/google";
import type { ReactNode } from "react";
import "@/app/globals.css";
import type { Locale } from "@/lib/content";
import { buildJsonLd } from "@/lib/seo";

const inter = Inter({
  subsets: ["latin"],
  variable: "--font-inter",
  display: "swap",
});

const jetbrainsMono = JetBrains_Mono({
  subsets: ["latin"],
  variable: "--font-jetbrains-mono",
  display: "swap",
});

export function SiteHtmlShell({
  locale,
  children,
}: {
  locale: Locale;
  children: ReactNode;
}) {
  const jsonLd = buildJsonLd(locale);

  return (
    <html lang={locale} className={`${inter.variable} ${jetbrainsMono.variable}`}>
      <body>
        <script
          type="application/ld+json"
          dangerouslySetInnerHTML={{ __html: JSON.stringify(jsonLd) }}
        />
        {children}
      </body>
    </html>
  );
}
