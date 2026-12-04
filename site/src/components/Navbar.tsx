import { GlobeIcon } from "lucide-react";
import Image from "next/image";
import Link from "next/link";
import { REPO_URL, type Locale, type SiteContent } from "@/lib/content";

interface NavbarProps {
  locale: Locale;
  content: SiteContent["nav"];
  currentPath?: "home" | "downloads";
}

export function Navbar({ locale, content, currentPath = "home" }: NavbarProps) {
  const isDownloads = currentPath === "downloads";
  const homeHref = locale === "zh-CN" ? "/zh" : "/";
  const downloadsHref = locale === "zh-CN" ? "/zh/downloads" : "/downloads";
  const switchHref = isDownloads
    ? locale === "zh-CN"
      ? "/downloads"
      : "/zh/downloads"
    : locale === "zh-CN"
      ? "/"
      : "/zh";
  const switchHrefLang = locale === "zh-CN" ? "en" : "zh-CN";

  return (
    <header className="sticky top-0 z-40 border-b border-black/[0.06] bg-white/85 backdrop-blur-md">
      <div className="relative mx-auto flex h-14 max-w-[1200px] items-center justify-between gap-4 px-5 sm:px-8">
        <Link
          href={homeHref}
          className="flex items-center gap-2.5 text-[#111113] transition-opacity hover:opacity-80"
        >
          <Image
            src="/icon.svg"
            alt="Plinth"
            width={26}
            height={26}
            className="size-[26px] rounded-[6px]"
          />
          <span className="text-[16px] font-semibold tracking-[-0.02em]">Plinth</span>
        </Link>

        <nav
          className="hidden items-center gap-7 md:absolute md:left-1/2 md:flex md:-translate-x-1/2"
          aria-label="Primary"
        >
          {content.links.map((link) => (
            <Link
              key={link.href}
              href={isDownloads ? `${homeHref}${link.href}` : link.href}
              className="text-[13.5px] font-medium text-[#6E6E73] transition-colors hover:text-[#111113]"
            >
              {link.label}
            </Link>
          ))}
        </nav>

        <div className="flex items-center gap-2">
          <Link
            href={switchHref}
            hrefLang={switchHrefLang}
            className="inline-flex h-8 items-center gap-1.5 rounded-full border border-black/[0.08] bg-[#F5F5F7] px-3 text-[12.5px] font-medium text-[#111113] transition-colors hover:bg-[#EBEBEF]"
            aria-label={locale === "zh-CN" ? "Switch to English" : "切换为简体中文"}
          >
            <GlobeIcon className="size-3.5 text-[#6E6E73]" />
            <span>{content.langSwitchLabel}</span>
          </Link>

          <a
            href={REPO_URL}
            target="_blank"
            rel="noreferrer"
            aria-label="GitHub"
            title="GitHub"
            className="inline-flex size-8 items-center justify-center rounded-full text-[#6E6E73] transition-colors hover:bg-[#F5F5F7] hover:text-[#111113]"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true" className="size-[18px] fill-current">
              <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12" />
            </svg>
          </a>

          <Link
            href={downloadsHref}
            className="inline-flex h-8 items-center rounded-full bg-[#111113] px-3.5 text-[12.5px] font-medium text-white transition-colors hover:bg-[#27272A]"
          >
            {content.ctaLabel}
          </Link>
        </div>
      </div>
    </header>
  );
}
