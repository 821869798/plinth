import Link from "next/link";

export default function NotFound() {
  return (
    <main className="flex min-h-dvh flex-col items-center justify-center bg-white px-6 text-center text-[#111113]">
      <p className="font-mono text-[12px] tracking-widest text-[#6E6E73]">404</p>
      <h1 className="mt-2 text-[28px] font-semibold tracking-[-0.03em]">
        Page Not Found · 页面未找到
      </h1>
      <div className="mt-6 flex items-center gap-3">
        <Link
          href="/"
          className="inline-flex h-9 items-center rounded-full bg-[#111113] px-5 text-[13px] font-medium text-white transition-colors hover:bg-[#27272A]"
        >
          English Home
        </Link>
        <Link
          href="/zh"
          className="inline-flex h-9 items-center rounded-full border border-black/[0.1] bg-white px-5 text-[13px] font-medium text-[#111113] transition-colors hover:bg-[#F5F5F7]"
        >
          返回简体中文首页
        </Link>
      </div>
    </main>
  );
}
