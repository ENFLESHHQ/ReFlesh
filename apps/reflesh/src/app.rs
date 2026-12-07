use std::collections::HashMap;
use std::path::Path;

use eframe::egui;
use reflesh_core::show::Command;
use reflesh_core::{AssetId, CueState};
use reflesh_session::{DisplayContent, Session};
use reflesh_ui::{OutputDecision, OutputPlan, fit_rect};

pub struct ReFleshApp {
    session: Session,
    output_plan: OutputPlan,
    notice: Option<String>,
    output_open: bool,
    textures: HashMap<AssetId, (egui::TextureHandle, egui::Vec2)>,
    status: String,
}

impl ReFleshApp {
    pub fn new(session: Session, output: OutputDecision) -> Self {
        Self {
            session,
            output_plan: output.plan,
            notice: output.warning,
            output_open: true,
            textures: HashMap::new(),
            status: String::new(),
        }
    }

    fn apply(&mut self, command: Command) {
        match self.session.apply(command) {
            Ok(_) => self.status.clear(),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn take_armed(&mut self) {
        if let Some(id) = self.session.state().armed() {
            self.apply(Command::Take(id));
        }
    }

    fn next(&mut self) {
        self.apply(Command::Next);
    }

    fn toggle_black(&mut self) {
        let black = !self.session.state().is_black();
        self.apply(Command::Black(black));
    }

    fn save(&mut self) {
        match self.session.save() {
            Ok(()) => self.status = "Projet sauvegardé".into(),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn arm_relative(&mut self, delta: isize) {
        let order = self.session.project().ordered_cues();
        if order.is_empty() {
            return;
        }
        let anchor = self
            .session
            .state()
            .armed()
            .or(self.session.state().current());
        let target = match anchor {
            None => 0,
            Some(id) => {
                let index = order.iter().position(|cue| *cue == id).unwrap_or(0);
                if delta >= 0 {
                    (index + 1).min(order.len() - 1)
                } else {
                    index.saturating_sub(1)
                }
            }
        };
        let id = order[target];
        self.apply(Command::Arm(id));
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let (down, up, take, next, black, save) = ctx.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowDown),
                input.key_pressed(egui::Key::ArrowUp),
                input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space),
                input.key_pressed(egui::Key::N),
                input.key_pressed(egui::Key::B),
                input.modifiers.command && input.key_pressed(egui::Key::S),
            )
        });
        if down {
            self.arm_relative(1);
        }
        if up {
            self.arm_relative(-1);
        }
        if take {
            self.take_armed();
        }
        if next {
            self.next();
        }
        if black {
            self.toggle_black();
        }
        if save {
            self.save();
        }
    }

    fn rundown_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Déroulé");
        let mut arm = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for instance in &self.session.project().instances {
                ui.label(egui::RichText::new(instance.name.as_str()).strong());
                for cue in &instance.cues {
                    let state = self.session.state().state_of(cue.id);
                    let selected = self.session.state().armed() == Some(cue.id)
                        || self.session.state().current() == Some(cue.id);
                    let label = format!("{}  [{}]", cue.name, state_label(state));
                    if ui.selectable_label(selected, label).clicked() {
                        arm = Some(cue.id);
                    }
                }
                ui.add_space(4.0);
            }
        });
        if let Some(id) = arm {
            self.apply(Command::Arm(id));
        }
    }

    fn program_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Prévisu / Programme");
        ui.horizontal(|ui| {
            if ui.button("Prendre").clicked() {
                self.take_armed();
            }
            if ui.button("Suivant").clicked() {
                self.next();
            }
            if ui.button("Noir").clicked() {
                self.toggle_black();
            }
        });
        ui.separator();
        ui.label(format!("Prévisu : {}", describe(&self.session.preview())));
        ui.label(format!("Programme : {}", describe(&self.session.program())));
        ui.separator();
        let program = self.session.program();
        ui.label("Programme");
        ui.allocate_ui(egui::Vec2::new(320.0, 180.0), |ui| {
            self.draw_content(ui, program);
        });
        let preview = self.session.preview();
        ui.label("Prévisu");
        ui.allocate_ui(egui::Vec2::new(320.0, 180.0), |ui| {
            self.draw_content(ui, preview);
        });
    }

    fn texture_for(
        &mut self,
        ctx: &egui::Context,
        asset: AssetId,
        path: &Path,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        if let Some((handle, size)) = self.textures.get(&asset) {
            return Some((handle.id(), *size));
        }
        let image = image::ImageReader::open(path).ok()?.decode().ok()?;
        let rgba = image.to_rgba8();
        let size = egui::Vec2::new(rgba.width() as f32, rgba.height() as f32);
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize],
            rgba.as_raw(),
        );
        let handle = ctx.load_texture(
            format!("asset-{asset:?}"),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        let id = handle.id();
        self.textures.insert(asset, (handle, size));
        Some((id, size))
    }

    fn draw_content(&mut self, ui: &mut egui::Ui, content: DisplayContent) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
        match content {
            DisplayContent::Black => {}
            DisplayContent::CueCard {
                title, subtitle, ..
            } => {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(title)
                                .size(48.0)
                                .color(egui::Color32::WHITE),
                        );
                        if let Some(subtitle) = subtitle {
                            ui.label(
                                egui::RichText::new(subtitle)
                                    .size(24.0)
                                    .color(egui::Color32::LIGHT_GRAY),
                            );
                        }
                    });
                });
            }
            DisplayContent::Image { asset, path, .. } => {
                if let Some((texture, size)) = self.texture_for(ui.ctx(), asset, &path) {
                    let fitted = fit_rect(size, rect);
                    ui.painter().image(
                        texture,
                        fitted,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                } else {
                    draw_error(ui, "Image illisible", &path);
                }
            }
            DisplayContent::MissingAsset { path, .. } => {
                draw_error(ui, "Asset manquant", &path);
            }
            DisplayContent::Unsupported { kind, .. } => {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{kind:?} — non pris en charge en Phase 2A"))
                            .size(32.0)
                            .color(egui::Color32::YELLOW),
                    );
                });
            }
        }
    }

    /// Ouvre la fenêtre de sortie. Les raccourcis sont aussi traités ici pour que
    /// le clavier continue de répondre quand c'est la sortie qui a le focus.
    fn output_viewport(&mut self, ctx: &egui::Context) {
        if !self.output_open {
            return;
        }
        let mut builder = egui::ViewportBuilder::default()
            .with_title("ReFlesh — Sortie")
            .with_decorations(false);
        builder = match self.output_plan {
            OutputPlan::Fullscreen { monitor } => {
                builder.with_monitor(monitor).with_fullscreen(true)
            }
            OutputPlan::Windowed => builder.with_inner_size([960.0, 540.0]),
        };
        let id = egui::ViewportId::from_hash_of("reflesh-output");
        ctx.show_viewport_immediate(id, builder, |ctx, _class| {
            self.handle_keys(ctx);
            let content = self.session.program();
            egui::CentralPanel::default()
                .frame(egui::Frame::default().fill(egui::Color32::BLACK))
                .show(ctx, |ui| {
                    self.draw_content(ui, content.clone());
                });
        });
    }
}

