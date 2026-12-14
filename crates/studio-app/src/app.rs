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
        egui::SidePanel::left("painel_assets")
            .default_width(260.0)
            .show_inside(ui, |ui| {
                ui.heading(textos::PAINEL_ASSETS);
            });
        egui::TopBottomPanel::bottom("painel_tarefas")
            .default_height(140.0)
            .show_inside(ui, |ui| {
                ui.heading(textos::PAINEL_TAREFAS);
                ui.label(textos::NENHUMA_TAREFA);
            });
        egui::CentralPanel::default().show_inside(ui, |ui| match &render_state {
            Some(rs) => self.viewport.ui(ui, rs),
            None => {
                ui.label(textos::SEM_WGPU);
            }
        });
    }
}
