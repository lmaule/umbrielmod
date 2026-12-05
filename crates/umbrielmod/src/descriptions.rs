//! One-line explanations shown under settings, condensed from the Umbriel
//! docs at docs.noctalia.dev/umbriel/ (checked 2026-12-05).

pub fn get(path: &str) -> Option<&'static str> {
    DESCRIPTIONS
        .binary_search_by(|(p, _)| p.cmp(&path))
        .ok()
        .map(|i| DESCRIPTIONS[i].1)
}

/// Sorted by path.
const DESCRIPTIONS: &[(&str, &str)] = &[
    (
        "animation.border.curve",
        "Easing or spring curve for focus-border colour changes",
    ),
    (
        "animation.border.duration_ms",
        "Length of the animation for focus-border colour changes, for non-spring curves",
    ),
    (
        "animation.border.effect",
        "Custom animation preset for focus-border colour changes",
    ),
    (
        "animation.border.enabled",
        "Turns the animation for focus-border colour changes on or off",
    ),
    ("animation.curve", "Default easing curve for transitions"),
    (
        "animation.dialogs.curve",
        "Easing or spring curve for the dialog shade",
    ),
    (
        "animation.dialogs.dim",
        "Sets the opacity of the shade over a window with an attached dialog",
    ),
    (
        "animation.dialogs.duration_ms",
        "Length of the animation for the dialog shade, for non-spring curves",
    ),
    (
        "animation.dialogs.effect",
        "Custom animation preset for the dialog shade",
    ),
    (
        "animation.dialogs.enabled",
        "Turns the animation for the dialog shade on or off",
    ),
    (
        "animation.dim_unfocused.curve",
        "Easing or spring curve for unfocused-window opacity",
    ),
    (
        "animation.dim_unfocused.dim",
        "Sets the opacity multiplier applied to unfocused windows",
    ),
    (
        "animation.dim_unfocused.duration_ms",
        "Length of the animation for unfocused-window opacity, for non-spring curves",
    ),
    (
        "animation.dim_unfocused.effect",
        "Custom animation preset for unfocused-window opacity",
    ),
    (
        "animation.dim_unfocused.enabled",
        "Turns the animation for unfocused-window opacity on or off",
    ),
    (
        "animation.duration_ms",
        "Default duration in milliseconds for non-spring curves",
    ),
    ("animation.enabled", "Master switch for every transition"),
    (
        "animation.layers.curve",
        "Easing or spring curve for layer-shell surfaces",
    ),
    (
        "animation.layers.duration_ms",
        "Length of the animation for layer-shell surfaces, for non-spring curves",
    ),
    (
        "animation.layers.effect",
        "Custom animation preset for layer-shell surfaces",
    ),
    (
        "animation.layers.enabled",
        "Turns the animation for layer-shell surfaces on or off",
    ),
    (
        "animation.overview.curve",
        "Easing or spring curve for the overview",
    ),
    (
        "animation.overview.duration_ms",
        "Length of the animation for the overview, for non-spring curves",
    ),
    (
        "animation.overview.effect",
        "Custom animation preset for the overview",
    ),
    (
        "animation.overview.enabled",
        "Turns the animation for the overview on or off",
    ),
    (
        "animation.scratchpad.blur",
        "Blurs the backdrop behind a visible scratchpad when blur is on",
    ),
    (
        "animation.scratchpad.curve",
        "Easing or spring curve for the scratchpad",
    ),
    (
        "animation.scratchpad.dim",
        "Sets the opacity of the black layer behind a visible scratchpad",
    ),
    (
        "animation.scratchpad.duration_ms",
        "Length of the animation for the scratchpad, for non-spring curves",
    ),
    (
        "animation.scratchpad.effect",
        "Custom animation preset for the scratchpad",
    ),
    (
        "animation.scratchpad.enabled",
        "Turns the animation for the scratchpad on or off",
    ),
    (
        "animation.windows_drag.coupling",
        "Sets rigidity between neighboring points; low values feel jelly-like",
    ),
    (
        "animation.windows_drag.damping",
        "Sets how quickly the drag wobble decays; low values stay springy",
    ),
    (
        "animation.windows_drag.max_displacement_px",
        "Caps how far the sheet can move, in logical pixels",
    ),
    (
        "animation.windows_drag.physics",
        "Enables elastic drag physics for windows being dragged",
    ),
    (
        "animation.windows_drag.pointer_response",
        "Sets how far pointer motion bends the sheet; 0 keeps the window rigid",
    ),
    (
        "animation.windows_drag.settle_after_pause_s",
        "Sets the rendering pause after which the sheet snaps back to rest",
    ),
    (
        "animation.windows_drag.stiffness",
        "Sets how strongly each point of the dragged sheet returns to rest",
    ),
    (
        "animation.windows_in.curve",
        "Easing or spring curve for window opening",
    ),
    (
        "animation.windows_in.duration_ms",
        "Length of the animation for window opening, for non-spring curves",
    ),
    (
        "animation.windows_in.effect",
        "Custom animation preset for window opening",
    ),
    (
        "animation.windows_in.enabled",
        "Turns the animation for window opening on or off",
    ),
    (
        "animation.windows_in.scale",
        "Sets the scale a popin window grows from",
    ),
    (
        "animation.windows_in.style",
        "Sets the opening look: popin, zoom, slide, fade, or none",
    ),
    (
        "animation.windows_move.curve",
        "Easing or spring curve for window movement",
    ),
    (
        "animation.windows_move.duration_ms",
        "Length of the animation for window movement, for non-spring curves",
    ),
    (
        "animation.windows_move.effect",
        "Custom animation preset for window movement",
    ),
    (
        "animation.windows_move.enabled",
        "Turns the animation for window movement on or off",
    ),
    (
        "animation.windows_opacity.curve",
        "Easing or spring curve for focus fades",
    ),
    (
        "animation.windows_opacity.duration_ms",
        "Length of the animation for focus fades, for non-spring curves",
    ),
    (
        "animation.windows_opacity.effect",
        "Custom animation preset for focus fades",
    ),
    (
        "animation.windows_opacity.enabled",
        "Turns the animation for focus fades on or off",
    ),
    (
        "animation.windows_out.curve",
        "Easing or spring curve for window closing",
    ),
    (
        "animation.windows_out.duration_ms",
        "Length of the animation for window closing, for non-spring curves",
    ),
    (
        "animation.windows_out.effect",
        "Custom animation preset for window closing",
    ),
    (
        "animation.windows_out.enabled",
        "Turns the animation for window closing on or off",
    ),
    (
        "animation.windows_out.scale",
        "Sets the scale a popin window shrinks toward when closing",
    ),
    (
        "animation.windows_out.style",
        "Sets the closing look: fade, slide, popin, or zoom",
    ),
    (
        "animation.windows_resize.curve",
        "Easing or spring curve for window resizing",
    ),
    (
        "animation.windows_resize.duration_ms",
        "Length of the animation for window resizing, for non-spring curves",
    ),
    (
        "animation.windows_resize.effect",
        "Custom animation preset for window resizing",
    ),
    (
        "animation.windows_resize.enabled",
        "Turns the animation for window resizing on or off",
    ),
    (
        "animation.workspaces.curve",
        "Easing or spring curve for workspace switching",
    ),
    (
        "animation.workspaces.duration_ms",
        "Length of the animation for workspace switching, for non-spring curves",
    ),
    (
        "animation.workspaces.effect",
        "Custom animation preset for workspace switching",
    ),
    (
        "animation.workspaces.enabled",
        "Turns the animation for workspace switching on or off",
    ),
    (
        "animation.workspaces.style",
        "Chooses the workspace transition: slide or reveal",
    ),
    (
        "appearance.blur.brightness",
        "Brightness multiplier for blur, from 0.0 to 2.0",
    ),
    (
        "appearance.blur.client_requests",
        "Whether to honor blur regions that clients request for their surfaces",
    ),
    (
        "appearance.blur.contrast",
        "Contrast multiplier for blur, from 0.0 to 2.0",
    ),
    ("appearance.blur.enabled", "Master switch for blur rendering"),
    ("appearance.blur.noise", "Noise overlay strength, from 0.0 to 1.0"),
    (
        "appearance.blur.optimized",
        "Shares one cached background blur across surfaces on an output",
    ),
    ("appearance.blur.passes", "Number of blur passes, from 0 to 8"),
    ("appearance.blur.radius", "Blur radius, from 0 to 100"),
    (
        "appearance.blur.saturation",
        "Saturation multiplier for blur, from 0.0 to 2.0",
    ),
    ("appearance.border_width", "Inner border width in logical pixels"),
    (
        "appearance.corner_radius",
        "Corner radius of the decorated window; 0 keeps it square",
    ),
    (
        "appearance.drag_opacity",
        "Window opacity while it is being dragged",
    ),
    (
        "appearance.opaque_fullscreen",
        "Draws fullscreen windows over the backdrop and ignores rule opacity",
    ),
    (
        "appearance.outer_border_width",
        "Outer ring width in logical pixels",
    ),
    (
        "appearance.prefer_no_csd",
        "Asks applications to leave window decorations to Umbriel",
    ),
    (
        "appearance.shadow.enabled",
        "Draws shadows behind tiled and floating windows",
    ),
    (
        "appearance.shadow.offset_x",
        "Horizontal shadow offset, from -200 to 200",
    ),
    (
        "appearance.shadow.offset_y",
        "Vertical shadow offset, from -200 to 200",
    ),
    (
        "appearance.shadow.softness",
        "Blur softness of shadows, from 0 to 200",
    ),
    (
        "colors.accent_primary",
        "Color for titles, key chords, and primary emphasis",
    ),
    (
        "colors.accent_secondary",
        "Color for secondary emphasis and group headings",
    ),
    (
        "colors.backdrop",
        "Fullscreen background color and the emergency lock blank’s colour",
    ),
    (
        "colors.background",
        "Background color for Umbriel panels and banners",
    ),
    (
        "colors.border.focused",
        "Inner border color for the focused window",
    ),
    ("colors.border.outer", "Color of the optional outer border"),
    (
        "colors.border.unfocused",
        "Inner border color for unfocused windows",
    ),
    ("colors.error", "Color for error text and confirmation borders"),
    (
        "colors.insert_hint",
        "Color of the drop-target preview while dragging",
    ),
    (
        "colors.overview.background_tint",
        "Tint applied over the desktop behind the overview",
    ),
    ("colors.overview.badge", "Color of the shortcut badge"),
    (
        "colors.overview.workspace_background",
        "Background behind each workspace preview",
    ),
    ("colors.shadow", "Color of window shadows"),
    ("colors.text_muted", "Color for secondary help and status text"),
    ("colors.text_primary", "Color for primary text"),
    ("colors.warning", "Color for warning text and borders"),
    (
        "drm.ignored_devices",
        "Card or render-node paths Umbriel leaves unopened",
    ),
    (
        "drm.ignored_pci_addresses",
        "PCI addresses of GPUs Umbriel leaves unopened",
    ),
    (
        "effects.border",
        "Border preset or pool for the focused window and eligible unfocused windows",
    ),
    (
        "effects.border_unfocused",
        "Lets border effects draw on eligible windows without focus",
    ),
    (
        "effects.cursor",
        "Cursor preset or pool, shared across all outputs",
    ),
    (
        "effects.in_capture",
        "Includes window, screen, and cursor effects in screen captures",
    ),
    (
        "effects.max_fps",
        "Frame cap from 0 to 240 for effect-only frames; 0 follows refresh rate",
    ),
    ("effects.screen", "Screen preset or pool applied to every output"),
    (
        "effects.screen_cast",
        "Screen preset used on an output while a client captures it whole",
    ),
    ("effects.window", "Window preset or pool applied to every window"),
    ("events.lid_close", "Command run when the laptop lid closes"),
    ("events.lid_open", "Command run when the laptop lid opens"),
    (
        "general.attach_modal_dialogs",
        "Attaches modal dialogs to their parent so they follow it",
    ),
    (
        "general.autostart",
        "Commands started once with the session; changes need a restart",
    ),
    (
        "general.focus_on_activate",
        "Lets app activation requests focus and reveal the target window",
    ),
    (
        "general.honor_restored_maximize",
        "Honors maximize requests made while a window is opening",
    ),
    ("general.mod_key", "Modifier that \"Mod\" stands for in keybinds"),
    (
        "general.nvidia_sync_workaround",
        "Waits for GPU completion on NVIDIA outputs without explicit sync",
    ),
    (
        "general.show_cheatsheet",
        "Shows the keybind cheatsheet when Umbriel starts",
    ),
    (
        "general.xwayland",
        "Starts Xwayland on demand for X11 apps; changes need a restart",
    ),
    (
        "general.xwayland_native_resolution",
        "Shows X11 apps the physical resolution for sharper scaled output",
    ),
    (
        "general.xwayland_primary_output",
        "Monitor published as the X11 primary; empty leaves it unmanaged",
    ),
    (
        "general.xwayland_xsettings",
        "Tells X11 apps the interface scale and cursor theme via XSETTINGS",
    ),
    (
        "input.keyboard.layout",
        "Comma-separated XKB layouts; empty uses the system keymap",
    ),
    ("input.keyboard.model", "XKB keyboard model"),
    (
        "input.keyboard.numlock_toggle",
        "Sets the initial NumLock state for the first keyboard",
    ),
    (
        "input.keyboard.options",
        "XKB options, such as caps:escape or compose:ralt",
    ),
    (
        "input.keyboard.repeat_delay",
        "Milliseconds a key must be held before it starts repeating",
    ),
    (
        "input.keyboard.repeat_rate",
        "Key repeats per second, from 0 to 1000; 0 disables repeat",
    ),
    (
        "input.keyboard.track_layout",
        "Keeps one layout per session, or remembers a layout per window",
    ),
    ("input.keyboard.variant", "XKB variants, one per layout"),
    (
        "input.middle_click_paste",
        "When off, disables primary-selection paste, including Shift+Insert",
    ),
    (
        "input.mouse.accel_profile",
        "Sets acceleration to flat, adaptive, or a custom libinput curve",
    ),
    (
        "input.mouse.left_handed",
        "Swaps the primary and secondary buttons",
    ),
    ("input.mouse.natural_scroll", "Reverses the mouse wheel direction"),
    (
        "input.mouse.scroll_button",
        "Scrolls by moving the mouse while a chosen button is held",
    ),
    (
        "input.mouse.scroll_button_lock",
        "Makes button scrolling toggle on a press instead of requiring a hold",
    ),
    (
        "input.mouse.scroll_factor",
        "Multiplies wheel scrolling, overall or per axis",
    ),
    ("input.mouse.sensitivity", "Sets pointer speed from -1.0 to 1.0"),
    (
        "input.tablet.calibration_matrix",
        "Passes a six-number calibration matrix to libinput",
    ),
    ("input.tablet.enabled", "Enables tablet and pad input"),
    ("input.tablet.left_handed", "Flips the tablet orientation"),
    (
        "input.tablet.map_to_focused_output",
        "Maps the tablet to whichever output has keyboard focus",
    ),
    (
        "input.tablet.map_to_focused_window",
        "Maps the tablet area to the focused window",
    ),
    (
        "input.tablet.map_to_output",
        "Confines the tablet to a named connector or monitor",
    ),
    ("input.touch.enabled", "Enables or disables touchscreen input"),
    (
        "input.touch.map_to_output",
        "Confines touch input to a named connector or monitor",
    ),
    (
        "input.touchpad.accel_profile",
        "Sets acceleration to flat, adaptive, or a custom curve",
    ),
    (
        "input.touchpad.click_method",
        "Sets click style to button areas or clickfinger",
    ),
    (
        "input.touchpad.disable_on_external_mouse",
        "Ignores the touchpad while an external mouse is connected",
    ),
    (
        "input.touchpad.disable_while_typing",
        "Ignores the touchpad while you type",
    ),
    (
        "input.touchpad.drag_lock",
        "Sets when a tap-and-drag ends: off, after a timeout, or sticky",
    ),
    ("input.touchpad.enabled", "Enables or disables touchpad input"),
    (
        "input.touchpad.left_handed",
        "Swaps the primary and secondary buttons",
    ),
    (
        "input.touchpad.natural_scroll",
        "Reverses scroll and three-finger gesture direction",
    ),
    (
        "input.touchpad.scroll_factor",
        "Multiplies application scrolling, overall or per axis",
    ),
    (
        "input.touchpad.scroll_method",
        "Sets scrolling to two-finger, edge, or none",
    ),
    (
        "input.touchpad.sensitivity",
        "Sets pointer speed from -1.0 to 1.0",
    ),
    ("input.touchpad.tap", "Turns tap to click on or off"),
    (
        "input.touchpad.tap_and_drag",
        "Keeps dragging after a tap if the finger stays down and moves",
    ),
    (
        "input.touchpad.tap_button_map",
        "Sets which buttons one-, two-, and three-finger taps trigger",
    ),
    (
        "layout.client_maximize",
        "Chooses whether a window’s maximize button uses layout maximize or fills the edges",
    ),
    (
        "layout.extent_presets",
        "Lists the fractions that extent cycle actions step through",
    ),
    ("layout.gap", "Sets the gap between windows in logical pixels"),
    (
        "layout.mode",
        "Sets the layout for every workspace: scrolling, dwindle, master, or stacking",
    ),
    (
        "layout.new_exits_fullscreen",
        "Picks which arriving window kinds take a fullscreen window out of fullscreen",
    ),
    (
        "layout.struts.bottom",
        "Reserves extra space on the bottom; negative values let windows extend beneath it",
    ),
    (
        "layout.struts.left",
        "Reserves extra space on the left; negative values let windows extend beneath it",
    ),
    (
        "layout.struts.right",
        "Reserves extra space on the right; negative values let windows extend beneath it",
    ),
    (
        "layout.struts.top",
        "Reserves extra space on the top; negative values let windows extend beneath it",
    ),
    (
        "screencast.disable_dynamic_confirmation",
        "Applies set and follow actions without asking for confirmation first",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn sorted() {
        assert!(super::DESCRIPTIONS.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
