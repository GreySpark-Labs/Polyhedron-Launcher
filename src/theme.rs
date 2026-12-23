//! Colors, and the measures that several views share.
//!
//! The colors are those of the window that is being drawn, see [`prepare`].

use crate::look::{Accent, Look};
use havasu_ui::{
    Environment,
    gpui::{App, Hsla, Pixels, Rgba, Window, hsla, px, rgb, rgba},
};
use std::cell::Cell;

pub const SIDEBAR_WIDTH: Pixels = px(200.);

thread_local! {
    /// Whether the window is dark, and its accent color. Windows are drawn one after another, all
    /// on the same thread.
    static CURRENT: Cell<(bool, Accent)> = const { Cell::new((true, Accent::Green)) };
}

/// Makes the colors fit a window. Every window has to do this before it draws anything.
pub fn prepare(window: &Window, cx: &App) {
    CURRENT.set((Environment::of(window, cx).dark, Look::of(cx).accent));
}

fn is_dark() -> bool {
    CURRENT.get().0
}

/// Either of two colors with opacity, for dark and light windows.
fn either(dark: u32, light: u32) -> Rgba {
    rgba(if is_dark() { dark } else { light })
}

/// What the primary buttons and the selection are filled with.
pub fn accent() -> Rgba {
    CURRENT.get().1.color()
}

/// Icons on the background.
pub fn accent_icon() -> Rgba {
    CURRENT.get().1.icon(is_dark())
}

/// Icons on top of [`accent`].
pub fn on_accent() -> Rgba {
    CURRENT.get().1.on_color()
}

/// Longer text on top of [`accent`].
pub fn selected_text() -> Hsla {
    if on_accent() == rgb(0xffffff) {
        hsla(0., 0., 1., 1.)
    } else {
        hsla(0., 0., 0., 0.95)
    }
}

/// Text and plain icons. With less opacity, it is also what lines and hovered rows are drawn with.
pub fn text() -> Hsla {
    either(0xffffffff, 0x1d1d1fff).into()
}

pub fn destructive() -> Rgba {
    either(0xf0616dff, 0xd0283aff)
}

/// What the button that stops the game is filled with.
pub fn destructive_fill() -> Rgba {
    rgb(0xf0616d)
}

pub fn library_background() -> Rgba {
    either(0x222222ff, 0xf5f5f7ff)
}

/// Lets some of the desktop through, if that is blurred.
pub fn sidebar_background(is_blurred: bool) -> Rgba {
    if is_blurred {
        either(0x151515c4, 0xececf0e0)
    } else {
        either(0x181818f5, 0xe9e9edf5)
    }
}

pub fn divider() -> Rgba {
    either(0x323232ff, 0xd8d8dcff)
}

pub fn group_line() -> Rgba {
    either(0x5a5a5aff, 0xc6c6cbff)
}

pub fn secondary_text() -> Rgba {
    either(0x989898ff, 0x6c6c72ff)
}

/// On the sidebar, less important text lets the background through.
pub fn sidebar_secondary_text() -> Rgba {
    either(0xffffff85, 0x00000094)
}

pub fn sidebar_details_text() -> Rgba {
    either(0xffffff66, 0x00000080)
}

/// The surface of settings and short lists.
pub fn card() -> Rgba {
    either(0xffffff0d, 0xffffffff)
}

pub fn card_line() -> Rgba {
    either(0xffffff14, 0x00000014)
}

/// Something that content is put into, such as an empty checkbox.
pub fn well() -> Rgba {
    either(0x00000033, 0xffffffff)
}

/// What the lines of a log are on.
pub fn log_background() -> Rgba {
    either(0x00000040, 0xffffffff)
}

/// The tint of a dialog's glass. Text has to stay readable on top of whatever is below.
pub fn dialog() -> Rgba {
    either(0x232323e0, 0xf6f6f8e6)
}

/// The tint of a button that has to stand out from the accent color, which it covers in part.
pub fn covering() -> Rgba {
    either(0x2b2b2be6, 0xf6f6f8f0)
}

/// The tint of the glass behind the head of a player.
pub fn portrait() -> Rgba {
    let (base, accent) = (either(0x3a3a3a99, 0xe4e4e899), accent());
    let mix = |base: f32, accent: f32| base + (accent - base) * 0.15;
    Rgba {
        r: mix(base.r, accent.r),
        g: mix(base.g, accent.g),
        b: mix(base.b, accent.b),
        a: base.a,
    }
}

pub fn warning() -> Rgba {
    either(0xf2c14eff, 0x9a6400ff)
}
