//! Tela Workshop: inspeção de origem SFM e empacotamento de um GLB já convertido/verificado.
use crate::app::Tela;
use crate::tarefas::{Resultado, Tarefas};
use crate::textos;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use studio_assets::{
    detectar_modelo_sfm, empacotar_workshop, verificar_rig, ModeloSfm, RelatorioRig,
};
use studio_core::StudioDirs;

pub struct WorkshopUi {
    pasta_sfm: String,
    glb_convertido: String,
    nome_pacote: String,
    modelo: Resultado<Result<ModeloSfm, String>>,
    relatorio: Resultado<Result<RelatorioRig, String>>,
    pacote: Resultado<Result<PathBuf, String>>,
}

impl Default for WorkshopUi {
    fn default() -> Self {
        WorkshopUi {
            pasta_sfm: String::new(),
            glb_convertido: String::new(),
            nome_pacote: String::new(),
            modelo: Arc::new(Mutex::new(None)),
            relatorio: Arc::new(Mutex::new(None)),
            pacote: Arc::new(Mutex::new(None)),
        }
    }
}

impl WorkshopUi {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        dirs: &StudioDirs,
        tarefas: &mut Tarefas,
        tela: &mut Tela,
    ) {
        ui.heading(textos::TELA_WORKSHOP);
        ui.label("Conversão de rigs do Source Filmmaker para Source 2");
        ui.separator();
        ui.label(textos::WORKSHOP_PASTA);
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.pasta_sfm);
            if ui.button(textos::WORKSHOP_INSPECIONAR).clicked() {
                let pasta = PathBuf::from(self.pasta_sfm.trim());
                let slot_modelo = Arc::new(Mutex::new(None));
                let slot_relatorio = Arc::new(Mutex::new(None));
                self.modelo = slot_modelo.clone();
                self.relatorio = slot_relatorio.clone();
                tarefas.iniciar_unica("workshop:detectar", "Inspecionar modelo SFM", move |_| {
                    let resultado = detectar_modelo_sfm(&pasta);
                    let erro = resultado.as_ref().err().cloned();
                    *slot_modelo.lock().unwrap() = Some(resultado);
                    if let Some(e) = erro {
                        return Err(e.into());
                    }
                    Ok(())
                });
            }
        });

        if let Some(Ok(modelo)) = self.modelo.lock().unwrap().as_ref() {
            ui.group(|ui| {
                ui.strong("Origem identificada");
                ui.label(format!("Modelo: {}", modelo.mdl.display()));
                ui.label(format!("Animações DMX encontradas: {}", modelo.dmxs.len()));
                ui.colored_label(
                    egui::Color32::YELLOW,
                    textos::WORKSHOP_CONVERSAO_NAO_HABILITADA,
                );
            });
        } else if let Some(Err(e)) = self.modelo.lock().unwrap().as_ref() {
            ui.colored_label(egui::Color32::LIGHT_RED, e);
        }

        ui.separator();
        ui.label("GLB convertido (opcional: selecione um GLB SFM→Source 2 já convertido para validar e empacotar):");
        ui.text_edit_singleline(&mut self.glb_convertido);
        ui.horizontal(|ui| {
            if ui.button("Validar rig").clicked() {
                let glb = PathBuf::from(self.glb_convertido.trim());
                let slot = self.relatorio.clone();
                tarefas.iniciar_unica("workshop:validar", "Validar rig GLB", move |_| {
                    let r = verificar_rig(&glb);
                    let erro = r.as_ref().err().cloned();
                    *slot.lock().unwrap() = Some(r);
                    if let Some(e) = erro {
                        return Err(e.into());
                    }
                    Ok(())
                });
            }
            if ui.button(textos::WORKSHOP_VER_CENA).clicked() {
                *tela = Tela::Cena;
            }
        });
        if let Some(resultado) = self.relatorio.lock().unwrap().as_ref() {
            match resultado {
                Ok(r) => {
                    ui.group(|ui| {
                        ui.strong(if r.valido {
                            "Rig válido"
                        } else {
                            textos::WORKSHOP_RIG_INVALIDO
                        });
                        ui.label(format!(
                            "Ossos: {} · Skin: {} · Pesos: {} · Animações: {}",
                            r.ossos, r.tem_skin, r.tem_pesos, r.animacoes
                        ));
                    });
                }
                Err(e) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, e);
                }
            }
        } else {
            ui.label(textos::WORKSHOP_SEM_RESULTADO);
        }

        ui.separator();
        ui.label("Nome do pacote local:");
        ui.text_edit_singleline(&mut self.nome_pacote);
        let rig_valido = self
            .relatorio
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .is_some_and(|r| r.valido);
        if ui
            .add_enabled(rig_valido, egui::Button::new(textos::WORKSHOP_EMPACOTAR))
            .clicked()
        {
            let dirs = dirs.clone();
            let glb = PathBuf::from(self.glb_convertido.trim());
            let nome = self.nome_pacote.clone();
            let slot = self.pacote.clone();
            tarefas.iniciar_unica("workshop:empacotar", "Empacotar Workshop", move |_| {
                let r = empacotar_workshop(&dirs, &nome, &glb);
                let erro = r.as_ref().err().cloned();
                *slot.lock().unwrap() = Some(r);
                if let Some(e) = erro {
                    return Err(e.into());
                }
                Ok(())
            });
        }
        if let Some(resultado) = self.pacote.lock().unwrap().as_ref() {
            match resultado {
                Ok(p) => ui.label(format!("Pacote criado em {}", p.display())),
                Err(e) => ui.colored_label(egui::Color32::LIGHT_RED, e),
            };
        }
    }
}
