import type { MetadataRoute } from "next";
import { SITE_URL } from "@/lib/seo";

export default function sitemap(): MetadataRoute.Sitemap {
  const lastModified = new Date();
  const homeAlternates = {
    languages: {
      en: `${SITE_URL}/`,
      "zh-CN": `${SITE_URL}/zh`,
    },
  };
  const downloadsAlternates = {
    languages: {
      en: `${SITE_URL}/downloads`,
      "zh-CN": `${SITE_URL}/zh/downloads`,
    },
  };

  return [
    {
      url: `${SITE_URL}/`,
      lastModified,
      changeFrequency: "weekly",
      priority: 1,
      alternates: homeAlternates,
    },
    {
      url: `${SITE_URL}/zh`,
      lastModified,
      changeFrequency: "weekly",
      priority: 1,
      alternates: homeAlternates,
    },
    {
      url: `${SITE_URL}/downloads`,
      lastModified,
      changeFrequency: "weekly",
      priority: 0.9,
      alternates: downloadsAlternates,
    },
    {
      url: `${SITE_URL}/zh/downloads`,
      lastModified,
      changeFrequency: "weekly",
      priority: 0.9,
      alternates: downloadsAlternates,
    },
  ];
}
