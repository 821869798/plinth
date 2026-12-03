//! 内置性能悬浮监控的遥测采样与统计（仅在设置开启时采集，关闭时零开销）。

use std::collections::VecDeque;

use web_time::{Duration, Instant};

use crate::app::App;
use crate::frame_log::FramePhases;

/// 保留用于柱状图和 P95 统计的最近帧数上限。
pub(crate) const PERF_HUD_CAP: usize = 60;
/// 超过该间隔未渲染新帧时视为界面静止（Idle），避免用陈旧帧间隔误报 FPS。
const IDLE_AFTER: Duration = Duration::from_millis(500);
/// 统计实时 FPS 的滑动窗口长度。
const FPS_WINDOW: Duration = Duration::from_secs(1);
/// 内存占用（RSS / physical footprint）的采样间隔。
const RSS_INTERVAL: Duration = Duration::from_secs(1);

/// 单帧采集记录。
#[derive(Debug, Clone, Copy)]
pub(crate) struct PerfSample {
    pub at: Instant,
    pub phases: FramePhases,
    pub refresh: Duration,
}

/// 性能悬浮监控的聚合统计结果。
#[derive(Debug, Clone, Copy)]
pub(crate) struct PerfSummary {
    /// 最近 1 秒内实际渲染帧率；画面静止超过 [`IDLE_AFTER`] 时为 `None`。
    pub fps: Option<f32>,
    /// 当前显示器的目标刷新率（Hz）。
    pub target_hz: f32,
    /// 单帧时间预算（ms），即 `1000.0 / target_hz`。
    pub budget_ms: f32,
    /// 最新一帧的分阶段耗时。
    pub last: FramePhases,
    /// 最近 [`PERF_HUD_CAP`] 帧的 P95 总耗时（ms）。
    pub p95_ms: f32,
    /// 进程物理内存占用（MB）。
    pub rss_mb: Option<f32>,
    /// 累计被系统跳过/回收的帧数。
    pub skipped: u64,
}

/// 性能悬浮监控的运行态缓存。
#[derive(Default)]
pub(crate) struct PerfHud {
    /// 是否展开显示 60 帧耗时柱状图与四阶段拆分。
    pub expanded: bool,
    /// 最近 [`PERF_HUD_CAP`] 帧的环形采样队列。
    pub samples: VecDeque<PerfSample>,
    /// 累计跳过的帧数。
    pub skipped: u64,
    rss_mb: Option<f32>,
    rss_at: Option<Instant>,
}

impl PerfHud {
    /// 记录一帧耗时和刷新间隔（按当前系统时钟）。
    pub(crate) fn record(&mut self, phases: FramePhases, refresh: Duration) {
        self.record_at(Instant::now(), phases, refresh);
    }

    /// 记录指定时刻的一帧耗时和刷新间隔。
    pub(crate) fn record_at(&mut self, at: Instant, phases: FramePhases, refresh: Duration) {
        if self.samples.len() >= PERF_HUD_CAP {
            self.samples.pop_front();
        }
        self.samples.push_back(PerfSample {
            at,
            phases,
            refresh,
        });

        let stale = self
            .rss_at
            .is_none_or(|prev| at.saturating_duration_since(prev) >= RSS_INTERVAL);
        if stale {
            self.rss_at = Some(at);
            self.rss_mb = sample_rss_mb();
        }
    }

    /// 记录一次跳过帧。
    pub(crate) fn record_skipped(&mut self) {
        self.skipped = self.skipped.saturating_add(1);
    }

