use crate::ferramentas_ui::FerramentasUi;
use crate::navegador::Navegador;
use crate::tarefas::Tarefas;
use crate::tema;
use crate::textos;
use crate::viewport::Viewport;
use crate::workshop_ui::WorkshopUi;
use eframe::egui;
use studio_assets::ConfigStudio;
use studio_core::StudioDirs;

#[derive(PartialEq, Eq, Clone, Copy)]
pub(crate) enum Tela {
    Cena,
    Workshop,
    Ferramentas,
}

pub struct StudioApp {
    dirs: StudioDirs,
    config: ConfigStudio,
    tela: Tela,
    tarefas: Tarefas,
    ferramentas: FerramentasUi,
    navegador: Navegador,
    workshop: WorkshopUi,
    viewport: Viewport,
    mostrar_assets: bool,
    mostrar_tarefas: bool,
    primeira_checagem_feita: bool,
}

impl StudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        tema::aplicar(&cc.egui_ctx);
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
            workshop: WorkshopUi::default(),
            viewport: Viewport::default(),
            mostrar_assets: true,
            mostrar_tarefas: true,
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

        egui::Panel::left("navegacao")
            .default_size(150.0)
            .resizable(false)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.heading(textos::TITULO_JANELA);
                    ui.separator();
                    ui.selectable_value(&mut self.tela, Tela::Cena, textos::TELA_CENA);
                    ui.selectable_value(&mut self.tela, Tela::Workshop, textos::TELA_WORKSHOP);
                    ui.selectable_value(
                        &mut self.tela,
                        Tela::Ferramentas,
                        textos::TELA_FERRAMENTAS,
                    );
                    ui.separator();
                    ui.checkbox(&mut self.mostrar_assets, textos::MOSTRAR_ASSETS);
                    ui.checkbox(&mut self.mostrar_tarefas, textos::MOSTRAR_TAREFAS);
                });
            });
        if self.mostrar_tarefas {
            egui::Panel::bottom("painel_tarefas")
                .default_size(140.0)
                .show(ui, |ui| {
                    ui.heading(textos::PAINEL_TAREFAS);
                    self.tarefas.ui(ui);
                });
        }
        if self.mostrar_assets {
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
        }
        egui::CentralPanel::default().show(ui, |ui| match self.tela {
            Tela::Ferramentas => self.ferramentas.ui(
                ui,
                &self.dirs,
                &mut self.tarefas,
                &mut self.config,
                self.navegador.jogo.as_ref(),
            ),
            Tela::Workshop => {
                let destino = &mut self.tela;
                self.workshop.ui(ui, &self.dirs, &mut self.tarefas, destino);
            }
            Tela::Cena => match &render_state {
                Some(rs) => self.viewport.ui(ui, rs),
                None => {
                    ui.label(textos::SEM_WGPU);
                }
            },
        });
    }
}
