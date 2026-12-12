use super::*;
use crate::runtime::HostAction;
use crate::spec::HostSpec;

#[test]
fn a_title_action_reaches_the_window() {
    let ctx = egui::Context::default();
    let spec = HostSpec::default();
    let mut app = HostApp {
        title: spec.window.title.clone(),
        theme: ThemeState::new(&ctx, crisol::ThemeId::from_setting("github-dark"), false),
        host: Host::new(spec).expect("host"),
        on_event: None,
        on_frame: None,
    };
    app.host.actions().push(HostAction::SetTitle("Renamed".to_owned()));
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let _ = app.host.apply_actions();
        app.sync_title(ui.ctx());
    });
    output.textures_delta.clear();
    let sent = output.viewport_output.values().any(|viewport| {
        viewport
            .commands
            .iter()
            .any(|command| matches!(command, egui::ViewportCommand::Title(title) if title == "Renamed"))
    });
    assert!(sent);
}
