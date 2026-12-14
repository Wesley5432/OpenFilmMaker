use crate::ferramentas_ui::FerramentasUi;
use crate::navegador::Navegador;
use crate::tarefas::Tarefas;
use crate::textos;
use crate::viewport::Viewport;
use eframe::egui;
use studio_assets::ConfigStudio;
use studio_core::StudioDirs;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tela {
    Cena,
    Ferramentas,
}

pub struct StudioApp {
    dirs: StudioDirs,
    config: ConfigStudio,
    tela: Tela,
    tarefas: Tarefas,
    ferramentas: FerramentasUi,
    navegador: Navegador,
    viewport: Viewport,
    primeira_checagem_feita: bool,
}

impl StudioApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let dirs = StudioDirs::detect();
        let config = ConfigStudio::carregar(&dirs);
        let mut tarefas = Tarefas::default();
        let ferramentas = FerramentasUi::new(&dirs, &mut tarefas);
        let navegador = Navegador::new(&dirs, &config, &mut tarefas);
        StudioApp {
            dirs,
            config,
            tela: Tela::Cena,
            tarefas,
            ferramentas,
            navegador,
            viewport: Viewport::default(),
            primeira_checagem_feita: false,
        }
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.tarefas.atualizar();
        // Primeira execução: sem Source2Viewer-CLI ou ffmpeg, abre a tela Ferramentas.
        if !self.primeira_checagem_feita && self.ferramentas.deteccao.lock().unwrap().is_some() {
            self.primeira_checagem_feita = true;
            if self.ferramentas.falta_essencial() {
                self.tela = Tela::Ferramentas;
            }
        }
        if self.tarefas.alguma_ativa() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let render_state = frame.wgpu_render_state().cloned();

        egui::Panel::top("barra").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tela, Tela::Cena, textos::TELA_CENA);
                ui.selectable_value(&mut self.tela, Tela::Ferramentas, textos::TELA_FERRAMENTAS);
            });
        });
        egui::Panel::bottom("painel_tarefas")
            .default_size(140.0)
            .show(ui, |ui| {
                ui.heading(textos::PAINEL_TAREFAS);
                self.tarefas.ui(ui);
            });
        egui::Panel::left("painel_assets")
            .default_size(300.0)
            .show(ui, |ui| {
                self.navegador.ui(
                    ui,
                    &self.dirs,
                    &mut self.config,
                    &mut self.tarefas,
                    &self.ferramentas,
                );
            });
        egui::CentralPanel::default().show(ui, |ui| match self.tela {
            Tela::Ferramentas => self.ferramentas.ui(
                ui,
                &self.dirs,
                &mut self.tarefas,
                &mut self.config,
                self.navegador.jogo.as_ref(),
            ),
            Tela::Cena => match &render_state {
                Some(rs) => self.viewport.ui(ui, rs),
                None => {
                    ui.label(textos::SEM_WGPU);
                }
            },
        });
    }
}
