import type { MetadataRoute } from "next";
import { SITE_URL } from "@/lib/seo";

export default function sitemap(): MetadataRoute.Sitemap {
  const lastModified = new Date();
  const homeAlternates = {
    languages: {
      "zh-CN": `${SITE_URL}/`,
      en: `${SITE_URL}/en`,
    },
  };
  const downloadsAlternates = {
    languages: {
      "zh-CN": `${SITE_URL}/downloads`,
      en: `${SITE_URL}/en/downloads`,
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
      url: `${SITE_URL}/en`,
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
      url: `${SITE_URL}/en/downloads`,
      lastModified,
      changeFrequency: "weekly",
      priority: 0.9,
      alternates: downloadsAlternates,
    },
  ];
}
