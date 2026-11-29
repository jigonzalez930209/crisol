use super::*;

impl ViewerRegistry {
    pub(super) fn hex(&mut self, ui: &mut Ui, file: &ViewerFile) -> Option<ViewerEvent> {
        // A hex dump is O(bytes); rendering all of a 64 MiB file every frame froze the
        // UI. Show a bounded prefix and say so.
        const MAX_HEX_BYTES: usize = 64 * 1024;
        let mut text = String::new();
        for (index, chunk) in file.bytes[..file.bytes.len().min(MAX_HEX_BYTES)].chunks(16).enumerate() {
            text.push_str(&format!("{:08x}  ", index * 16));
            for byte in chunk {
                text.push_str(&format!("{byte:02x} "));
            }
            for _ in chunk.len()..16 {
                text.push_str("   ");
            }
            text.push_str(" |");
            for byte in chunk {
                text.push(if byte.is_ascii_graphic() || *byte == b' ' {
                    char::from(*byte)
                } else {
                    '.'
                });
            }
            text.push_str("|\n");
        }
        if file.bytes.len() > MAX_HEX_BYTES {
            text.push_str(&format!(
                "\n… {} more bytes not shown\n",
                file.bytes.len() - MAX_HEX_BYTES
            ));
        }
        ScrollArea::both().show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .monospace()
                    .size(crisol_ui_kit::style::get(ui.ctx()).font_size(11.0)),
            );
        });
        None
    }

    pub(super) fn markdown(&mut self, ui: &mut Ui, file: &ViewerFile) -> Option<ViewerEvent> {
        let text = file.text().unwrap_or_default();
        let mut heading = None::<u8>;
        let mut paragraph = String::new();
        let mut code = false;
        let flush = |ui: &mut Ui, heading: Option<u8>, paragraph: &mut String, code: bool| {
            if paragraph.trim().is_empty() {
                paragraph.clear();
                return;
            }
            let text = std::mem::take(paragraph);
            if code {
                ui.label(
                    RichText::new(text)
                        .monospace()
                        .size(crisol_ui_kit::style::get(ui.ctx()).font_size(11.5)),
                );
            } else {
                let mut rich = RichText::new(text);
                if let Some(level) = heading {
                    rich = rich
                        .strong()
                        .size(crisol_ui_kit::style::get(ui.ctx()).font_size(match level {
                            1 => 20.0,
                            2 => 17.0,
                            _ => 15.0,
                        }));
                }
                ui.label(rich);
            }
        };
        for event in pulldown_cmark::Parser::new(text) {
            match event {
                pulldown_cmark::Event::Start(pulldown_cmark::Tag::Heading { level, .. }) => {
                    flush(ui, heading, &mut paragraph, code);
                    heading = Some(level as u8);
                }
                pulldown_cmark::Event::End(pulldown_cmark::TagEnd::Heading(_)) => {
                    flush(ui, heading, &mut paragraph, code);
                    heading = None;
                }
                pulldown_cmark::Event::Start(pulldown_cmark::Tag::CodeBlock(_)) => {
                    flush(ui, heading, &mut paragraph, code);
                    code = true;
                }
                pulldown_cmark::Event::End(pulldown_cmark::TagEnd::CodeBlock) => {
                    flush(ui, heading, &mut paragraph, code);
                    code = false;
                }
                pulldown_cmark::Event::Text(text) => paragraph.push_str(&text),
                pulldown_cmark::Event::Code(text) => {
                    paragraph.push('`');
                    paragraph.push_str(&text);
                    paragraph.push('`');
                }
                pulldown_cmark::Event::SoftBreak | pulldown_cmark::Event::HardBreak => {
                    flush(ui, heading, &mut paragraph, code);
                }
                pulldown_cmark::Event::End(pulldown_cmark::TagEnd::Paragraph) => {
                    flush(ui, heading, &mut paragraph, code);
                }
                _ => {}
            }
        }
        flush(ui, heading, &mut paragraph, code);
        None
    }

    pub(super) fn logs(&mut self, ui: &mut Ui, file: &ViewerFile) -> Option<ViewerEvent> {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.log_level, LogLevel::All, "All");
            ui.selectable_value(&mut self.log_level, LogLevel::Warning, "Warnings");
            ui.selectable_value(&mut self.log_level, LogLevel::Error, "Errors");
        });
        let text = file.text().unwrap_or_default();
        ScrollArea::both().show(ui, |ui| {
            for line in text.lines() {
                let level = line_level(line);
                let visible = match self.log_level {
                    LogLevel::All => true,
                    LogLevel::Warning => matches!(level, Some(LogLevel::Warning | LogLevel::Error)),
                    LogLevel::Error => level == Some(LogLevel::Error),
                };
                if !visible {
                    continue;
                }
                let color = match level {
                    Some(LogLevel::Error) => ui.visuals().error_fg_color,
                    Some(LogLevel::Warning) => ui.visuals().warn_fg_color,
                    _ => ui.visuals().text_color(),
                };
                ui.label(
                    RichText::new(line)
                        .monospace()
                        .size(crisol_ui_kit::style::get(ui.ctx()).font_size(11.0))
                        .color(color),
                );
            }
        });
        None
    }

    pub(super) fn mono(&mut self, ui: &mut Ui, file: &ViewerFile) -> Option<ViewerEvent> {
        let text = file.text().unwrap_or_default();
        ScrollArea::both().show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .monospace()
                    .size(crisol_ui_kit::style::get(ui.ctx()).font_size(11.5)),
            );
        });
        None
    }
}
