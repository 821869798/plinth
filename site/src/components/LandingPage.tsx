import { ArrowUpRightIcon } from "lucide-react";
import Image from "next/image";
import Link from "next/link";
import { FocusAndPerfSection } from "@/components/FocusAndPerfSection";
import { HeroPlinthSimulator } from "@/components/HeroPlinthSimulator";
import { LocalTrustFooter } from "@/components/LocalTrustFooter";
import { Navbar } from "@/components/Navbar";
import { RealShowcaseSection } from "@/components/RealShowcaseSection";
import { CPUI_URL, REPO_URL, SITE_CONTENT, WINC_URLS, type Locale } from "@/lib/content";

export function LandingPage({ locale }: { locale: Locale }) {
  const content = SITE_CONTENT[locale];
  const downloadsHref = locale === "zh-CN" ? "/downloads" : "/en/downloads";

  return (
    <div className="min-h-dvh overflow-x-clip bg-white text-[#111113]">
      <Navbar locale={locale} content={content.nav} />

      <main>
        {/* 1. Hero + Interactive Plinth Desktop Simulator */}
        <section className="mx-auto max-w-[1160px] px-5 pt-12 pb-20 sm:px-8 sm:pt-16 sm:pb-24">
          <div className="mb-10 flex flex-col justify-between gap-6 md:flex-row md:items-end">
            <div>
              <div className="mb-5 flex items-center gap-3">
                <Image
                  src="/icon.svg"
                  alt="Plinth"
                  width={56}
                  height={56}
                  priority
                  className="size-12 rounded-[13px] border border-black/[0.08] shadow-[0_2px_10px_rgba(0,0,0,0.06)] sm:size-14 sm:rounded-[15px]"
                />
                <div className="flex flex-col">
                  <span className="text-[15px] font-semibold tracking-[-0.015em] text-[#111113]">
                    Plinth
                  </span>
                  <span className="text-[12px] text-[#8E8E93]">
                    {content.hero.eyebrow}
                  </span>
                </div>
              </div>
              <h1 className="whitespace-pre-line text-[40px] font-semibold leading-[1.06] tracking-[-0.035em] text-[#111113] sm:text-[56px]">
                {content.hero.title}
              </h1>
              <p className="mt-4 max-w-[460px] text-[16px] leading-[1.6] text-[#6E6E73]">
                {content.hero.subtitle}
              </p>
              <p className="mt-3 flex flex-wrap items-center gap-1.5 text-[12.5px] text-[#8E8E93]">
                <span>{content.hero.originNote.prefix}</span>
                <a
                  href={WINC_URLS[locale]}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 font-medium text-[#111113] underline decoration-black/20 underline-offset-3 transition-colors hover:decoration-[#111113]"
                >
                  <Image
                    src="/winc-icon.svg"
                    alt="Winc"
                    width={14}
                    height={14}
                    className="size-3.5 rounded-[3px]"
                  />
                  <span>{content.hero.originNote.wincLabel}</span>
                </a>
                <span>{content.hero.originNote.middle}</span>
                <a
                  href={CPUI_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="font-mono font-medium text-[#111113] underline decoration-black/20 underline-offset-3 transition-colors hover:decoration-[#111113]"
                >
                  {content.hero.originNote.cpuiLabel}
                </a>
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-3 md:pb-1">
              <Link
                href={downloadsHref}
                className="inline-flex h-10 items-center gap-1.5 rounded-full bg-[#111113] px-5 text-[13.5px] font-medium text-white transition-colors hover:bg-[#27272A]"
              >
                <span>{content.hero.primaryCta}</span>
                <ArrowUpRightIcon className="size-3.5" />
              </Link>
              <a
                href={REPO_URL}
                target="_blank"
                rel="noreferrer"
                className="inline-flex h-10 items-center gap-1.5 rounded-full border border-black/[0.1] bg-white px-5 text-[13.5px] font-medium text-[#111113] transition-colors hover:bg-[#F5F5F7]"
              >
                <span>{content.hero.secondaryCta}</span>
                <ArrowUpRightIcon className="size-3.5" />
              </a>
            </div>
          </div>

          <HeroPlinthSimulator locale={locale} ui={content.simulatorUi} />

          <p className="mt-3 text-center text-[12px] text-[#8E8E93]">
            {content.hero.simulatorHint}
          </p>
        </section>

        {/* 2. Real 2x Retina App Captures */}
        <RealShowcaseSection content={content.realShowcase} />

        {/* 3. Native Rust Performance Comparison + Focused Writing */}
        <FocusAndPerfSection locale={locale} content={content.advantages} />

        {/* 4. Local, Open & Native + Minimal Footer */}
        <LocalTrustFooter locale={locale} content={content.trust} />
      </main>
    </div>
  );
}
