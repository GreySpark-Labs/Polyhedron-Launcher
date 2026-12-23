//! Prism Launcher with a liquid glass interface.
//!
//! Prism itself runs as another process, see [`backend`]. This one draws its windows.

pub mod backend;
mod browse;
mod catalog;
mod chooser;
pub mod desktop;
mod editor;
mod form;
pub mod icons;
mod library;
pub mod look;
pub mod menu_bar;
mod page;
mod preferences;
mod prompt;
mod rich_text;
mod sheet;
mod sidebar;
pub mod theme;
mod view;
mod windows;

pub use view::{Launcher, MenuPlace};
pub use windows::{Kind, Windows};
