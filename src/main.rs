#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use futures::StreamExt as _;
use havasu_ui::gpui::{AppContext as _, Entity, QuitMode};
use polyhedron_launcher::{Windows, backend::Backend, look::Look};
use std::{cell::OnceCell, rc::Rc};

fn main() {
    let (backend, mut events) = match Backend::start(std::env::args().skip(1)) {
        Ok(started) => started,
        Err(error) => {
            eprintln!("polyhedron: {error:#}");
            std::process::exit(1);
        }
    };

    let started: Rc<OnceCell<Entity<Windows>>> = Rc::default();
    let launch = {
        let started = started.clone();
        move |cx: &mut havasu_ui::gpui::App| {
            // Games and Prism's own windows can outlive the ones of this program, and Prism knows
            // when all of them are closed. This program ends when Prism does.
            cx.set_quit_mode(QuitMode::Explicit);
            Look::load(std::env::args().skip(1), cx);

            let windows = cx.new(|_| Windows::new(backend));
            Windows::listen(&windows, cx);
            _ = started.set(windows.clone());
            cx.on_window_closed({
                let windows = windows.clone();
                move |cx, id| windows.update(cx, |windows, cx| windows.closed(id, cx))
            })
            .detach();

            cx.spawn(async move |cx| {
                while let Some(event) = events.next().await {
                    windows.update(cx, |windows, cx| windows.handle(event, cx));
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    };
    havasu_ui::run_reopenable(launch, move |cx| {
        if let Some(windows) = started.get() {
            windows.update(cx, |windows, _| windows.reopen());
        }
    });
}
