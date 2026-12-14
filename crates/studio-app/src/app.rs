use crate::textos;
use crate::viewport::Viewport;
use eframe::egui;
use studio_core::StudioDirs;

pub struct StudioApp {
    #[allow(dead_code)] // usado pelo navegador de assets (tarefa 9)
    dirs: StudioDirs,
    viewport: Viewport,
}

impl StudioApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        StudioApp {
            dirs: StudioDirs::detect(),
            viewport: Viewport::default(),
        }
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let render_state = frame.wgpu_render_state().cloned();
        egui::Panel::left("painel_assets")
            .default_size(260.0)
            .show(ui, |ui| {
                ui.heading(textos::PAINEL_ASSETS);
            });
        egui::Panel::bottom("painel_tarefas")
            .default_size(140.0)
            .show(ui, |ui| {
                ui.heading(textos::PAINEL_TAREFAS);
                ui.label(textos::NENHUMA_TAREFA);
            });
        egui::CentralPanel::default().show(ui, |ui| match &render_state {
            Some(rs) => self.viewport.ui(ui, rs),
            None => {
                ui.label(textos::SEM_WGPU);
            }
        });
    }
}
