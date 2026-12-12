use super::*;

fn frame(ctx: &Context, state: &mut PaletteState, key: Option<Key>) -> Option<u8> {
    let events = key.map(|key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let input = egui::RawInput {
        events: events.into_iter().collect(),
        ..egui::RawInput::default()
    };
    let item = |label: &str, value| PaletteItem {
        label: label.to_owned(),
        detail: String::new(),
        value,
    };
    let items = [item("One", 1), item("Two", 2), item("Three", 3)];
    let labels = PaletteLabels {
        title: "Palette",
        hint: "",
        empty: "",
        close: "Close",
    };
    let mut chosen = None;
    let mut output = ctx.run_ui(input, |ui| chosen = show_palette(ui.ctx(), state, labels, &items));
    output.textures_delta.clear();
    chosen
}

#[test]
fn arrows_move_the_highlight_that_enter_runs() {
    let ctx = Context::default();
    let mut state = PaletteState::default();
    state.open();
    frame(&ctx, &mut state, None);
    for key in [Key::ArrowDown, Key::ArrowDown, Key::ArrowDown, Key::ArrowUp] {
        frame(&ctx, &mut state, Some(key));
    }
    assert_eq!(frame(&ctx, &mut state, Some(Key::Enter)), Some(2));
}
