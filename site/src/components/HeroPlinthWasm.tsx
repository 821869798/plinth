"use client";

import { Settings2Icon, SparklesIcon, SunMoonIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import type { Locale } from "@/lib/content";

interface PlinthWasmInstance {
  resize(width: number, height: number, scale: number): void;
  paint_rgba(): Uint8Array;
  pixel_width(): number;
  pixel_height(): number;
  pointer_move(x: number, y: number): void;
  pointer_leave(): void;
  pointer_down(button: number, x: number, y: number): void;
  pointer_up(button: number, x: number, y: number): void;
  wheel(dx: number, dy: number): void;
  key_down(
    key: string,
    code: string,
    text: string,
    shift: boolean,
    ctrl: boolean,
    alt: boolean,
    meta: boolean,
    repeat: boolean
  ): void;
  ime_commit(text: string): void;
  ime_preedit(text: string): void;
  paste_text(text: string): void;
  tick(): number;
  needs_redraw(): boolean;
  open_settings_agent(): void;
  close_settings(): void;
  set_dark(dark: boolean): void;
  set_locale(locale: string): void;
  take_clipboard(): string | undefined;
  take_open_url(): string | undefined;
  cursor_css(): string;
  free(): void;
}

interface PlinthWasmModule {
  default(module_or_path?: string): Promise<unknown>;
  register_font(role: string, bytes: Uint8Array): void;
  PlinthWasm: new (
    width: number,
    height: number,
    scale: number,
    dark: boolean,
    locale: string
  ) => PlinthWasmInstance;
}

const DEFAULT_W = 1096;
const DEFAULT_H = 664;
const MIN_W = 720;
const MIN_H = 500;
const MAX_H = 820;

const FONT_ASSETS: Array<[role: string, url: string]> = [
  ["ui", "/wasm/fonts/Inter-Regular.ttf"],
  ["ui-bold", "/wasm/fonts/Inter-Bold.ttf"],
  ["ui-italic", "/wasm/fonts/Inter-Italic.ttf"],
  ["mono", "/wasm/fonts/JetBrainsMono-Regular.ttf"],
  ["mono-bold", "/wasm/fonts/JetBrainsMono-Bold.ttf"],
  ["mono-italic", "/wasm/fonts/JetBrainsMono-Italic.ttf"],
  ["cjk", "/wasm/fonts/NotoSansSC-Subset.ttf"],
];

let wasmBootPromise: Promise<PlinthWasmModule> | null = null;

async function loadPlinthWasm(): Promise<PlinthWasmModule> {
  if (wasmBootPromise) return wasmBootPromise;
  wasmBootPromise = (async () => {
    // Runtime dynamic import prevents Next.js / Turbopack from bundling public/ assets at build time.
    const dynamicImport = new Function("u", "return import(u)") as (
      url: string
    ) => Promise<PlinthWasmModule>;
    const [mod, fontBuffers] = await Promise.all([
      dynamicImport("/wasm/plinth_web.js"),
      Promise.all(
        FONT_ASSETS.map(async ([role, url]) => {
          const res = await fetch(url);
          if (!res.ok) {
            throw new Error(`Failed to fetch font ${url} (${res.status})`);
          }
          return [role, new Uint8Array(await res.arrayBuffer())] as const;
        })
      ),
    ]);
    await mod.default("/wasm/plinth_web_bg.wasm");
    for (const [role, bytes] of fontBuffers) {
      mod.register_font(role, bytes);
    }
    return mod;
  })();
  return wasmBootPromise;
}

interface HeroPlinthWasmProps {
  locale: Locale;
}

export function HeroPlinthWasm({ locale }: HeroPlinthWasmProps) {
  const stageRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const appRef = useRef<PlinthWasmInstance | null>(null);
  const rafRef = useRef<number>(0);
  const timerRef = useRef<number>(0);
  const composingRef = useRef(false);

  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [errorMessage, setErrorMessage] = useState<string>("");
  const [dark, setDark] = useState(false);
  const [customWidth, setCustomWidth] = useState<number | null>(null);
  const [customHeight, setCustomHeight] = useState<number>(DEFAULT_H);
  const [draggingEdge, setDraggingEdge] = useState<"left" | "right" | "bottom" | null>(null);

  const appLocale = locale === "zh" ? "zh-CN" : "en-US";
  const isZh = locale === "zh";

  const flushSideEffects = useCallback((app: PlinthWasmInstance) => {
    const copied = app.take_clipboard();
    if (copied && typeof navigator !== "undefined" && navigator.clipboard?.writeText) {
      navigator.clipboard.writeText(copied).catch(() => {});
    }
    const openUrl = app.take_open_url();
    if (openUrl && typeof window !== "undefined") {
      window.open(openUrl, "_blank", "noopener,noreferrer");
    }
    if (canvasRef.current) {
      canvasRef.current.style.cursor = app.cursor_css();
    }
  }, []);

  const paintFrame = useCallback(
    (app: PlinthWasmInstance) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const pixels = app.paint_rgba();
      const pw = app.pixel_width();
      const ph = app.pixel_height();
      if (pw > 0 && ph > 0 && pixels.length === pw * ph * 4) {
        if (canvas.width !== pw || canvas.height !== ph) {
          canvas.width = pw;
          canvas.height = ph;
        }
        const ctx = canvas.getContext("2d", { alpha: false });
        if (ctx) {
          const clamped = new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.byteLength);
          ctx.putImageData(new ImageData(clamped, pw, ph), 0, 0);
        }
      }
      flushSideEffects(app);
    },
    [flushSideEffects]
  );

  const cancelScheduled = useCallback(() => {
    if (rafRef.current) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = 0;
    }
    if (timerRef.current) {
      window.clearTimeout(timerRef.current);
      timerRef.current = 0;
    }
  }, []);

  const stepAndSchedule = useCallback(() => {
    cancelScheduled();
    const app = appRef.current;
    if (!app) return;

    const wakeMs = app.tick();
    flushSideEffects(app);
    if (app.needs_redraw() || wakeMs === 0) {
      paintFrame(app);
    }

    const nextWake = app.needs_redraw() ? 0 : wakeMs;
    if (nextWake === 0) {
      rafRef.current = requestAnimationFrame(stepAndSchedule);
    } else if (nextWake > 0) {
      timerRef.current = window.setTimeout(() => {
        rafRef.current = requestAnimationFrame(stepAndSchedule);
      }, Math.min(nextWake, 1000));
    }
  }, [cancelScheduled, flushSideEffects, paintFrame]);

  const scheduleAfterInput = useCallback(() => {
    const app = appRef.current;
    if (!app) return;
    paintFrame(app);
    const wakeMs = app.tick();
    flushSideEffects(app);
    if (app.needs_redraw() || wakeMs >= 0) {
      cancelScheduled();
      if (app.needs_redraw() || wakeMs === 0) {
        rafRef.current = requestAnimationFrame(stepAndSchedule);
      } else {
        timerRef.current = window.setTimeout(() => {
          rafRef.current = requestAnimationFrame(stepAndSchedule);
        }, Math.min(wakeMs, 1000));
      }
    }
  }, [cancelScheduled, flushSideEffects, paintFrame, stepAndSchedule]);

  useEffect(() => {
    let cancelled = false;
    let instance: PlinthWasmInstance | null = null;

    (async () => {
      try {
        const mod = await loadPlinthWasm();
        if (cancelled) return;
        const stage = stageRef.current;
        const width = Math.max(MIN_W, Math.round(stage?.clientWidth || DEFAULT_W));
        const height = Math.max(MIN_H, Math.round(stage?.clientHeight || DEFAULT_H));
        const dpr = Math.min(window.devicePixelRatio || 1, 2);

        instance = new mod.PlinthWasm(width, height, dpr, false, appLocale);
        if (cancelled) {
          instance.free();
          return;
        }
        appRef.current = instance;
        setStatus("ready");
        paintFrame(instance);
        stepAndSchedule();
      } catch (err) {
        if (cancelled) return;
        setStatus("error");
        setErrorMessage(err instanceof Error ? err.message : String(err));
      }
    })();

    return () => {
      cancelled = true;
      cancelScheduled();
      if (instance) {
        appRef.current = null;
        instance.free();
      }
    };
  }, [appLocale, cancelScheduled, paintFrame, stepAndSchedule]);

  // Sync container resize with Wasm offscreen buffer
  useEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    const ro = new ResizeObserver((entries) => {
      const app = appRef.current;
      const entry = entries[0];
      if (!app || !entry) return;
      const width = Math.max(360, Math.round(entry.contentRect.width));
      const height = Math.max(360, Math.round(entry.contentRect.height));
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      app.resize(width, height, dpr);
      paintFrame(app);
    });
    ro.observe(stage);
    return () => ro.disconnect();
  }, [paintFrame]);

  // Non-passive wheel listener so scrolling inside Plinth doesn't scroll the host landing page
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const onWheel = (e: WheelEvent) => {
      const app = appRef.current;
      if (!app) return;
      e.preventDefault();
      e.stopPropagation();
      const mult = e.deltaMode === 1 ? 28 : e.deltaMode === 2 ? 320 : 1;
      app.wheel(-e.deltaX * mult, -e.deltaY * mult);
      scheduleAfterInput();
    };
    canvas.addEventListener("wheel", onWheel, { passive: false });
    return () => canvas.removeEventListener("wheel", onWheel);
  }, [scheduleAfterInput]);

  const toCanvasCoords = (clientX: number, clientY: number): [number, number] => {
    const canvas = canvasRef.current;
    if (!canvas) return [0, 0];
    const rect = canvas.getBoundingClientRect();
    return [clientX - rect.left, clientY - rect.top];
  };

  const startResize = (
    edge: "left" | "right" | "bottom",
    startClientX: number,
    startClientY: number
  ) => {
    const startW = customWidth ?? stageRef.current?.clientWidth ?? DEFAULT_W;
    const startH = customHeight;
    setDraggingEdge(edge);

    const onMove = (ev: PointerEvent) => {
      if (edge === "bottom") {
        const nextH = Math.max(MIN_H, Math.min(MAX_H, startH + (ev.clientY - startClientY)));
        setCustomHeight(Math.round(nextH));
        return;
      }
      const dx = edge === "right" ? ev.clientX - startClientX : startClientX - ev.clientX;
      const maxW = stageRef.current?.parentElement?.clientWidth ?? DEFAULT_W;
      const nextW = Math.max(MIN_W, Math.min(maxW, startW + dx * 2));
      setCustomWidth(Math.round(nextW));
    };

    const onUp = () => {
      setDraggingEdge(null);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const resetFrameSize = () => {
    setCustomWidth(null);
    setCustomHeight(DEFAULT_H);
  };

  const handleOpenAgentConnector = () => {
    const app = appRef.current;
    if (!app) return;
    app.open_settings_agent();
    scheduleAfterInput();
    inputRef.current?.focus({ preventScroll: true });
  };

  const handleToggleDark = () => {
    const app = appRef.current;
    if (!app) return;
    const next = !dark;
    setDark(next);
    app.set_dark(next);
    scheduleAfterInput();
  };

  return (
    <div className="mx-auto w-full max-w-[1128px]">
      {/* Live Wasm Status & Quick Action Bar */}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 px-1 text-[12px] text-[#5C6674]">
        <div className="inline-flex items-center gap-2">
          <span className="inline-flex items-center gap-1.5 rounded-full border border-[#DDE4EE] bg-white/85 px-2.5 py-1 font-medium text-[#2A3342] shadow-xs">
            <span
              className={`size-2 rounded-full ${
                status === "ready"
                  ? "bg-[#22C55E]"
                  : status === "error"
                    ? "bg-[#EF4444]"
                    : "animate-pulse bg-[#F59E0B]"
              }`}
            />
            {isZh
              ? status === "ready"
                ? "Rust 引擎实时运行中 · WebAssembly"
                : status === "error"
                  ? "WebAssembly 加载失败"
                  : "正在初始化 Rust + WebAssembly 画布…"
              : status === "ready"
                ? "Live Rust App · Running in WebAssembly"
                : status === "error"
                  ? "Failed to load WebAssembly preview"
                  : "Booting Rust + WebAssembly canvas…"}
          </span>
          <span className="hidden text-[#7A8494] sm:inline">
            {isZh
              ? "可直接在画布内编辑文本、切换笔记、拖动边缘缩放"
              : "Click to edit notes, switch files, or drag window edges to resize"}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={status !== "ready"}
            onClick={handleOpenAgentConnector}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-[#CBD5E1] bg-white px-3 py-1 text-[12px] font-medium text-[#1E293B] shadow-xs transition hover:border-[#94A3B8] hover:bg-[#F8FAFC] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <Settings2Icon className="size-3.5 text-[#3B82F6]" />
            {isZh ? "打开「连接 Agent」设置" : "Open Agent Connector"}
          </button>
          <button
            type="button"
            disabled={status !== "ready"}
            onClick={handleToggleDark}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-[#CBD5E1] bg-white px-3 py-1 text-[12px] font-medium text-[#1E293B] shadow-xs transition hover:border-[#94A3B8] hover:bg-[#F8FAFC] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <SunMoonIcon className="size-3.5 text-[#64748B]" />
            {isZh ? (dark ? "浅色外观" : "深色外观") : dark ? "Light" : "Dark"}
          </button>
        </div>
      </div>

      {/* Resizable Showcase Window */}
      <div
        ref={stageRef}
        style={{
          width: customWidth ? `${customWidth}px` : "100%",
          maxWidth: DEFAULT_W,
          height: customHeight,
        }}
        className={`group/stage relative mx-auto w-full select-none outline-none ${
          draggingEdge ? "" : "transition-[width,height] duration-150"
        }`}
      >
        {/* Tactile Edge Resize Handles */}
        <button
          type="button"
          aria-label="Resize left edge"
          onPointerDown={(e) => startResize("left", e.clientX, e.clientY)}
          onDoubleClick={resetFrameSize}
          className="absolute top-1/2 -left-4 z-20 hidden h-12 w-1.5 -translate-y-1/2 cursor-ew-resize rounded-full bg-black/15 opacity-0 transition-opacity hover:bg-[#4183C4] group-hover/stage:opacity-100 md:block"
        />
        <button
          type="button"
          aria-label="Resize right edge"
          onPointerDown={(e) => startResize("right", e.clientX, e.clientY)}
          onDoubleClick={resetFrameSize}
          className="absolute top-1/2 -right-4 z-20 hidden h-12 w-1.5 -translate-y-1/2 cursor-ew-resize rounded-full bg-black/15 opacity-0 transition-opacity hover:bg-[#4183C4] group-hover/stage:opacity-100 md:block"
        />
        <button
          type="button"
          aria-label="Resize bottom edge"
          onPointerDown={(e) => startResize("bottom", e.clientX, e.clientY)}
          onDoubleClick={resetFrameSize}
          className="absolute -bottom-3.5 left-1/2 z-20 hidden h-1.5 w-14 -translate-x-1/2 cursor-ns-resize rounded-full bg-black/15 opacity-0 transition-opacity hover:bg-[#4183C4] group-hover/stage:opacity-100 md:block"
        />

        {/* Hidden textarea capturing keyboard shortcuts, CJK IME composition & paste */}
        <textarea
          ref={inputRef}
          aria-label={isZh ? "Plinth 编辑器键盘与输入法桥接" : "Plinth editor input"}
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          onCompositionStart={() => {
            composingRef.current = true;
          }}
          onCompositionUpdate={(e) => {
            const app = appRef.current;
            if (!app) return;
            app.ime_preedit(e.data ?? "");
            scheduleAfterInput();
          }}
          onCompositionEnd={(e) => {
            composingRef.current = false;
            const app = appRef.current;
            if (app && e.data) {
              app.ime_commit(e.data);
              scheduleAfterInput();
            }
            if (inputRef.current) {
              inputRef.current.value = "";
            }
          }}
          onKeyDown={(e) => {
            const app = appRef.current;
            if (!app) return;
            if (composingRef.current || e.nativeEvent.isComposing || e.key === "Process") {
              return;
            }
            const allowBrowserShortcut =
              (e.metaKey || e.ctrlKey) && ["r", "l", "t", "w"].includes(e.key.toLowerCase());
            if (!allowBrowserShortcut) {
              e.preventDefault();
            }
            const printable =
              e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey ? e.key : "";
            app.key_down(
              e.key,
              e.code,
              printable,
              e.shiftKey,
              e.ctrlKey,
              e.altKey,
              e.metaKey,
              e.repeat
            );
            scheduleAfterInput();
          }}
          onInput={() => {
            if (!composingRef.current && inputRef.current) {
              inputRef.current.value = "";
            }
          }}
          onPaste={(e) => {
            const app = appRef.current;
            const text = e.clipboardData?.getData("text/plain");
            if (!app || !text) return;
            e.preventDefault();
            app.paste_text(text);
            scheduleAfterInput();
          }}
          className="pointer-events-none absolute top-4 left-4 z-0 size-1 opacity-0"
        />

        {/* Genuine Native Wasm Frame */}
        <div
          className={`relative size-full overflow-hidden rounded-[15px] border shadow-[0_28px_70px_-12px_rgba(17,17,19,0.22),0_4px_16px_rgba(17,17,19,0.06)] ${
            dark ? "border-[#2D3139] bg-[#16191D]" : "border-[#DCDFE4] bg-[#F5F5F7]"
          }`}
        >
          <canvas
            ref={canvasRef}
            onPointerMove={(e) => {
              const app = appRef.current;
              if (!app) return;
              const [x, y] = toCanvasCoords(e.clientX, e.clientY);
              app.pointer_move(x, y);
              scheduleAfterInput();
            }}
            onPointerLeave={() => {
              const app = appRef.current;
              if (!app) return;
              app.pointer_leave();
              scheduleAfterInput();
            }}
            onPointerDown={(e) => {
              const app = appRef.current;
              if (!app) return;
              inputRef.current?.focus({ preventScroll: true });
              const [x, y] = toCanvasCoords(e.clientX, e.clientY);
              e.currentTarget.setPointerCapture?.(e.pointerId);
              app.pointer_down(e.button, x, y);
              scheduleAfterInput();
            }}
            onPointerUp={(e) => {
              const app = appRef.current;
              if (!app) return;
              const [x, y] = toCanvasCoords(e.clientX, e.clientY);
              if (e.currentTarget.hasPointerCapture?.(e.pointerId)) {
                e.currentTarget.releasePointerCapture(e.pointerId);
              }
              app.pointer_up(e.button, x, y);
              scheduleAfterInput();
            }}
            onContextMenu={(e) => e.preventDefault()}
            className="block size-full touch-none"
          />

          {status !== "ready" && (
            <div className="absolute inset-0 z-10 flex flex-col items-center justify-center gap-3 bg-[#F6F7F9]/95 p-6 text-center backdrop-blur-xs">
              <div className="inline-flex size-10 items-center justify-center rounded-xl border border-[#E2E8F0] bg-white shadow-xs">
                <SparklesIcon className="size-5 text-[#3B82F6]" />
              </div>
              {status === "loading" ? (
                <>
                  <p className="text-[14px] font-medium text-[#1E293B]">
                    {isZh ? "正在浏览器中启动真正的 Plinth 应用…" : "Booting real Plinth Rust app in your browser…"}
                  </p>
                  <p className="max-w-md text-[12px] text-[#64748B]">
                    {isZh
                      ? "正在加载 WebAssembly 二进制与 Inter / JetBrains Mono / 思源黑体字形资源。"
                      : "Loading WebAssembly binary and Inter / JetBrains Mono / Noto Sans SC glyphs."}
                  </p>
                </>
              ) : (
                <>
                  <p className="text-[14px] font-medium text-[#B91C1C]">
                    {isZh ? "浏览器预览加载失败" : "Browser preview failed to initialize"}
                  </p>
                  <p className="max-w-md font-mono text-[12px] text-[#64748B]">{errorMessage}</p>
                </>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
