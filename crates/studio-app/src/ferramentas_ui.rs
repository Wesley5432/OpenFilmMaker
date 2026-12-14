//! Tela "Ferramentas": estado de cada ferramenta externa e a origem dos arquivos do jogo.

use crate::tarefas::{Resultado, Tarefas};
use crate::textos;
use eframe::egui;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use studio_assets::{clonar, espaco_livre_real, ConfigStudio, DeadlockInstall, ModoOrigem};
use studio_core::StudioDirs;
use studio_tools::{
    detectar, instalar_ferramenta, pacote_para, BaixadorHttp, Ferramenta, ToolInfo,
};

pub type Deteccao = HashMap<Ferramenta, Option<ToolInfo>>;

/// Guarda o resultado de uma instalação na detecção mostrada pela interface.
pub fn registrar_instalacao(slot: &Resultado<Deteccao>, info: ToolInfo) {
    let mut g = slot.lock().unwrap();
    g.get_or_insert_with(Deteccao::new)
        .insert(info.ferramenta, Some(info));
}

pub struct FerramentasUi {
    pub deteccao: Resultado<Deteccao>,
}

impl FerramentasUi {
    pub fn new(dirs: &StudioDirs, tarefas: &mut Tarefas) -> Self {
        let s = FerramentasUi {
            deteccao: Arc::new(Mutex::new(None)),
        };
        s.redetectar(dirs, tarefas);
        s
    }

    pub fn redetectar(&self, dirs: &StudioDirs, tarefas: &mut Tarefas) {
        let (dirs, slot) = (dirs.clone(), self.deteccao.clone());
        tarefas.iniciar_unica("detectar", "Detectar ferramentas", move |_| {
            let d: Deteccao = Ferramenta::TODAS
                .iter()
                .map(|f| (*f, detectar(&dirs, *f, None)))
                .collect();
            *slot.lock().unwrap() = Some(d);
            Ok(())
        });
    }

    pub fn ferramenta(&self, f: Ferramenta) -> Option<ToolInfo> {
        self.deteccao
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|d| d.get(&f).cloned().flatten())
    }

    /// `true` quando a detecção terminou e falta o Source2Viewer-CLI ou o ffmpeg.
    pub fn falta_essencial(&self) -> bool {
        let g = self.deteccao.lock().unwrap();
        let Some(d) = g.as_ref() else { return false };
        [Ferramenta::Source2Viewer, Ferramenta::Ffmpeg]
            .iter()
            .any(|f| d.get(f).map(|i| i.is_none()).unwrap_or(true))
    }

    pub fn ui(
        &self,
        ui: &mut egui::Ui,
        dirs: &StudioDirs,
        tarefas: &mut Tarefas,
        config: &mut ConfigStudio,
        jogo: Option<&DeadlockInstall>,
    ) {
        ui.heading(textos::TELA_FERRAMENTAS);
        let deteccao = self.deteccao.lock().unwrap().clone();
        egui::Grid::new("ferramentas").striped(true).show(ui, |ui| {
            for f in Ferramenta::TODAS {
                ui.label(format!("{f:?}"));
                match deteccao.as_ref().map(|d| d.get(&f).cloned().flatten()) {
                    None => {
                        ui.spinner();
                    }
                    Some(Some(info)) => {
                        ui.label(format!(
                            "{} {} — {} ({:?})",
                            textos::FERRAMENTA_OK,
                            info.versao.unwrap_or_default(),
                            info.exe.display(),
                            info.origem
                        ));
                    }
                    Some(None) if f == Ferramenta::Blender => {
                        ui.label(textos::BLENDER_FALTA);
                    }
                    Some(None) => {
                        ui.horizontal(|ui| {
                            ui.label(textos::FERRAMENTA_FALTA);
                            if pacote_para(f).is_none() {
                                ui.label(textos::SEM_PACOTE);
                            } else {
                                let chave = format!("instalar:{f:?}");
                                let livre = !tarefas.ativa(&chave);
                                let botao = egui::Button::new(textos::INSTALAR);
                                if ui.add_enabled(livre, botao).clicked() {
                                    let (d, slot) = (dirs.clone(), self.deteccao.clone());
                                    let nome = format!("Instalar {f:?}");
                                    tarefas.iniciar_unica(&chave, &nome, move |ctx| {
                                        let info = instalar_ferramenta(&d, f, &BaixadorHttp, ctx)?;
                                        registrar_instalacao(&slot, info);
                                        Ok(())
                                    });
                                }
                            }
                        });
                    }
                }
                ui.end_row();
            }
        });
        if ui.button("Detectar de novo").clicked() {
            self.redetectar(dirs, tarefas);
        }

        ui.separator();
        ui.heading(textos::ORIGEM_JOGO);
        let antes = config.modo_origem;
        ui.radio_value(
            &mut config.modo_origem,
            ModoOrigem::Auto,
            textos::ORIGEM_AUTO,
        );
        ui.radio_value(
            &mut config.modo_origem,
            ModoOrigem::Install,
            textos::ORIGEM_INSTALL,
        );
        ui.radio_value(
            &mut config.modo_origem,
            ModoOrigem::Clone,
            textos::ORIGEM_CLONE,
        );
        if config.modo_origem != antes {
            let _ = config.salvar(dirs);
        }
        if let Some(jogo) = jogo {
            let tamanho: u64 = jogo
                .vpk_principal
                .parent()
                .and_then(|p| std::fs::read_dir(p).ok())
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .filter(|e| e.path().extension().is_some_and(|x| x == "vpk"))
                        .filter_map(|e| e.metadata().ok().map(|m| m.len()))
                        .sum()
                })
                .unwrap_or(0);
            let rotulo = format!("{} (~{} GB)", textos::CLONAR, tamanho >> 30);
            if ui
                .add_enabled(!tarefas.ativa("clone"), egui::Button::new(rotulo))
                .clicked()
            {
                let (d, j) = (dirs.clone(), jogo.clone());
                tarefas.iniciar_unica("clone", "Clonar VPKs", move |ctx| {
                    clonar(&d, &j, &espaco_livre_real, ctx)
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_tools::Origem;

    #[test]
    fn instalacao_atualiza_a_deteccao() {
        let f = FerramentasUi {
            deteccao: Arc::new(Mutex::new(Some(Deteccao::new()))),
        };
        assert!(f.ferramenta(Ferramenta::Ffmpeg).is_none());
        let info = ToolInfo {
            ferramenta: Ferramenta::Ffmpeg,
            exe: "tools/ffmpeg/ffmpeg".into(),
            versao: Some("6.1.1".into()),
            origem: Origem::PastaTools,
        };
        registrar_instalacao(&f.deteccao, info.clone());
        assert_eq!(f.ferramenta(Ferramenta::Ffmpeg), Some(info));
    }
}
