//! 呈现：把画好的一帧交给窗口。
//!
//! macOS 画进 `IOSurface`（`macos` 模块），其他平台画进软件缓冲（`soft` 模块）。

#[cfg(target_os = "macos")]
mod macos;
#[cfg(all(not(target_os = "macos"), not(target_arch = "wasm32")))]
mod soft;

#[cfg(target_os = "macos")]
pub(crate) use macos::Presenter;
#[cfg(all(not(target_os = "macos"), not(target_arch = "wasm32")))]
pub(crate) use soft::Presenter;
