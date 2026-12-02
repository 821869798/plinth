"use client";

import { ArrowUpRightIcon } from "lucide-react";
import Image from "next/image";
import { CPUI_URL, WINC_URLS, type Locale, type SiteContent } from "@/lib/content";

interface FocusAndPerfSectionProps {
  locale: Locale;
  content: SiteContent["advantages"];
}

export function FocusAndPerfSection({ locale, content }: FocusAndPerfSectionProps) {
  const wincUrl = WINC_URLS[locale];
  return (
    <section
      id="focus"
      className="mx-auto max-w-[1160px] border-t border-black/[0.06] px-5 py-20 sm:px-8 sm:py-24"
    >
      <div className="mb-10 flex flex-col justify-between gap-3 md:flex-row md:items-end">
        <h2 className="text-[32px] font-semibold tracking-[-0.03em] text-[#111113] sm:text-[40px]">
          {content.title}
        </h2>
        <p className="text-[15px] text-[#6E6E73]">{content.subtitle}</p>
      </div>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        {/* Left: Visual Performance & Architecture Comparison */}
        <div className="flex flex-col justify-between rounded-[24px] border border-black/[0.06] bg-[#F5F5F7] p-6 sm:p-8">
          <div>
            <div className="mb-4 flex items-center justify-between gap-2">
              <span className="text-[12px] font-semibold uppercase tracking-[0.06em] text-[#6E6E73]">
                {content.perfCardTitle}
              </span>
              <span className="rounded-full bg-white px-2.5 py-0.5 font-mono text-[11px] font-semibold text-[#4183C4] shadow-2xs">
                {content.perfHeadline}
              </span>
            </div>

            {/* Comparative Horizontal Bar Charts */}
            <div className="space-y-4 rounded-2xl border border-black/[0.06] bg-white p-4 sm:p-5">
              {content.perfBars.map((bar) => (
                <div key={bar.label} className="space-y-1.5">
                  <div className="flex items-center justify-between gap-2 text-[12.5px]">
                    <span className="font-medium text-[#111113]">{bar.label}</span>
                    <span className="font-num shrink-0 whitespace-nowrap font-mono text-[11.5px]">
                      <span className="font-semibold text-[#4183C4]">{bar.plinthValue}</span>
                      <span className="mx-1.5 text-[#C7C7CC]">vs</span>
                      <span className="text-[#8E8E93]">{bar.otherValue}</span>
                    </span>
                  </div>

                  <div className="space-y-1">
                    <div className="h-2 w-full overflow-hidden rounded-full bg-[#F2F3F5]">
                      <div
                        className="h-full rounded-full bg-[#4183C4]"
                        style={{ width: `${bar.plinthPct}%` }}
                      />
                    </div>
                    <div className="h-2 w-full overflow-hidden rounded-full bg-[#F2F3F5]">
                      <div
                        className="h-full rounded-full bg-[#D1D5DB]"
                        style={{ width: `${bar.otherPct}%` }}
                      />
                    </div>
                  </div>
                </div>
              ))}

              <div className="flex flex-wrap items-center justify-end gap-4 border-t border-black/[0.06] pt-3 text-[11px] text-[#6E6E73]">
                <span className="flex items-center gap-1.5">
                  <span className="size-2 rounded-sm bg-[#4183C4]" />
                  {content.plinthLegend}
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="size-2 rounded-sm bg-[#D1D5DB]" />
                  {content.otherLegend}
                </span>
              </div>
            </div>

            {/* Runtime Stack Comparison Strip */}
            <div className="mt-3 space-y-2 rounded-2xl border border-black/[0.06] bg-white p-3.5 text-[10.5px] sm:p-4">
              <div className="flex flex-nowrap items-center gap-1 overflow-x-auto">
                <span className="w-13 shrink-0 font-semibold text-[#4183C4]">
                  {content.stackComparison.plinthLabel}
                </span>
                {content.stackComparison.plinthChain.map((step, i) => (
                  <span key={step} className="flex shrink-0 items-center gap-1">
                    <span className="whitespace-nowrap rounded bg-[#EFF6FF] px-1.5 py-0.5 font-mono text-[#1D4ED8]">
                      {step}
                    </span>
                    {i < content.stackComparison.plinthChain.length - 1 && (
                      <span className="text-[#A0A4AC]">→</span>
                    )}
                  </span>
                ))}
              </div>
              <div className="flex flex-nowrap items-center gap-1 overflow-x-auto">
                <span className="w-13 shrink-0 font-medium text-[#8E8E93]">
                  {content.stackComparison.otherLabel}
                </span>
                {content.stackComparison.otherChain.map((step, i) => (
                  <span key={step} className="flex shrink-0 items-center gap-1">
                    <span className="whitespace-nowrap rounded bg-[#F2F3F5] px-1.5 py-0.5 font-mono text-[#737373]">
                      {step}
                    </span>
                    {i < content.stackComparison.otherChain.length - 1 && (
                      <span className="text-[#C7C7CC]">→</span>
                    )}
                  </span>
                ))}
              </div>
            </div>

            {/* Compact CPUI Architecture Note */}
            <div className="mt-3 rounded-2xl border border-black/[0.06] bg-white p-3.5 sm:p-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className="rounded bg-[#EFF6FF] px-1.5 py-0.5 font-mono text-[10.5px] font-semibold text-[#1D4ED8]">
                    {content.cpuiNote.badge}
                  </span>
                  <span className="text-[12.5px] font-semibold text-[#111113]">
                    {content.cpuiNote.title}
                  </span>
                </div>
                <a
                  href={CPUI_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-0.5 font-mono text-[11px] text-[#6E6E73] transition-colors hover:text-[#111113]"
                >
                  <span>{content.cpuiNote.linkLabel}</span>
                  <ArrowUpRightIcon className="size-3" />
                </a>
              </div>
              <p className="mt-1.5 text-[12px] leading-[1.6] text-[#6E6E73]">
                {content.cpuiNote.prefix}
                <a
                  href={wincUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 font-medium text-[#111113] underline decoration-black/25 underline-offset-2 transition-colors hover:decoration-[#111113]"
                >
                  <Image
                    src="/winc-icon.svg"
                    alt="Winc"
                    width={14}
                    height={14}
                    className="size-3.5 rounded-[3px]"
                  />
                  <span>{content.cpuiNote.wincLabel}</span>
                </a>
                {content.cpuiNote.middle}
                <a
                  href={CPUI_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="font-mono font-medium text-[#111113] underline decoration-black/25 underline-offset-2 transition-colors hover:decoration-[#111113]"
                >
                  {content.cpuiNote.cpuiLabel}
                </a>
                {content.cpuiNote.suffix}
              </p>
            </div>
          </div>

          <div className="mt-4 font-mono text-[11px] text-[#8E8E93]">
            {content.perfFootnote}
          </div>
        </div>

        {/* Right: Focused Writing */}
        <div className="flex flex-col justify-between rounded-[24px] border border-black/[0.06] bg-[#F5F5F7] p-6 sm:p-8">
          <div>
            <div className="mb-5 text-[12px] font-semibold uppercase tracking-[0.06em] text-[#6E6E73]">
              {content.focusCardTitle}
            </div>
            <div className="divide-y divide-black/[0.07]">
              {content.focusRows.map((row) => (
                <div key={row.title} className="py-4 first:pt-0 last:pb-0">
                  <h3 className="text-[16px] font-semibold text-[#111113]">{row.title}</h3>
                  <p className="mt-1 text-[13.5px] leading-[1.55] text-[#6E6E73]">
                    {row.description}
                  </p>
                </div>
              ))}
            </div>
          </div>

          <div className="mt-6 grid grid-cols-2 gap-2 border-t border-black/[0.07] pt-5 sm:grid-cols-3">
            {content.shortcuts.map((item) => (
              <div
                key={item.keys}
                className="flex items-center justify-between gap-2 rounded-xl border border-black/[0.06] bg-white px-3 py-2"
              >
                <span className="truncate text-[11.5px] text-[#6E6E73]">{item.label}</span>
                <kbd className="shrink-0 rounded bg-[#F2F3F5] px-1.5 py-0.5 font-mono text-[10.5px] font-medium text-[#111113]">
                  {item.keys}
                </kbd>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
