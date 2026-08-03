#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // WebKitGTK on some Linux setups (Wayland, NVIDIA, certain compositors) crashes with
    // "Protocol error dispatching to Wayland display" or renders a blank window unless its
    // hardware-accelerated DMABUF renderer is disabled. Set these before any GTK/WebKit init.
    // Users can override by exporting the variables themselves.
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            // SAFETY: Modifying environment variables at early process startup before secondary
            // threads or WebKitGTK initializations occur is safe against data races.
            unsafe {
                std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
        }
        if std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
            // SAFETY: Modifying environment variables at early process startup before secondary
            // threads or WebKitGTK initializations occur is safe against data races.
            unsafe {
                std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
            }
        }
    }

    bzml_desktop_lib::run();
}
