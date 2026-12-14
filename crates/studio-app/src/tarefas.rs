//! Tarefas de fundo vistas pela interface: progresso, log e resultado.

use eframe::egui;
use std::sync::{Arc, Mutex};
use studio_core::{spawn_job, Job, JobCtx, JobMsg, JobResult};

pub struct Tarefa {
    job: Job,
    chave: Option<String>,
    avisado: bool,
    progresso: Option<(u64, u64)>,
    ultima_linha: String,
    fim: Option<Result<(), String>>,
}

#[derive(Default)]
pub struct Tarefas {
    lista: Vec<Tarefa>,
}

/// Lugar onde uma tarefa deixa o seu resultado para a interface pegar.
pub type Resultado<T> = Arc<Mutex<Option<T>>>;

impl Tarefas {
    pub fn iniciar(&mut self, nome: &str, f: impl FnOnce(&JobCtx) -> JobResult + Send + 'static) {
        self.lista.push(Tarefa {
            job: spawn_job(nome, f),
            chave: None,
            avisado: false,
            progresso: None,
            ultima_linha: String::new(),
            fim: None,
        });
    }

    /// Como `iniciar`, mas recusa (devolve `false`) se já houver uma tarefa ativa com a
    /// mesma chave: evita que um duplo clique rode duas instalações ou dois clones juntos.
    pub fn iniciar_unica(
        &mut self,
        chave: &str,
        nome: &str,
        f: impl FnOnce(&JobCtx) -> JobResult + Send + 'static,
    ) -> bool {
        if self.ativa(chave) {
            return false;
        }
        self.iniciar(nome, f);
        if let Some(t) = self.lista.last_mut() {
            t.chave = Some(chave.to_string());
        }
        true
    }

    pub fn ativa(&self, chave: &str) -> bool {
        self.lista
            .iter()
            .any(|t| t.fim.is_none() && t.chave.as_deref() == Some(chave))
    }

    pub fn cancelar_chave(&self, chave: &str) {
        for t in &self.lista {
            if t.chave.as_deref() == Some(chave) {
                t.job.cancelar();
            }
        }
    }

    /// `true` uma única vez para cada tarefa com esta chave que terminou com sucesso.
    pub fn terminou_com_sucesso(&mut self, chave: &str) -> bool {
        let mut algum = false;
        for t in &mut self.lista {
            if !t.avisado && t.chave.as_deref() == Some(chave) && matches!(t.fim, Some(Ok(()))) {
                t.avisado = true;
                algum = true;
            }
        }
        algum
    }

    pub fn alguma_ativa(&self) -> bool {
        self.lista.iter().any(|t| t.fim.is_none())
    }

    pub fn atualizar(&mut self) {
        for t in &mut self.lista {
            for m in t.job.recv_all() {
                match m {
                    JobMsg::Progresso { feito, total } => t.progresso = Some((feito, total)),
                    JobMsg::Log(l) => t.ultima_linha = l,
                    JobMsg::Fim(r) => t.fim = Some(r),
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        if self.lista.is_empty() {
            ui.label(crate::textos::NENHUMA_TAREFA);
            return;
        }
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for t in &self.lista {
                    ui.horizontal(|ui| {
                        ui.strong(&t.job.nome);
                        match &t.fim {
                            None => {
                                let f = t
                                    .progresso
                                    .filter(|(_, total)| *total > 0)
                                    .map(|(feito, total)| feito as f32 / total as f32);
                                match f {
                                    Some(f) => {
                                        ui.add(
                                            egui::ProgressBar::new(f)
                                                .desired_width(160.0)
                                                .show_percentage(),
                                        );
                                    }
                                    None => {
                                        ui.spinner();
                                    }
                                }
                                if ui.small_button(crate::textos::CANCELAR).clicked() {
                                    t.job.cancelar();
                                }
                            }
                            Some(Ok(())) => {
                                ui.label("✔");
                            }
                            Some(Err(e)) => {
                                ui.colored_label(egui::Color32::LIGHT_RED, e);
                            }
                        }
                        ui.label(&t.ultima_linha);
                    });
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn esperar_fim(t: &mut Tarefas) {
        let inicio = Instant::now();
        while t.alguma_ativa() {
            assert!(inicio.elapsed() < Duration::from_secs(5));
            t.atualizar();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn segunda_tarefa_com_a_mesma_chave_e_recusada() {
        let mut t = Tarefas::default();
        let longa = |ctx: &JobCtx| -> JobResult {
            while !ctx.cancelado() {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        };
        assert!(t.iniciar_unica("clone", "Clonar", longa));
        assert!(!t.iniciar_unica("clone", "Clonar", longa));
        assert!(t.iniciar_unica("outra", "Outra", |_| Ok(())));
        t.cancelar_chave("clone");
        esperar_fim(&mut t);
        assert!(t.iniciar_unica("clone", "Clonar", |_| Ok(())));
    }

    #[test]
    fn terminou_avisa_uma_vez() {
        let mut t = Tarefas::default();
        assert!(t.iniciar_unica("clone", "Clonar", |_| Ok(())));
        esperar_fim(&mut t);
        assert!(t.terminou_com_sucesso("clone"));
        assert!(!t.terminou_com_sucesso("clone"));
    }
}
