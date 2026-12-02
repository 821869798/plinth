"use client";

import { ArrowUpRightIcon, DownloadIcon, ShieldCheckIcon } from "lucide-react";
import Image from "next/image";
import { useEffect, useRef, useState } from "react";
import type { Locale } from "@/lib/content";
import type { AssetKey, ChangelogEntry, ReleaseAsset, ReleaseInfo } from "@/lib/releases";

type DetectedOs = "macos" | "linux" | "windows" | null;

interface NavigatorUAData {
  platform?: string;
  mobile?: boolean;
  getHighEntropyValues?: (hints: string[]) => Promise<{ architecture?: string; bitness?: string }>;
}

interface DownloadsClientProps {
  locale: Locale;
  release: ReleaseInfo;
  changelog: ChangelogEntry[];
}

function detectMacArchitectureViaWebGL(): "arm" | "x86" | null {
  try {
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl") ?? canvas.getContext("experimental-webgl");
    if (!gl || !("getExtension" in gl)) return null;
    const webgl = gl as WebGLRenderingContext;
    const debugInfo = webgl.getExtension("WEBGL_debug_renderer_info");
    if (!debugInfo) return null;
    const renderer = String(webgl.getParameter(debugInfo.UNMASKED_RENDERER_WEBGL) ?? "");
    if (/Apple\s*M|Apple GPU/i.test(renderer)) return "arm";
    if (/Intel|AMD|Radeon/i.test(renderer)) return "x86";
    return null;
  } catch {
    return null;
  }
}

async function detectVisitorTarget(): Promise<{ os: DetectedOs; assetKey: AssetKey | null }> {
  if (typeof navigator === "undefined") {
    return { os: null, assetKey: null };
  }

  const ua = navigator.userAgent || "";
  if (/iPhone|iPad|iPod|Android/i.test(ua)) {
    return { os: null, assetKey: null };
  }

  const uaData = (navigator as Navigator & { userAgentData?: NavigatorUAData }).userAgentData;
  const platformHint = `${uaData?.platform ?? ""} ${navigator.platform ?? ""} ${ua}`;

  if (/Win/i.test(platformHint)) {
    return { os: "windows", assetKey: "windows-exe" };
  }

  if (/Mac/i.test(platformHint)) {
    try {
      const highEntropy = await uaData?.getHighEntropyValues?.(["architecture"]);
      if (highEntropy?.architecture === "arm") {
        return { os: "macos", assetKey: "macos-arm64" };
      }
      if (highEntropy?.architecture === "x86") {
        return { os: "macos", assetKey: "macos-x64" };
      }
    } catch {
      // Ignore userAgentData permission errors and fall back to WebGL/default.
    }

    const webglArch = detectMacArchitectureViaWebGL();
    if (webglArch === "x86") {
      return { os: "macos", assetKey: "macos-x64" };
    }
    return { os: "macos", assetKey: "macos-arm64" };
  }

  if (/Linux|X11/i.test(platformHint)) {
    return { os: "linux", assetKey: "linux-appimage" };
  }

  return { os: null, assetKey: null };
}

function triggerDirectDownload(asset: ReleaseAsset) {
  const link = document.createElement("a");
  link.href = asset.url;
  link.download = asset.name;
  link.rel = "noreferrer";
  link.style.display = "none";
  document.body.appendChild(link);
  link.click();
  link.remove();
}

