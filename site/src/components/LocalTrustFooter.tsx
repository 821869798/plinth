"use client";

import {
  ArrowUpRightIcon,
  CheckIcon,
  CopyIcon,
  FileTextIcon,
  GlobeIcon,
  LaptopIcon,
  ShieldCheckIcon,
  TerminalIcon,
} from "lucide-react";
import Image from "next/image";
import Link from "next/link";
import { useState } from "react";
import { WINC_URLS, type Locale, type SiteContent } from "@/lib/content";

interface LocalTrustFooterProps {
  locale: Locale;
  content: SiteContent["trust"];
}

const PILLAR_ICONS = {
  local: FileTextIcon,
  oss: ShieldCheckIcon,
  native: LaptopIcon,
};

export function LocalTrustFooter({ locale, content }: LocalTrustFooterProps) {
  const [copied, setCopied] = useState(false);
  const wincUrl = WINC_URLS[locale];

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(content.cliCommand);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted environments.
    }
  };

  return (
    <>
      <section
        id="trust"
        className="mx-auto max-w-[1160px] border-t border-black/[0.06] px-5 py-20 sm:px-8 sm:py-24"
      >
        <h2 className="mb-12 text-[32px] font-semibold tracking-[-0.03em] text-[#111113] sm:text-[40px]">
          {content.title}
        </h2>

        <div className="grid grid-cols-1 gap-8 md:grid-cols-3">
          {content.pillars.map((pillar) => {
            const Icon = PILLAR_ICONS[pillar.id];
            return (
              <div key={pillar.id} className="text-left">
                <Icon className="mb-3 size-5 text-[#111113]" />
                <h3 className="text-[16px] font-semibold text-[#111113]">{pillar.title}</h3>
                <p className="mt-1.5 text-[13.5px] leading-[1.6] text-[#6E6E73]">
                  {pillar.id === "oss" ? (
                    <>
                      {content.wincAttribution.prefix}
                      <a
                        href={wincUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="inline-flex items-center gap-1 font-medium text-[#111113] underline decoration-black/25 underline-offset-2 transition-colors hover:decoration-[#111113]"
                      >
                        <Image
                          src="/winc-icon.svg"
                          alt="Winc"
                          width={15}
                          height={15}
                          className="size-[15px] rounded-[3.5px]"
                        />
                        <span>{content.wincAttribution.linkLabel}</span>
                      </a>
                      {content.wincAttribution.suffix}
                    </>
                  ) : (
                    pillar.description
                  )}
                </p>
              </div>
            );
          })}
        </div>

        {/* Minimal CLI + Download Bar */}
        <div className="mt-12 flex flex-col items-center justify-between gap-4 rounded-2xl border border-black/[0.08] bg-[#F5F5F7] px-5 py-4 sm:flex-row">
          <div className="flex items-center gap-2 font-mono text-[12.5px] text-[#111113]">
            <TerminalIcon className="size-3.5 shrink-0 text-[#6E6E73]" />
            <span>{content.cliCommand}</span>
            <button
              type="button"
              onClick={handleCopy}
              className="ml-1 inline-flex cursor-pointer items-center gap-1 rounded-md bg-white px-2 py-1 text-[11px] font-medium text-[#111113] shadow-2xs hover:bg-black/[0.04]"
            >
              {copied ? <CheckIcon className="size-3" /> : <CopyIcon className="size-3" />}
              <span>{copied ? content.copiedLabel : content.copyLabel}</span>
            </button>
          </div>

          <Link
            href={locale === "zh-CN" ? "/zh/downloads" : "/downloads"}
            className="inline-flex h-9 items-center gap-1.5 rounded-full bg-[#111113] px-5 text-[13px] font-medium text-white transition-colors hover:bg-[#27272A]"
          >
            <span>{content.downloadLabel}</span>
            <ArrowUpRightIcon className="size-3.5" />
          </Link>
        </div>
      </section>

      {/* Single-Row Minimal Footer */}
      <footer className="border-t border-black/[0.06] bg-[#FAFAFB]">
        <div className="mx-auto flex max-w-[1160px] flex-wrap items-center justify-between gap-4 px-5 py-7 text-[12.5px] text-[#6E6E73] sm:px-8">
          <div className="flex flex-wrap items-center gap-2.5">
            <Image src="/icon.svg" alt="Plinth" width={18} height={18} className="size-[18px] rounded-[4px]" />
            <span className="font-medium text-[#111113]">Plinth</span>
            <span>·</span>
            <span>{content.footer.copyright}</span>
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
              <span>{content.footer.basedOnLabel}</span>
            </a>
          </div>

          <div className="flex flex-wrap items-center gap-5">
            {content.footer.links.map((link) => (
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
              href={locale === "zh-CN" ? "/" : "/zh"}
              hrefLang={locale === "zh-CN" ? "en" : "zh-CN"}
              className="inline-flex items-center gap-1 text-[#111113] hover:opacity-75"
            >
              <GlobeIcon className="size-3.5" />
              <span>{locale === "zh-CN" ? "English" : "简体中文"}</span>
            </Link>
          </div>
        </div>
      </footer>
    </>
  );
}
