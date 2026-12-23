//! Makes the windows of two programs, this one and Prism, behave like those of one.

use havasu_ui::gpui::Window;

/// Lets another program have the focus.
#[cfg(target_os = "macos")]
pub fn activate_process(process: u32) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication};

    let (Some(main_thread), Ok(process)) = (MainThreadMarker::new(), process.try_into()) else {
        return;
    };
    let Some(target) = NSRunningApplication::runningApplicationWithProcessIdentifier(process)
    else {
        return;
    };
    // Since macOS 14, a program can only get the focus from the one that has it.
    if objc2::available!(macos = 14.0) {
        NSApplication::sharedApplication(main_thread).yieldActivationToApplication(&target);
    }
    target.activateWithOptions(NSApplicationActivationOptions::empty());
}

/// Other systems let a program that was started by the active one have the focus.
#[cfg(not(target_os = "macos"))]
pub fn activate_process(_: u32) {}

/// The position of the window on the whole desktop, from its top left, and the window's size.
#[cfg(target_os = "macos")]
pub fn window_bounds(window: &Window) -> Option<(f64, f64, f64, f64)> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSScreen, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: GPUI's handle is its window's view, which is alive as long as the window is.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    let frame = view.window()?.frame();
    // AppKit counts from the bottom of the first screen.
    let screen = NSScreen::screens(MainThreadMarker::new()?)
        .firstObject()?
        .frame();
    let top = screen.size.height - frame.origin.y - frame.size.height;
    Some((frame.origin.x, top, frame.size.width, frame.size.height))
}

#[cfg(not(target_os = "macos"))]
pub fn window_bounds(window: &Window) -> Option<(f64, f64, f64, f64)> {
    let bounds = window.bounds();
    Some((
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
    ))
}

/// Tells macOS which menu gets the search for items of the menu bar.
#[cfg(target_os = "macos")]
pub fn set_help_menu(title: &str) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    let menu = app
        .mainMenu()
        .and_then(|menu| menu.itemWithTitle(&NSString::from_str(title)))
        .and_then(|item| item.submenu());
    app.setHelpMenu(menu.as_deref());
}

#[cfg(not(target_os = "macos"))]
pub fn set_help_menu(_: &str) {}

/// Brings all windows of this program in front of those of others.
#[cfg(target_os = "macos")]
pub fn arrange_in_front() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;

    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread).arrangeInFront(None);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn arrange_in_front() {}
