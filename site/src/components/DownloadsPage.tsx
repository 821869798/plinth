import { GlobeIcon } from "lucide-react";
import Image from "next/image";
import Link from "next/link";
import { DownloadsClient } from "@/components/DownloadsClient";
import { Navbar } from "@/components/Navbar";
import { SITE_CONTENT, WINC_URLS, type Locale } from "@/lib/content";
import { getChangelog, getLatestRelease } from "@/lib/releases";

export async function DownloadsPage({ locale }: { locale: Locale }) {
  const content = SITE_CONTENT[locale];
  const release = await getLatestRelease();
  const changelog = getChangelog(locale, release.version);
  const wincUrl = WINC_URLS[locale];

  return (
    <div className="min-h-dvh overflow-x-clip bg-white text-[#111113]">
      <Navbar locale={locale} content={content.nav} currentPath="downloads" />

      <DownloadsClient locale={locale} release={release} changelog={changelog} />

      <footer className="border-t border-black/[0.06] bg-[#FAFAFB]">
        <div className="mx-auto flex max-w-[1160px] flex-wrap items-center justify-between gap-4 px-5 py-7 text-[12.5px] text-[#6E6E73] sm:px-8">
          <div className="flex flex-wrap items-center gap-2.5">
            <Image src="/icon.svg" alt="Plinth" width={18} height={18} className="size-[18px] rounded-[4px]" />
            <span className="font-medium text-[#111113]">Plinth</span>
            <span>·</span>
            <span>{content.trust.footer.copyright}</span>
            <span>·</span>
            <a
              href={wincUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 transition-colors hover:text-[#111113]"
            >
              <Image
                src="/winc-icon.svg"
                alt="Winc"
                width={15}
                height={15}
                className="size-[15px] rounded-[3.5px]"
              />
              <span>{content.trust.footer.basedOnLabel}</span>
            </a>
          </div>

          <div className="flex flex-wrap items-center gap-5">
            {content.trust.footer.links.map((link) => (
              <a
                key={link.label}
                href={link.href}
                target="_blank"
                rel="noreferrer"
                className="transition-colors hover:text-[#111113]"
              >
                {link.label}
              </a>
            ))}
            <Link
              href={locale === "zh-CN" ? "/downloads" : "/zh/downloads"}
              hrefLang={locale === "zh-CN" ? "en" : "zh-CN"}
              className="inline-flex items-center gap-1 text-[#111113] hover:opacity-75"
            >
              <GlobeIcon className="size-3.5" />
              <span>{locale === "zh-CN" ? "English" : "简体中文"}</span>
            </Link>
          </div>
        </div>
      </footer>
    </div>
  );
}
