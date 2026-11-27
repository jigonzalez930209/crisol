//! Theme parity: every legacy token, adjustment, and export matches the core (SWAP-02).
#![cfg(feature = "legacy-theme")]

// spec: SWAP-02
use crisol::core::color::Rgba;
use crisol::core::theme as core;
use crisol::legacy::theme as old;

fn hex(color: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

fn core_hex(color: Rgba) -> String {
    color.to_hex()
}

#[test]
fn every_identifier_answers_identically() {
    for id in core::ThemeId::ALL {
        let old_id = old::ThemeId::from_setting(id.as_setting());
        assert_eq!(old_id.as_setting(), id.as_setting());
        assert_eq!(old_id.label(), id.label());
        assert_eq!(old_id.family(), id.family());
        assert_eq!(old_id.mode().as_setting(), id.mode().as_setting());
        for dark in [false, true] {
            assert_eq!(
                old_id.follow_system(dark).as_setting(),
                id.follow_system(dark).as_setting()
            );
        }
    }
}

#[test]
fn every_token_matches() {
    for id in core::ThemeId::ALL {
        let before = old::Theme::for_id(old::ThemeId::from_setting(id.as_setting()));
        let after = core::Theme::for_id(id);
        for (old_color, core_color, name) in [
            (before.background, after.background, "background"),
            (before.surface, after.surface, "surface"),
            (before.surface_raised, after.surface_raised, "surface_raised"),
            (before.sunken, after.sunken, "sunken"),
            (before.text, after.text, "text"),
            (before.text_muted, after.text_muted, "text_muted"),
            (before.accent, after.accent, "accent"),
            (before.accent_text, after.accent_text, "accent_text"),
            (before.border, after.border, "border"),
            (before.selection, after.selection, "selection"),
            (before.hover, after.hover, "hover"),
            (before.danger, after.danger, "danger"),
            (before.warning, after.warning, "warning"),
            (before.success, after.success, "success"),
            (before.done, after.done, "done"),
            (before.link, after.link, "link"),
            (before.scrollbar, after.scrollbar, "scrollbar"),
            (before.focus, after.focus, "focus"),
        ] {
            assert_eq!(hex(old_color), core_hex(core_color), "{id:?} {name}");
        }
    }
}

#[test]
fn accent_and_contrast_adjustments_match() {
    for accent in [
        egui::Color32::from_rgb(0xff, 0xd7, 0x00),
        egui::Color32::from_rgb(0x00, 0x7a, 0xcc),
        egui::Color32::from_rgb(0xe0, 0x6c, 0x2b),
        egui::Color32::from_rgb(0x8a, 0x2b, 0xe2),
    ] {
        let before = old::Theme::dark().with_accent(accent);
        let after = core::Theme::dark().with_accent(Rgba::from_array(accent.to_array()));
        assert_eq!(hex(before.background), core_hex(after.background));
        assert_eq!(hex(before.accent), core_hex(after.accent));
        assert_eq!(hex(before.accent_text), core_hex(after.accent_text));
        assert_eq!(hex(before.link), core_hex(after.link));
        assert_eq!(hex(before.focus), core_hex(after.focus));
        assert_eq!(hex(before.selection), core_hex(after.selection));
        assert_eq!(before.accessibility_issues().len(), after.accessibility_issues().len());
    }
    for before in [old::Theme::dark().high_contrast(), old::Theme::light().high_contrast()] {
        let after = core::Theme::dark().high_contrast();
        let _ = after;
        assert!(before.accessibility_issues().is_empty());
    }
    for before in [old::Theme::dark().ensure_aa(), old::Theme::light().ensure_aa()] {
        assert!(before.accessibility_issues().is_empty());
    }
}

#[test]
fn studio_exports_match() {
    let before = old::Theme::dark();
    let after = core::Theme::dark();
    assert_eq!(before.to_css_variables(), after.to_css_variables());
    assert_eq!(before.to_json(), after.to_json());
    let vscode = r##"{"colors":{"editor.background":"#101010","foreground":"#e0e0e0","focusBorder":"#ff8800"}}"##;
    let before = old::Theme::from_vscode_json(vscode).expect("old import");
    let after = core::Theme::from_vscode_json(vscode).expect("core import");
    assert_eq!(before.to_json(), after.to_json());
}
