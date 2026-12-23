// SPDX-License-Identifier: GPL-3.0-only
#pragma once

#include <QtGlobal>

/// Lets another program take the focus. macOS refuses otherwise.
void yieldActivation(int process);

/// Makes sure that nobody sees or clicks a window that only exists for the dialogs that belong to it. macOS shows
/// it along with them, whether it is hidden or not. `view` is the window's NSView.
void concealWindow(quintptr view);

/// Takes that window off the screen again, unless a dialog still needs it.
void removeConcealedWindow(quintptr view);
