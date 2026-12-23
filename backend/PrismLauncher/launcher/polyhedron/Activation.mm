// SPDX-License-Identifier: GPL-3.0-only
#include "polyhedron/Activation.h"

#import <AppKit/AppKit.h>

void yieldActivation(int process)
{
    if (@available(macOS 14.0, *)) {
        if (auto* target = [NSRunningApplication runningApplicationWithProcessIdentifier:process]) {
            [NSApp yieldActivationToApplication:target];
        }
    }
}

void concealWindow(quintptr view)
{
    auto* window = [reinterpret_cast<NSView*>(view) window];
    window.alphaValue = 0;
    window.hasShadow = NO;
    window.ignoresMouseEvents = YES;
    window.excludedFromWindowsMenu = YES;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    // Mission Control and the keys that switch between windows leave it out, too.
    window.collectionBehavior = NSWindowCollectionBehaviorTransient | NSWindowCollectionBehaviorIgnoresCycle;
}

void removeConcealedWindow(quintptr view)
{
    auto* window = [reinterpret_cast<NSView*>(view) window];
    if (window.attachedSheet == nil && NSApp.modalWindow == nil) {
        [window orderOut:nil];
    }
}
