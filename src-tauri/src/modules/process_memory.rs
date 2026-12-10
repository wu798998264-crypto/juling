//! Best-effort idle memory trim after the main window is hidden to the tray (#686 vertical slice).
//! Full WebView destroy/recreate is intentionally not done here (state rehydration risk).

/// Lower the WebView2 memory target while the window is hidden or minimized.
/// The controller remains active for frontend timers that refresh account quotas.
#[cfg(target_os = "windows")]
pub(crate) fn sync_main_webview_memory_target<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{IsIconic, IsWindowVisible},
    };
    use windows_core::Interface;

    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(handle) = window.hwnd() else {
        return;
    };
    let handle = handle.0 as isize;
    let _ = window.with_webview(move |webview| {
        // Query the native window on the WebView thread. A queued resize can be
        // processed after the user has already restored or hidden the window.
        let hwnd = HWND(handle as _);
        // SAFETY: Wry provides the live controller on its owning UI thread.
        unsafe {
            let (target, label) = if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                (COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, "low")
            } else {
                (COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, "normal")
            };
            let Ok(webview) = webview.controller().CoreWebView2() else {
                return;
            };
            // Older installed WebView2 runtimes may not expose this interface.
            let Ok(webview) = webview.cast::<ICoreWebView2_19>() else {
                return;
            };
            let mut current = COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL;
            if webview.MemoryUsageTargetLevel(&mut current).is_ok() && current != target {
                match webview.SetMemoryUsageTargetLevel(target) {
                    Ok(()) => super::logger::log_info(&format!(
                        "[Memory] Main WebView2 memory target: {label}"
                    )),
                    Err(error) => super::logger::log_warn(&format!(
                        "[Memory] Failed to set the main WebView2 memory target: {error}"
                    )),
                }
            }
        }
    });
}

/// Trim process working set when possible. Safe no-op on unsupported platforms.
pub fn trim_idle_process_memory() {
    #[cfg(target_os = "windows")]
    {
        windows_trim_working_set();
    }
    #[cfg(target_os = "macos")]
    {
        // No stable public API equivalent to EmptyWorkingSet; leave as no-op.
    }
    #[cfg(target_os = "linux")]
    {
        // Hint only — malloc_trim is glibc-specific and optional.
        // SAFETY: malloc_trim is a best-effort glibc extension.
        #[cfg(target_env = "gnu")]
        unsafe {
            extern "C" {
                fn malloc_trim(pad: usize) -> i32;
            }
            let _ = malloc_trim(0);
        }
    }
}

#[cfg(target_os = "windows")]
fn windows_trim_working_set() {
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::GetCurrentProcess;

    // SAFETY: EmptyWorkingSet on current process is a documented best-effort API.
    unsafe {
        let handle = GetCurrentProcess();
        let _ = EmptyWorkingSet(handle);
    }
}

#[cfg(test)]
mod tests {
    use super::trim_idle_process_memory;

    #[test]
    fn trim_idle_process_memory_does_not_panic() {
        trim_idle_process_memory();
    }
}
