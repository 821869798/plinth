//! 独立设置界面预览。WebView 只加载随二进制打包的页面，没有应用消息接口或持久存储。

use std::cell::RefCell;

use super::files::ns_string;
use super::*;

// 让运行时加载 WKWebView 和 WKWebViewConfiguration 所在的框架。
#[link(name = "WebKit", kind = "framework")]
unsafe extern "C" {}

thread_local! {
    static PREVIEW: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// 打开预览窗口，或将已打开的预览置于前台。
pub(super) fn show() {
    PREVIEW.with_borrow_mut(|slot| {
        // SAFETY: 本函数由主线程上的应用菜单动作调用，使用的是 AppKit 和 WebKit 的公开接口。
        // alloc/init 结果由 Retained 接管，设置的内容视图由窗口持有。WKWebView 使用临时数据存储。
        unsafe {
            if let Some(window) = slot.as_deref() {
                let visible: objc2::runtime::Bool = msg_send![window, isVisible];
                let minimized: objc2::runtime::Bool = msg_send![window, isMiniaturized];
                if minimized.as_bool() {
                    let () = msg_send![window, deminiaturize: std::ptr::null::<AnyObject>()];
                }
                if visible.as_bool() || minimized.as_bool() {
                    let () = msg_send![window, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
                    return;
                }
            }

            let Some(title) = ns_string(plinth_i18n::t!("menu-settings-preview-title")) else {
                return;
            };
            let Some(html) = ns_string(include_str!("settings_preview.html")) else {
                return;
            };

            let frame = CGRect::new(CGPoint::ZERO, CGSize::new(860.0, 630.0));
            // NSWindowStyleMask: titled | closable | miniaturizable | resizable.
            let window: *mut AnyObject = msg_send![class!(NSWindow), alloc];
            let window: *mut AnyObject = msg_send![
                window, initWithContentRect: frame, styleMask: 15usize, backing: 2usize,
                defer: objc2::runtime::Bool::NO
            ];
            let Some(window) = Retained::from_raw(window) else {
                return;
            };
            let config: *mut AnyObject = msg_send![class!(WKWebViewConfiguration), new];
            let Some(config) = Retained::from_raw(config) else {
                return;
            };
            let store: *mut AnyObject =
                msg_send![class!(WKWebsiteDataStore), nonPersistentDataStore];
            let () = msg_send![&*config, setWebsiteDataStore: store];
            let view: *mut AnyObject = msg_send![class!(WKWebView), alloc];
            let view: *mut AnyObject =
                msg_send![view, initWithFrame: frame, configuration: &*config];
            let Some(view) = Retained::from_raw(view) else {
                return;
            };
            let _: *mut AnyObject = msg_send![
                &*view, loadHTMLString: &*html, baseURL: std::ptr::null::<AnyObject>()
            ];
            let () = msg_send![&*window, setReleasedWhenClosed: objc2::runtime::Bool::NO];
            let () = msg_send![&*window, setTitle: &*title];
            let () = msg_send![&*window, setContentMinSize: CGSize::new(440.0, 380.0)];
            let () = msg_send![&*window, setContentView: &*view];
            let () = msg_send![&*window, center];
            let () = msg_send![&*window, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
            *slot = Some(window);
        }
    });
}

/// 预览窗口拥有焦点时，文档命令不能转发到后面的工作区。
pub(super) fn is_key() -> bool {
    PREVIEW.with_borrow(|slot| {
        slot.as_deref().is_some_and(|window| {
            // SAFETY: 只在主线程上读取窗口，Retained 保证窗口有效。
            let key: objc2::runtime::Bool = unsafe { msg_send![window, isKeyWindow] };
            key.as_bool()
        })
    })
}
