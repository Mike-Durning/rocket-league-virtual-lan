use crate::picking::{ReviewTarget, Targets};
use eframe::egui;

#[derive(Clone, Copy)]
pub enum SetupAction {
    Repair,
    Uninstall,
    ApplyUpdate,
}

/// The native installer owns privileged effects. Browser review uses the identical form.
pub struct SetupScreen {
    pub payload: String,
    pub driver: String,
    pub status: String,
    pub busy: bool,
    signed: bool,
    targets: Targets,
}
impl SetupScreen {
    pub fn new(payload: String, driver: String, signed: bool) -> Self {
        Self {
            payload,
            driver,
            signed,
            busy: false,
            status: "Ready. Close Rocket League before setup or repair.".into(),
            targets: Default::default(),
        }
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn review_targets(&mut self, targets: Targets) {
        self.targets = targets;
    }
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<SetupAction> {
        self.targets.begin(ui.ctx().viewport_rect());
        let action=egui::CentralPanel::default().show(ui,|ui|{
            ui.heading("Network Setup").review(&self.targets,"setup.title","Network Setup","heading");
            ui.label("Install or repair the protected game integration, signed virtual network adapter and broker service.");
            ui.separator();
            let label=ui.label("Application payload folder");
            ui.text_edit_singleline(&mut self.payload).labelled_by(label.id).review(&self.targets,"setup.payload","Application payload folder","textbox");
            let label=ui.label("Signed TAP driver INF for the first installation");
            ui.text_edit_singleline(&mut self.driver).labelled_by(label.id).review(&self.targets,"setup.driver","Signed TAP driver INF","textbox");
            if self.signed {ui.label("Publisher-signed distribution build");}
            else {ui.colored_label(ui.visuals().warn_fg_color,"Development build. Public distribution requires a signed payload and driver package.");}
            ui.add_space(12.);
            let action=ui.horizontal_wrapped(|ui|{
                let repair=ui.add_enabled(!self.busy,egui::Button::new("Install / repair")).review(&self.targets,"setup.repair","Install or repair privileged integration","button");
                let uninstall=ui.add_enabled(!self.busy,egui::Button::new("Remove game integration")).review(&self.targets,"setup.uninstall","Remove game integration","button");
                let update=ui.add_enabled(self.signed && !self.busy,egui::Button::new("Apply installed update")).review(&self.targets,"setup.apply_update","Apply installed update","button");
                if repair.clicked(){Some(SetupAction::Repair)} else if uninstall.clicked(){Some(SetupAction::Uninstall)} else if update.clicked(){Some(SetupAction::ApplyUpdate)} else {None}
            }).inner;
            ui.separator();
            ui.label(&self.status);
            ui.small("Removing game integration preserves your profile and imported maps.");
            action
        }).inner;
        self.targets.finish();
        action
    }
}
#[cfg(target_arch = "wasm32")]
impl eframe::App for SetupScreen {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if self.show(ui).is_some() {
            self.status =
                "Use the Windows setup application to authorize changes on this PC.".into();
        }
    }
}
