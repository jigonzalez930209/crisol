//! Metrics parity: every 0.1.3 size token is unchanged (SWAP-02).
#![cfg(feature = "legacy-metrics")]

// spec: SWAP-02
use crisol::core::metrics as core;
use crisol::legacy::metrics as old;

#[test]
fn every_size_token_matches() {
    for (name, old, new) in [
        ("ICON_SMALL", old::ICON_SMALL, core::ICON_SMALL),
        ("ICON_MEDIUM", old::ICON_MEDIUM, core::ICON_MEDIUM),
        ("ICON_LARGE", old::ICON_LARGE, core::ICON_LARGE),
        ("TITLE_HEIGHT", old::TITLE_HEIGHT, core::TITLE_HEIGHT),
        ("TAB_HEIGHT", old::TAB_HEIGHT, core::TAB_HEIGHT),
        ("TAB_STRIP_PADDING", old::TAB_STRIP_PADDING, core::TAB_STRIP_PADDING),
        ("STATUS_HEIGHT", old::STATUS_HEIGHT, core::STATUS_HEIGHT),
        ("TREE_ROW_HEIGHT", old::TREE_ROW_HEIGHT, core::TREE_ROW_HEIGHT),
        ("TREE_INDENT", old::TREE_INDENT, core::TREE_INDENT),
        ("CHEVRON_SIZE", old::CHEVRON_SIZE, core::CHEVRON_SIZE),
        ("SIDEBAR_WIDTH", old::SIDEBAR_WIDTH, core::SIDEBAR_WIDTH),
        ("ACTION_BUTTON", old::ACTION_BUTTON, core::ACTION_BUTTON),
        ("TOOL_BUTTON", old::TOOL_BUTTON, core::TOOL_BUTTON),
        ("SMALL_BUTTON", old::SMALL_BUTTON, core::SMALL_BUTTON),
        (
            "WINDOW_BUTTON_WIDTH",
            old::WINDOW_BUTTON_WIDTH,
            core::WINDOW_BUTTON_WIDTH,
        ),
        (
            "WINDOW_BUTTON_HEIGHT",
            old::WINDOW_BUTTON_HEIGHT,
            core::WINDOW_BUTTON_HEIGHT,
        ),
        ("CONTROL_HEIGHT", old::CONTROL_HEIGHT, core::CONTROL_HEIGHT),
        ("MENU_ROW_HEIGHT", old::MENU_ROW_HEIGHT, core::MENU_ROW_HEIGHT),
        ("LIST_ROW_HEIGHT", old::LIST_ROW_HEIGHT, core::LIST_ROW_HEIGHT),
        ("RESIZE_EDGE", old::RESIZE_EDGE, core::RESIZE_EDGE),
    ] {
        assert_eq!(old.to_bits(), new.to_bits(), "{name}");
    }
}