impl eframe::App for ReFleshApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_keys(&ctx);
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(self.session.project().name.as_str());
                if ui.button("Sauvegarder").clicked() {
                    self.save();
                }
                if ui
                    .button(if self.output_open {
                        "Fermer la sortie"
                    } else {
                        "Ouvrir la sortie"
                    })
                    .clicked()
                {
                    self.output_open = !self.output_open;
                }
            });
            if let Some(notice) = &self.notice {
                ui.label(egui::RichText::new(notice).color(egui::Color32::YELLOW));
            }
            ui.separator();
            ui.columns(2, |columns| {
                self.rundown_ui(&mut columns[0]);
                self.program_ui(&mut columns[1]);
            });
            if !self.status.is_empty() {
                ui.separator();
                ui.label(self.status.as_str());
            }
        });
        self.output_viewport(&ctx);
    }
}

fn state_label(state: CueState) -> &'static str {
    match state {
        CueState::Upcoming => "à venir",
        CueState::Armed => "armé",
        CueState::Live => "à l'antenne",
        CueState::Played => "passé",
    }
}

fn describe(content: &DisplayContent) -> String {
    match content {
        DisplayContent::Black => "noir".into(),
        DisplayContent::CueCard { title, .. } => format!("carte: {title}"),
        DisplayContent::Image { path, .. } => format!("image: {}", path.display()),
        DisplayContent::MissingAsset { path, .. } => {
            format!("ASSET MANQUANT: {}", path.display())
        }
        DisplayContent::Unsupported { kind, .. } => {
            format!("non pris en charge: {kind:?}")
        }
    }
}

fn draw_error(ui: &mut egui::Ui, title: &str, path: &Path) {
    ui.centered_and_justified(|ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .size(40.0)
                    .color(egui::Color32::from_rgb(255, 80, 80)),
            );
            ui.label(
                egui::RichText::new(path.display().to_string())
                    .size(18.0)
                    .color(egui::Color32::LIGHT_GRAY),
            );
        });
    });
}