export function DownloadsClient({ locale, release, changelog }: DownloadsClientProps) {
  const isZh = locale === "zh-CN";
  const [detectedOs, setDetectedOs] = useState<DetectedOs>(null);
  const [recommendedKey, setRecommendedKey] = useState<AssetKey | null>(null);
  const [activeAsset, setActiveAsset] = useState<ReleaseAsset | null>(null);
  const autoTriggeredRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    detectVisitorTarget().then(({ os, assetKey }) => {
      if (cancelled) return;
      setDetectedOs(os);
      setRecommendedKey(assetKey);
      if (assetKey && !autoTriggeredRef.current) {
        autoTriggeredRef.current = true;
        const asset = release.assets[assetKey];
        setActiveAsset(asset);
        triggerDirectDownload(asset);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [release]);

  const handleManualDownload = (asset: ReleaseAsset) => {
    setActiveAsset(asset);
  };

  const renderAssetButton = (asset: ReleaseAsset, label: string, ext: string) => {
    const isRecommended = recommendedKey === asset.key;
    return (
      <a
        key={asset.key}
        href={asset.url}
        download={asset.name}
        onClick={() => handleManualDownload(asset)}
        className={`flex items-center justify-between gap-3 rounded-xl px-4 py-3 text-[13.5px] font-medium transition-colors ${
          isRecommended
            ? "bg-white text-[#111113] shadow-xs hover:bg-white/90"
            : "bg-white/[0.07] text-white hover:bg-white/[0.13]"
        }`}
      >
        <span className="truncate">{label}</span>
        <span
          className={`flex shrink-0 items-center gap-2 font-mono text-[12px] ${
            isRecommended ? "text-[#52525B]" : "text-white/55"
          }`}
        >
          <span>{ext}</span>
          {asset.sizeLabel && (
            <span className={isRecommended ? "text-[#71717A]" : "text-white/40"}>
              · {asset.sizeLabel}
            </span>
          )}
          <DownloadIcon className="size-3.5" />
        </span>
      </a>
    );
  };

  const deviceBadgeText = isZh ? "适用于此设备" : "For this device";

  return (
    <main className="mx-auto max-w-[1160px] px-5 pt-14 pb-24 sm:px-8 sm:pt-20">
      {/* Header */}
      <div>
        <p className="font-mono text-[12px] text-[#8E8E93]">Plinth {release.version}</p>
        <h1 className="mt-2 flex flex-wrap items-center gap-3 text-[36px] font-semibold tracking-[-0.03em] text-[#111113] sm:text-[48px]">
          <span>{isZh ? "下载" : "Download"}</span>
          <Image
            src="/icon.svg"
            alt="Plinth"
            width={48}
            height={48}
            priority
            className="size-10 rounded-[11px] border border-black/[0.08] shadow-[0_2px_10px_rgba(0,0,0,0.06)] sm:size-12 sm:rounded-[13px]"
          />
          <span>Plinth</span>
        </h1>

        <div className="mt-3 min-h-[24px] text-[13.5px] text-[#6E6E73]">
          {activeAsset ? (
            <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
              <span>
                {isZh ? "已开始下载 " : "Download started: "}
                <span className="font-mono font-medium text-[#111113]">{activeAsset.name}</span>
              </span>
              <span className="text-[#C7C7CC]">·</span>
              <span>{isZh ? "没有开始？" : "Didn't start?"}</span>
              <a
                href={activeAsset.url}
                download={activeAsset.name}
                onClick={(e) => {
                  e.preventDefault();
                  triggerDirectDownload(activeAsset);
                }}
                className="font-medium text-[#111113] underline decoration-black/25 underline-offset-4 transition-colors hover:decoration-[#111113]"
              >
                {isZh ? "重新下载" : "Download again"}
              </a>
            </p>
          ) : (
            <p>
              {isZh
                ? "选择适合你桌面平台的安装包直接下载，无需跳转。"
                : "Choose your desktop installer for a direct browser download."}
            </p>
          )}
        </div>
      </div>

      {/* 3-Column Dark Download Matrix */}
      <section
        aria-label={isZh ? "桌面安装包" : "Desktop installers"}
        className="mt-8 rounded-[24px] bg-[#16181D] p-6 text-white shadow-[0_24px_64px_rgba(15,17,22,0.14)] sm:p-9"
      >
        <div className="grid grid-cols-1 gap-8 md:grid-cols-3 md:gap-7">
          {/* macOS */}
          <div>
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[20px] font-semibold tracking-[-0.02em]">macOS</h2>
              {detectedOs === "macos" && (
                <span className="rounded-full bg-white/[0.12] px-2.5 py-0.5 text-[11px] font-medium text-white/90">
                  {deviceBadgeText}
                </span>
              )}
            </div>
            <p className="mt-1 text-[12.5px] text-white/55">
              {isZh ? "macOS 11 及以上" : "macOS 11 or later"}
            </p>
            <div className="mt-4 space-y-2.5">
              {renderAssetButton(
                release.assets["macos-arm64"],
                isZh ? "Apple 芯片" : "Apple Silicon",
                ".dmg",
              )}
              {renderAssetButton(
                release.assets["macos-x64"],
                isZh ? "Intel 芯片" : "Intel",
                ".dmg",
              )}
            </div>
          </div>

          {/* Linux */}
          <div>
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[20px] font-semibold tracking-[-0.02em]">Linux</h2>
              {detectedOs === "linux" && (
                <span className="rounded-full bg-white/[0.12] px-2.5 py-0.5 text-[11px] font-medium text-white/90">
                  {deviceBadgeText}
                </span>
              )}
            </div>
            <p className="mt-1 text-[12.5px] text-white/55">
              {isZh ? "glibc 2.39 及以上 · x86_64" : "glibc 2.39+ · x86_64"}
            </p>
            <div className="mt-4 space-y-2.5">
              {renderAssetButton(
                release.assets["linux-appimage"],
                isZh ? "通用版" : "Universal",
                ".AppImage",
              )}
              {renderAssetButton(release.assets["linux-deb"], "Debian / Ubuntu", ".deb")}
              {renderAssetButton(release.assets["linux-rpm"], "Fedora / openSUSE", ".rpm")}
              {renderAssetButton(release.assets["linux-arch"], "Arch Linux", ".pkg.tar.zst")}
            </div>
          </div>

          {/* Windows */}
          <div>
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-[20px] font-semibold tracking-[-0.02em]">Windows</h2>
              {detectedOs === "windows" && (
                <span className="rounded-full bg-white/[0.12] px-2.5 py-0.5 text-[11px] font-medium text-white/90">
                  {deviceBadgeText}
                </span>
              )}
            </div>
            <p className="mt-1 text-[12.5px] text-white/55">
              {isZh ? "Windows 10 1809 及以上 · x86_64" : "Windows 10 1809+ · x86_64"}
            </p>
            <div className="mt-4 space-y-2.5">
              {renderAssetButton(
                release.assets["windows-exe"],
                isZh ? "安装程序" : "Installer",
                ".exe",
              )}
              {renderAssetButton(
                release.assets["windows-msi"],
                isZh ? "整机安装" : "MSI Package",
                ".msi",
              )}
              {renderAssetButton(
                release.assets["windows-zip"],
                isZh ? "便携版" : "Portable",
                ".zip",
              )}
            </div>
          </div>
        </div>

        {/* Bottom Checksums & Release Link Row */}
        <div className="mt-8 flex flex-wrap items-center justify-end gap-5 border-t border-white/[0.08] pt-5 text-[12px] text-white/60">
          <a
            href={release.assets.sha256.url}
            download={release.assets.sha256.name}
            className="inline-flex items-center gap-1.5 transition-colors hover:text-white"
          >
            <ShieldCheckIcon className="size-3.5" />
            <span>{isZh ? "SHA256 校验和" : "SHA256 Checksums"}</span>
          </a>
          <a
            href={release.htmlUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 transition-colors hover:text-white"
          >
            <span>{isZh ? "GitHub 发行页" : "GitHub Release"}</span>
            <ArrowUpRightIcon className="size-3" />
          </a>
        </div>
      </section>

      {/* Changelog / Release Notes */}
      <section className="mt-20 border-t border-black/[0.06] pt-14">
        <div className="flex flex-col justify-between gap-4 sm:flex-row sm:items-end">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.06em] text-[#8E8E93]">
              {isZh ? "更新日志" : "Changelog"}
            </p>
            <h2 className="mt-1.5 text-[28px] font-semibold tracking-[-0.025em] text-[#111113] sm:text-[34px]">
              {isZh ? "版本记录" : "Release Notes"}
            </h2>
          </div>
          <p className="max-w-[320px] text-[13.5px] leading-[1.6] text-[#6E6E73]">
            {isZh
              ? "每个正式版本的功能更新与安装包，随 GitHub Releases 同步。"
              : "Features, fixes, and binaries synced with every official release."}
          </p>
        </div>

        <div className="mt-10 divide-y divide-black/[0.06] border-t border-black/[0.06]">
          {changelog.map((entry, idx) => (
            <article key={entry.version} className="py-8">
              <div className="flex flex-wrap items-center gap-2.5">
                <h3 className="font-mono text-[20px] font-semibold tracking-tight text-[#111113]">
                  {entry.version}
                </h3>
                {idx === 0 && (
                  <span className="rounded-full bg-[#111113] px-2.5 py-0.5 text-[11px] font-medium text-white">
                    {isZh ? "最新" : "Latest"}
                  </span>
                )}
                <span className="text-[13px] text-[#8E8E93]">{entry.date}</span>
              </div>

              {entry.summary && (
                <p className="mt-3 max-w-[720px] text-[14.5px] leading-[1.65] text-[#333333]">
                  {entry.summary}
                </p>
              )}

              {entry.bullets.length > 0 && (
                <ul className="mt-3 max-w-[720px] list-disc space-y-1.5 pl-5 text-[13.5px] leading-[1.65] text-[#6E6E73]">
                  {entry.bullets.map((bullet) => (
                    <li key={bullet}>{bullet}</li>
                  ))}
                </ul>
              )}

              <div className="mt-4">
                <a
                  href={entry.releaseUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1 text-[12.5px] font-medium text-[#111113] underline decoration-black/20 underline-offset-4 transition-colors hover:decoration-[#111113]"
                >
                  <span>{isZh ? "查看发行说明与下载详情" : "View release notes"}</span>
                  <ArrowUpRightIcon className="size-3" />
                </a>
              </div>
            </article>
          ))}
        </div>
      </section>
    </main>
  );
}