    /// 切换紧凑态与展开态。
    pub(crate) fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    /// 汇总用于绘制 HUD 的实时统计数据。
    pub(crate) fn summary(&self, now: Instant) -> PerfSummary {
        let Some(latest) = self.samples.back().copied() else {
            return PerfSummary {
                fps: None,
                target_hz: 60.0,
                budget_ms: 1000.0 / 60.0,
                last: FramePhases::default(),
                p95_ms: 0.0,
                rss_mb: self.rss_mb,
                skipped: self.skipped,
            };
        };

        let target_hz = (1.0 / latest.refresh.as_secs_f32().max(0.001)).max(1.0);
        let budget_ms = 1000.0 / target_hz;
        let fps = if now.saturating_duration_since(latest.at) > IDLE_AFTER {
            None
        } else {
            let mut recent = self
                .samples
                .iter()
                .filter(|s| now.saturating_duration_since(s.at) <= FPS_WINDOW);
            let first = recent.next();
            let count = 1 + recent.count();
            if let (Some(first), true) = (first, count >= 2) {
                let span = latest.at.saturating_duration_since(first.at).as_secs_f32();
                if span > 0.001 {
                    Some(((count - 1) as f32 / span).min(target_hz * 1.05))
                } else {
                    Some(target_hz)
                }
            } else {
                let frame_secs = latest.phases.total.as_secs_f32().max(0.001);
                Some((1.0 / frame_secs).min(target_hz))
            }
        };

        let mut totals: Vec<f32> = self
            .samples
            .iter()
            .map(|s| s.phases.total.as_secs_f32() * 1000.0)
            .collect();
        totals.sort_by(f32::total_cmp);
        let p95_idx = ((totals.len() * 95) / 100).min(totals.len() - 1);

        PerfSummary {
            fps,
            target_hz,
            budget_ms,
            last: latest.phases,
            p95_ms: totals[p95_idx],
            rss_mb: self.rss_mb,
            skipped: self.skipped,
        }
    }
}

impl App {
    /// 是否在设置中开启了性能悬浮监控。
    pub(crate) fn perf_hud_enabled(&self) -> bool {
        self.config.ui_perf_hud == Some(true)
    }
}

/// 采样当前进程的物理内存占用（MB）。
#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // proc_pid_rusage
fn sample_rss_mb() -> Option<f32> {
    // SAFETY: `rusage_info_v2` 仅含整数字段，全零为合法初值。
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    // SAFETY: `info` 指向有效的 `rusage_info_v2` 可写缓冲，`RUSAGE_INFO_V2` 与之匹配。
    let ok = unsafe {
        libc::proc_pid_rusage(
            std::process::id() as i32,
            libc::RUSAGE_INFO_V2,
            (&raw mut info).cast(),
        )
    };
    (ok == 0).then(|| info.ri_phys_footprint as f32 / (1024.0 * 1024.0))
}

/// 采样当前进程的常驻内存占用（MB）。
#[cfg(target_os = "linux")]
#[allow(unsafe_code)] // sysconf
#[allow(
    clippy::disallowed_methods,
    reason = "读取本机 /proc/self/statm 进程内存统计"
)]
fn sample_rss_mb() -> Option<f32> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    // SAFETY: `sysconf(_SC_PAGESIZE)` 无指针或内存写操作，仅读取系统页大小。
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page_size <= 0 {
        return None;
    }
    Some((pages * page_size as u64) as f32 / (1024.0 * 1024.0))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn sample_rss_mb() -> Option<f32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perf_hud_caps_samples_and_computes_p95_and_idle() {
        let mut hud = PerfHud::default();
        let t0 = Instant::now();
        let refresh = Duration::from_micros(8_333); // 120 Hz

        for i in 0..80_u64 {
            let total_us = if i >= 77 { 12_000 } else { 2_000 };
            let phases = FramePhases {
                parse: Duration::from_micros(200),
                layout: Duration::from_micros(300),
                draw: Duration::from_micros(total_us - 700),
                present: Duration::from_micros(200),
                total: Duration::from_micros(total_us),
            };
            hud.record_at(t0 + Duration::from_millis(i * 8), phases, refresh);
        }

        assert_eq!(hud.samples.len(), PERF_HUD_CAP);
        let latest_at = hud.samples.back().unwrap().at;
        let active = hud.summary(latest_at);
        let fps = active.fps.expect("recent frames should report active FPS");
        assert!((fps - 125.0).abs() < 6.0, "unexpected fps: {fps}");
        assert!((active.target_hz - 120.0).abs() < 1.0);
        assert!((active.p95_ms - 12.0).abs() < 0.01);

        let idle = hud.summary(latest_at + Duration::from_millis(600));
        assert!(idle.fps.is_none());

        hud.record_skipped();
        assert_eq!(hud.summary(latest_at).skipped, 1);
    }
}
