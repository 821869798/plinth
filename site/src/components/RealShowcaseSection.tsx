"use client";

import { Maximize2Icon, XIcon } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type AnimationEvent, useCallback, useEffect, useRef, useState } from "react";
import type { ShowcaseTabId, SiteContent } from "@/lib/content";

const AUTO_PLAY_MS = 5000;

interface RealShowcaseSectionProps {
  content: SiteContent["realShowcase"];
}

export function RealShowcaseSection({ content }: RealShowcaseSectionProps) {
  const sectionRef = useRef<HTMLElement | null>(null);
  const [activeId, setActiveId] = useState<ShowcaseTabId>("prose");
  const [cycleKey, setCycleKey] = useState(0);
  const [lightboxOpen, setLightboxOpen] = useState(false);
  const [isFrameHovered, setIsFrameHovered] = useState(false);
  const [isInView, setIsInView] = useState(false);
  const [isDocumentVisible, setIsDocumentVisible] = useState(true);

  const activeIndex = Math.max(
    0,
    content.tabs.findIndex((t) => t.id === activeId),
  );
  const activeTab = content.tabs[activeIndex] ?? content.tabs[0];
  const nextTab = content.tabs[(activeIndex + 1) % content.tabs.length] ?? content.tabs[0];
  const isPaused = !isInView || !isDocumentVisible || isFrameHovered || lightboxOpen;

  useEffect(() => {
    if (!lightboxOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLightboxOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lightboxOpen]);

  useEffect(() => {
    const node = sectionRef.current;
    if (!node || typeof IntersectionObserver === "undefined") {
      setIsInView(true);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries[0];
        if (entry) {
          setIsInView(entry.isIntersecting);
        }
      },
      { threshold: 0.2 },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const updateVisibility = () => {
      setIsDocumentVisible(!document.hidden);
    };
    updateVisibility();
    document.addEventListener("visibilitychange", updateVisibility);
    return () => document.removeEventListener("visibilitychange", updateVisibility);
  }, []);

  useEffect(() => {
    if (!nextTab) return;
    const img = new window.Image();
    img.src = nextTab.image;
  }, [nextTab]);

  const handleSelectTab = (id: ShowcaseTabId) => {
    setActiveId(id);
    setCycleKey((k) => k + 1);
  };

  const handleAdvance = useCallback(
    (e: AnimationEvent<HTMLSpanElement>) => {
      if (e.animationName !== "showcase-tab-sweep") return;
      setActiveId(nextTab.id);
    },
    [nextTab.id],
  );

  return (
    <section
      ref={sectionRef}
      id="showcase"
      className="mx-auto max-w-[1160px] border-t border-black/[0.06] px-5 py-20 sm:px-8 sm:py-24"
    >
      <div className="mb-8 flex flex-col items-center gap-5 text-center">
        <h2 className="text-[32px] font-semibold tracking-[-0.03em] text-[#111113] sm:text-[40px]">
          {content.title}
        </h2>

        <div
          className="flex flex-wrap items-center justify-center gap-1.5"
          role="tablist"
          aria-label={content.title}
        >
          {content.tabs.map((tab) => {
            const active = tab.id === activeTab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => handleSelectTab(tab.id)}
                className={`relative inline-flex cursor-pointer items-center justify-center overflow-hidden rounded-full px-3.5 py-1.5 text-[13px] font-medium transition-colors select-none ${
                  active
                    ? "bg-[#E6E6EB] text-[#111113] ring-1 ring-black/[0.08]"
                    : "bg-[#F5F5F7] text-[#6E6E73] hover:bg-[#EBEBEF] hover:text-[#111113]"
                }`}
              >
                <span className="whitespace-nowrap">{tab.label}</span>
                {active && (
                  <span
                    key={`${tab.id}-${cycleKey}`}
                    aria-hidden="true"
                    onAnimationEnd={handleAdvance}
                    style={{
                      animationName: "showcase-tab-sweep",
                      animationDuration: `${AUTO_PLAY_MS}ms`,
                      animationTimingFunction: "linear",
                      animationFillMode: "forwards",
                      animationPlayState: isPaused ? "paused" : "running",
                    }}
                    className="pointer-events-none absolute inset-0 flex items-center justify-center whitespace-nowrap bg-[#111113] text-white"
                  >
                    {tab.label}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      <div
        className="rounded-[24px] border border-black/[0.06] bg-[#F5F5F7] p-3 sm:p-5"
        onMouseEnter={() => setIsFrameHovered(true)}
        onMouseLeave={() => setIsFrameHovered(false)}
      >
        <button
          type="button"
          onClick={() => setLightboxOpen(true)}
          className="group relative block aspect-[2560/1640] w-full cursor-zoom-in overflow-hidden rounded-[14px] border border-black/[0.08] bg-white shadow-[0_16px_44px_rgba(17,17,19,0.08)]"
        >
          <AnimatePresence mode="wait">
            <motion.img
              key={activeTab.id}
              src={activeTab.image}
              alt={activeTab.alt}
              width={2560}
              height={1640}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.18 }}
              className="block h-auto w-full object-cover"
            />
          </AnimatePresence>

          <span className="pointer-events-none absolute right-3 bottom-3 inline-flex size-8 items-center justify-center rounded-full bg-black/65 text-white opacity-0 backdrop-blur-xs transition-opacity group-hover:opacity-100">
            <Maximize2Icon className="size-3.5" />
          </span>
        </button>

        <div className="mt-3.5 px-2 text-center font-mono text-[12px] text-[#6E6E73]">
          {activeTab.specs}
        </div>
      </div>

      {lightboxOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4 backdrop-blur-xs sm:p-8"
          onClick={() => setLightboxOpen(false)}
        >
          <button
            type="button"
            onClick={() => setLightboxOpen(false)}
            aria-label="Close"
            className="fixed top-4 right-4 inline-flex size-10 cursor-pointer items-center justify-center rounded-full bg-white/15 text-white transition-colors hover:bg-white/25"
          >
            <XIcon className="size-5" />
          </button>
          <div
            className="max-h-[90vh] max-w-[1280px] overflow-hidden rounded-[16px] shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <img
              src={activeTab.image}
              alt={activeTab.alt}
              width={2560}
              height={1640}
              className="block max-h-[90vh] w-auto object-contain"
            />
          </div>
        </div>
      )}
    </section>
  );
}
