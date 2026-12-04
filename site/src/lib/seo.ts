import type { Metadata } from "next";
import { RELEASES_URL, REPO_URL, type Locale } from "@/lib/content";

export const SITE_URL = (
  process.env.NEXT_PUBLIC_SITE_URL || "https://plinth-six-smoky.vercel.app"
).replace(/\/$/, "");

export function buildMetadata(locale: Locale): Metadata {
  const isZh = locale === "zh-CN";
  const pathname = isZh ? "/zh" : "/";

  const title = isZh
    ? "Plinth — 本地优先的 Rust 原生 Markdown 写作应用"
    : "Plinth — Fast, Calm, Local-First Rust Markdown App";

  const description = isZh
    ? "Plinth 是基于 Rust 与自研 CPU 光栅化构建的本地优先 Markdown 写作应用：零 WebView，所见即所得实时排版与源码一键切换，原生支持 LaTeX、Mermaid、WikiLinks、中文标点挤压与本地参考资料预览。"
    : "Plinth is a fast, calm, local-first Markdown writing app built in Rust with a direct CPU rasterizer—zero WebView, live WYSIWYG and source modes, LaTeX, Mermaid, WikiLinks, CJK typography, and built-in document previews.";

  const keywords = isZh
    ? [
        "Plinth",
        "Markdown 编辑器",
        "Rust 原生写作工具",
        "本地优先 Markdown",
        "所见即所得 Markdown",
        "WikiLinks 双链笔记",
        "CPU 光栅化",
        "中文排版",
      ]
    : [
        "Plinth",
        "Markdown editor",
        "Rust Markdown app",
        "local-first writing app",
        "WYSIWYG Markdown",
        "WikiLinks",
        "CPU rasterizer",
        "CJK typography",
      ];

  const ogImageAlt = isZh
    ? "Plinth 本地优先 Markdown 写作应用纸页主页视图"
    : "Plinth local-first Markdown writing app paper-card library view";

  return {
    metadataBase: new URL(SITE_URL),
    title: {
      default: title,
      template: "%s · Plinth",
    },
    description,
    keywords,
    applicationName: "Plinth",
    authors: [{ name: "Loosand", url: REPO_URL }],
    creator: "Loosand",
    category: "productivity",
    alternates: {
      canonical: pathname,
      languages: {
        en: "/",
        "zh-CN": "/zh",
        "x-default": "/",
      },
    },
    openGraph: {
      type: "website",
      siteName: "Plinth",
      url: pathname,
      locale: isZh ? "zh_CN" : "en_US",
      alternateLocale: isZh ? ["en_US"] : ["zh_CN"],
      title,
      description,
      images: [
        {
          url: "/screenshots/home.webp",
          width: 2560,
          height: 1640,
          alt: ogImageAlt,
        },
      ],
    },
    twitter: {
      card: "summary_large_image",
      title,
      description,
      images: ["/screenshots/home.webp"],
    },
    robots: {
      index: true,
      follow: true,
      googleBot: {
        index: true,
        follow: true,
        "max-image-preview": "large",
        "max-snippet": -1,
      },
    },
  };
}

export function buildJsonLd(locale: Locale) {
  const isZh = locale === "zh-CN";
  const pageUrl = `${SITE_URL}${isZh ? "/zh" : "/"}`;

  return {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "SoftwareApplication",
        name: "Plinth",
        url: pageUrl,
        inLanguage: locale,
        applicationCategory: "ProductivityApplication",
        operatingSystem: "macOS, Linux, Windows",
        softwareRequirements: "macOS 11+, Linux x86_64, Windows 10+",
        license: "https://www.apache.org/licenses/LICENSE-2.0",
        codeRepository: REPO_URL,
        downloadUrl: RELEASES_URL,
        screenshot: `${SITE_URL}/screenshots/home.webp`,
        offers: {
          "@type": "Offer",
          price: "0",
          priceCurrency: "USD",
        },
        description: isZh
          ? "基于 Rust 与自研 CPU 光栅化的本地优先 Markdown 写作应用。"
          : "Fast, calm, local-first Markdown writing app built on a native Rust foundation.",
      },
      {
        "@type": "WebSite",
        name: "Plinth",
        url: pageUrl,
        inLanguage: locale,
      },
    ],
  };
}
