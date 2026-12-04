"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import type { Locale } from "@/lib/content";

interface PlinthWasmInstance {
  resize(width: number, height: number, scale: number): void;
  paint_rgba(): Uint8Array;
  render_if_dirty(): boolean;
  rgba_ptr(): number;
  rgba_len(): number;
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

interface PlinthWasmInitOutput {
  memory: WebAssembly.Memory;
}

interface PlinthWasmModule {
  default(
    module_or_path?: { module_or_path: string | Response | Promise<Response> }
  ): Promise<PlinthWasmInitOutput>;
  register_font(role: string, bytes: Uint8Array): void;
  PlinthWasm: new (
    width: number,
    height: number,
    scale: number,
    dark: boolean,
    locale: string
  ) => PlinthWasmInstance;
}

interface LoadedPlinthWasm {
  mod: PlinthWasmModule;
  memory: WebAssembly.Memory;
}

const WINDOW_W = 1280;
const WINDOW_H = 820;
const MAX_DPR = 2;

interface FrameGeometry {
  cssScale: number;
  dpr: number;
  wasmScale: number;
  width: number;
  height: number;
  exact1to1: boolean;
}

function computeFrameGeometry(containerWidth: number): FrameGeometry {
  const rawDpr = typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1;
  const dpr = Math.min(Math.max(rawDpr, 1), MAX_DPR);
  const cssScale = containerWidth > 0 ? Math.min(1, Math.max(containerWidth / WINDOW_W, 0.5)) : 1;
  const desiredScale = cssScale * dpr;

  if (desiredScale >= 1 && desiredScale <= MAX_DPR) {
    const targetPw = Math.max(
      1,
      Math.min(Math.round(WINDOW_W * MAX_DPR), Math.floor(WINDOW_W * desiredScale))
    );
    const wasmScale = targetPw / WINDOW_W;
    return {
      cssScale,
      dpr,
      wasmScale,
      width: targetPw / dpr,
      height: Math.max(1, Math.floor(WINDOW_H * wasmScale)) / dpr,
      exact1to1: true,
    };
  }

  const wasmScale = Math.max(1, Math.min(MAX_DPR, desiredScale));
  return {
    cssScale,
    dpr,
    wasmScale,
    width: Math.round(WINDOW_W * cssScale),
    height: Math.round(WINDOW_H * cssScale),
    exact1to1: false,
  };
}

const FONT_ASSETS: Array<[role: string, url: string]> = [
  ["ui", "/wasm/fonts/Inter-Regular.ttf"],
  ["ui-bold", "/wasm/fonts/Inter-Bold.ttf"],
  ["ui-italic", "/wasm/fonts/Inter-Italic.ttf"],
  ["mono", "/wasm/fonts/JetBrainsMono-Regular.ttf"],
  ["mono-bold", "/wasm/fonts/JetBrainsMono-Bold.ttf"],
  ["mono-italic", "/wasm/fonts/JetBrainsMono-Italic.ttf"],
  ["cjk", "/wasm/fonts/NotoSansSC-Subset.ttf"],
];

let wasmBootPromise: Promise<LoadedPlinthWasm> | null = null;

async function loadPlinthWasm(): Promise<LoadedPlinthWasm> {
  if (wasmBootPromise) return wasmBootPromise;
  wasmBootPromise = (async () => {
    // Runtime dynamic import prevents Next.js / Turbopack from bundling public/ assets at build time.
    const dynamicImport = new Function("u", "return import(u)") as (
      url: string
    ) => Promise<PlinthWasmModule>;
    const wasmResponsePromise = fetch("/wasm/plinth_web_bg.wasm");
    const modPromise = dynamicImport("/wasm/plinth_web.js").then(async (mod) => {
      const exports = await mod.default({ module_or_path: wasmResponsePromise });
      return { mod, memory: exports.memory };
    });
    const [{ mod, memory }, fontBuffers] = await Promise.all([
      modPromise,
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
    for (const [role, bytes] of fontBuffers) {
      mod.register_font(role, bytes);
    }
    return { mod, memory };
  })();
  return wasmBootPromise;
}

interface HeroPlinthWasmProps {
  locale: Locale;
}

export function HeroPlinthWasm({ locale }: HeroPlinthWasmProps) {
  const boxRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const ctxRef = useRef<CanvasRenderingContext2D | null>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const appRef = useRef<PlinthWasmInstance | null>(null);
  const memoryRef = useRef<WebAssembly.Memory | null>(null);
  const rafRef = useRef<number>(0);
  const timerRef = useRef<number>(0);
  const resizeTimerRef = useRef<number>(0);
  const appliedWasmScaleRef = useRef<number>(1);
  const exact1to1Ref = useRef<boolean>(true);
  const dprRef = useRef<number>(1);
  const composingRef = useRef(false);

  const [status, setStatus] = useState<"loading" | "ready" | "error">("loading");
  const [errorMessage, setErrorMessage] = useState<string>("");
  const [frame, setFrame] = useState<{ cssScale: number; width: number; height: number }>({
    cssScale: 1,
    width: WINDOW_W,
    height: WINDOW_H,
  });

  const appLocale = locale;
  const isZh = locale === "zh-CN";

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
    (app: PlinthWasmInstance, force = false) => {
      const canvas = canvasRef.current;
      const memory = memoryRef.current;
      if (!canvas || !memory) return;
      const changed = app.render_if_dirty();
      if (!changed && !force) {
        flushSideEffects(app);
        return;
      }
      const pw = app.pixel_width();
      const ph = app.pixel_height();
      const ptr = app.rgba_ptr();
      const len = app.rgba_len();
      if (pw > 0 && ph > 0 && ptr !== 0 && len === pw * ph * 4) {
        if (canvas.width !== pw || canvas.height !== ph) {
          canvas.width = pw;
          canvas.height = ph;
          ctxRef.current = canvas.getContext("2d", { alpha: false });
        }
        if (exact1to1Ref.current) {
          const dpr = dprRef.current || 1;
          const exactW = pw / dpr;
          const exactH = ph / dpr;
          setFrame((prev) =>
            Math.abs(prev.width - exactW) > 0.01 || Math.abs(prev.height - exactH) > 0.01
              ? { ...prev, width: exactW, height: exactH }
              : prev
          );
        }
        const ctx = ctxRef.current ?? (ctxRef.current = canvas.getContext("2d", { alpha: false }));
        if (ctx) {
          const view = new Uint8ClampedArray(memory.buffer as ArrayBuffer, ptr, len);
          ctx.putImageData(new ImageData(view, pw, ph), 0, 0);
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
    rafRef.current = 0;
    if (timerRef.current) {
      window.clearTimeout(timerRef.current);
      timerRef.current = 0;
    }
    const app = appRef.current;
    if (!app) return;

    const wakeMs = app.tick();
    paintFrame(app);

    const nextWake = app.needs_redraw() ? 0 : wakeMs;
    if (nextWake === 0) {
      rafRef.current = requestAnimationFrame(stepAndSchedule);
    } else if (nextWake > 0) {
      timerRef.current = window.setTimeout(() => {
        timerRef.current = 0;
        if (!rafRef.current) {
          rafRef.current = requestAnimationFrame(stepAndSchedule);
        }
      }, Math.min(nextWake, 1000));
    }
  }, [paintFrame]);

  const scheduleAfterInput = useCallback(() => {
    const app = appRef.current;
    if (!app) return;
    flushSideEffects(app);
    if (!rafRef.current) {
      if (timerRef.current) {
        window.clearTimeout(timerRef.current);
        timerRef.current = 0;
      }
      rafRef.current = requestAnimationFrame(stepAndSchedule);
    }
  }, [flushSideEffects, stepAndSchedule]);

  useEffect(() => {
    let cancelled = false;
    let instance: PlinthWasmInstance | null = null;

    (async () => {
      try {
        const { mod, memory } = await loadPlinthWasm();
        if (cancelled) return;
        const initialW = boxRef.current?.clientWidth || WINDOW_W;
        const geo = computeFrameGeometry(initialW);

        appliedWasmScaleRef.current = geo.wasmScale;
        exact1to1Ref.current = geo.exact1to1;
        dprRef.current = geo.dpr;
        setFrame({ cssScale: geo.cssScale, width: geo.width, height: geo.height });

        memoryRef.current = memory;
        instance = new mod.PlinthWasm(WINDOW_W, WINDOW_H, geo.wasmScale, false, appLocale);
        if (cancelled) {
          instance.free();
          return;
        }
        appRef.current = instance;
        setStatus("ready");
        paintFrame(instance, true);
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
      if (resizeTimerRef.current) {
        window.clearTimeout(resizeTimerRef.current);
        resizeTimerRef.current = 0;
      }
      if (instance) {
        appRef.current = null;
        instance.free();
      }
    };
  }, [appLocale, cancelScheduled, paintFrame, stepAndSchedule]);

  // Keep Wasm buffer aligned 1:1 with physical CSS pixels across container resizes and DPR changes
  useEffect(() => {
    const box = boxRef.current;
    if (!box) return;

    const syncGeometry = () => {
      const w = box.clientWidth;
      if (w <= 0) return;
      const geo = computeFrameGeometry(w);
      exact1to1Ref.current = geo.exact1to1;
      dprRef.current = geo.dpr;
      setFrame({ cssScale: geo.cssScale, width: geo.width, height: geo.height });

      const app = appRef.current;
      if (app && Math.abs(geo.wasmScale - appliedWasmScaleRef.current) > 0.002) {
        if (resizeTimerRef.current) {
          window.clearTimeout(resizeTimerRef.current);
        }
        resizeTimerRef.current = window.setTimeout(() => {
          resizeTimerRef.current = 0;
          const active = appRef.current;
          if (!active) return;
          active.resize(WINDOW_W, WINDOW_H, geo.wasmScale);
          appliedWasmScaleRef.current = geo.wasmScale;
          paintFrame(active, true);
        }, 80);
      }
    };

    syncGeometry();
    const ro = new ResizeObserver(syncGeometry);
    ro.observe(box);

    let cleanupMql: (() => void) | null = null;
    const armDprListener = () => {
      if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
      const mql = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
      const onChange = () => {
        cleanupMql?.();
        syncGeometry();
        armDprListener();
      };
      mql.addEventListener("change", onChange, { once: true });
      cleanupMql = () => mql.removeEventListener("change", onChange);
    };
    armDprListener();

    return () => {
      ro.disconnect();
      cleanupMql?.();
      if (resizeTimerRef.current) {
        window.clearTimeout(resizeTimerRef.current);
        resizeTimerRef.current = 0;
      }
    };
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
    const scaleX = rect.width > 0 ? WINDOW_W / rect.width : 1;
    const scaleY = rect.height > 0 ? WINDOW_H / rect.height : 1;
    return [(clientX - rect.left) * scaleX, (clientY - rect.top) * scaleY];
  };

  return (
    <div ref={boxRef} className="relative flex w-full flex-col items-center">
      {/* 1:1 Physical-Pixel Native Wasm Frame */}
      <div
        style={{
          width: `${frame.width}px`,
          maxWidth: "100%",
          height: `${frame.height}px`,
          borderRadius: `${14 * frame.cssScale}px`,
        }}
        className="relative mx-auto overflow-hidden select-none bg-[#F5F5F7] shadow-[0_0_0_1px_rgba(0,0,0,0.08),0_32px_80px_-24px_rgba(17,17,19,0.28)]"
      >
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

        <canvas
          ref={canvasRef}
          style={{
            width: `${frame.width}px`,
            height: `${frame.height}px`,
          }}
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
          className="block touch-none"
        />

        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 z-20 rounded-[inherit] ring-1 ring-inset ring-[#DCDFE4]"
        />

        {status !== "ready" && (
          <div className="absolute inset-0 z-10 flex items-center justify-center bg-[#F5F5F7]">
            {status === "loading" ? (
              <span className="text-[13px] tracking-[0.01em] text-[#8E8E93]">
                loading...
              </span>
            ) : (
              <span className="max-w-md px-6 text-center font-mono text-[12px] text-[#8E8E93]">
                {errorMessage}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
