use crate::app::{Companion, Page};
use crate::picking::ReviewTarget;
use eframe::egui;
use rl_protocol::*;
impl Companion {
    pub fn maps(&mut self, ui: &mut egui::Ui) {
        self.targets.heading(ui, "maps.title", "Map library");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.online_maps, false, "Installed")
                .review(&self.targets, "maps.installed", "Installed maps", "tab");
            ui.selectable_value(&mut self.online_maps, true, "Discover")
                .review(&self.targets, "maps.discover", "Discover maps", "tab");
            ui.separator();
            let label = ui.label("Search maps");
            ui.text_edit_singleline(&mut self.search)
                .review(&self.targets, "maps.search", "Search maps", "textbox")
                .labelled_by(label.id);
        });
        self.draft_panel(ui);
        if self.online_maps {
            if ui
                .button("Refresh permitted catalogs")
                .review(
                    &self.targets,
                    "maps.catalog.refresh",
                    "Refresh permitted catalogs",
                    "button",
                )
                .clicked()
            {
                self.send(AppCommand::RefreshCatalog);
            }
            ui.small("Catalog maps download from their listed source. Files that require a provider webpage can be downloaded there and imported.");
            let needle = self.search.to_lowercase();
            let entries: Vec<_> = self
                .view
                .catalog
                .iter()
                .filter(|m| {
                    format!("{} {}", m.name, m.author)
                        .to_lowercase()
                        .contains(&needle)
                })
                .cloned()
                .collect();
            egui::ScrollArea::vertical().show_rows(ui, 120.0, entries.len(), |ui, range| {
                for i in range {
                    let m = &entries[i];
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            self.previews.show(ui, &m.preview_url);
                            ui.vertical(|ui| {
                                ui.strong(&m.name).review(
                                    &self.targets,
                                    format!("catalog.{}.title", m.id),
                                    m.name.as_str(),
                                    "heading",
                                );
                                ui.label(format!("by {}", m.author));
                                ui.add(egui::Label::new(&m.description).truncate());
                                if ui
                                    .add_enabled(
                                        self.view.room.is_none(),
                                        egui::Button::new("Download map"),
                                    )
                                    .review(
                                        &self.targets,
                                        format!("catalog.{}.download", m.id),
                                        format!("Download {}", m.name),
                                        "button",
                                    )
                                    .clicked()
                                {
                                    self.send(AppCommand::DownloadMap { entry: m.clone() });
                                }
                                ui.hyperlink_to("Source and attribution", &m.source_url)
                                    .review(
                                        &self.targets,
                                        format!("catalog.{}.source", m.id),
                                        "Source and attribution",
                                        "link",
                                    );
                            });
                        });
                    })
                    .response
                    .review(
                        &self.targets,
                        format!("catalog.{}.row", m.id),
                        m.name.as_str(),
                        "group",
                    );
                }
            });
        } else {
            self.import_form(ui);
            let needle = self.search.to_lowercase();
            let entries: Vec<_> = self
                .view
                .maps
                .iter()
                .filter(|m| {
                    format!("{} {}", m.name, m.author)
                        .to_lowercase()
                        .contains(&needle)
                })
                .cloned()
                .collect();
            let mut entries = entries;
            entries.sort_by_key(|m| (!m.favorite, !m.recent, m.name.to_lowercase()));
            let count = entries.len();
            let noun = if count == 1 { "map" } else { "maps" };
            ui.label(format!(
                "{count} cached {noun} · favorites and recent imports first"
            ));
            egui::ScrollArea::vertical().show_rows(ui, 75.0, entries.len(), |ui, range| {
                for i in range {
                    let m = &entries[i];
                    ui.horizontal(|ui| {
                        if ui
                            .button(if m.favorite { "★" } else { "☆" })
                            .on_hover_text("Favorite map")
                            .review(
                                &self.targets,
                                format!("map.{}.favorite", m.id),
                                format!("Favorite {}", m.name),
                                "button",
                            )
                            .clicked()
                        {
                            self.send(AppCommand::Favorite {
                                id: m.id.clone(),
                                expected: m.favorite,
                                favorite: !m.favorite,
                            });
                        }
                        ui.vertical(|ui| {
                            ui.strong(&m.name).review(
                                &self.targets,
                                format!("map.{}.title", m.id),
                                m.name.as_str(),
                                "heading",
                            );
                            ui.small(format!(
                                "{} · {:.1} MiB",
                                m.author,
                                m.bytes as f64 / (1024.0 * 1024.0)
                            ));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    self.view.room.is_none(),
                                    egui::Button::new("Remove cached copy"),
                                )
                                .review(
                                    &self.targets,
                                    format!("map.{}.remove", m.id),
                                    format!("Remove {}", m.name),
                                    "button",
                                )
                                .clicked()
                            {
                                self.send(AppCommand::RemoveMap { id: m.id.clone() });
                            }
                            if ui
                                .button("Host this map")
                                .review(
                                    &self.targets,
                                    format!("map.{}.host", m.id),
                                    format!("Host {}", m.name),
                                    "button",
                                )
                                .clicked()
                            {
                                self.selected_map = m.id.clone();
                                self.page = Page::Play;
                            }
                        });
                    })
                    .response
                    .review(
                        &self.targets,
                        format!("map.{}.row", m.id),
                        m.name.as_str(),
                        "group",
                    );
                    ui.separator();
                }
            });
        }
    }
}
