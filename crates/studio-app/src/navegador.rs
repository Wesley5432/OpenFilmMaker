//! Painel de assets: acha o Deadlock, mostra o índice do VPK e importa com duplo clique.

use crate::ferramentas_ui::FerramentasUi;
use crate::tarefas::{Resultado, Tarefas};
use crate::textos;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use studio_assets::{
    clone_desatualizado, deadlock_em_pasta, encontrar_deadlock, importar, indice_cacheado,
    raizes_steam_padrao, vpk_em_uso, Categoria, ConfigStudio, DeadlockInstall, Indice, ModoOrigem,
    VpkEmUso,
};
use studio_core::StudioDirs;
use studio_tools::Ferramenta;

pub struct Navegador {
    pub jogo: Option<DeadlockInstall>,
    /// Índice e o VPK de onde ele veio (a importação usa o mesmo VPK), ou o erro.
    indice: Resultado<Result<(Indice, VpkEmUso), String>>,
    modo_indexado: Option<ModoOrigem>,
    aba: Categoria,
    busca: String,
    pasta_manual: String,
    erro_pasta: bool,
    selecionado: Option<String>,
}

impl Navegador {
    pub fn new(dirs: &StudioDirs, config: &ConfigStudio, tarefas: &mut Tarefas) -> Self {
        let jogo = config
            .pasta_deadlock
            .as_deref()
            .and_then(deadlock_em_pasta)
            .or_else(|| encontrar_deadlock(&raizes_steam_padrao()));
        let mut n = Navegador {
            jogo,
            indice: Arc::new(Mutex::new(None)),
            modo_indexado: None,
            aba: Categoria::Heroi,
            busca: String::new(),
            pasta_manual: String::new(),
            erro_pasta: false,
            selecionado: None,
        };
        n.indexar(dirs, config, tarefas);
        n
    }

    fn indexar(&mut self, dirs: &StudioDirs, config: &ConfigStudio, tarefas: &mut Tarefas) {
        let Some(jogo) = &self.jogo else { return };
        let uso = vpk_em_uso(dirs, jogo, config.modo_origem);
        let (d, slot) = (dirs.clone(), self.indice.clone());
        *slot.lock().unwrap() = None;
        self.modo_indexado = Some(config.modo_origem);
        tarefas.cancelar_chave("indexar");
        tarefas.iniciar("Indexar VPK", move |_| {
            let r = indice_cacheado(&d, &uso.caminho, uso.build_id);
            let falhou = r.as_ref().err().map(|e| e.to_string());
            *slot.lock().unwrap() = Some(r.map(|i| (i, uso)).map_err(|e| e.to_string()));
            match falhou {
                Some(e) => Err(e.into()),
                None => Ok(()),
            }
        });
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        dirs: &StudioDirs,
        config: &mut ConfigStudio,
        tarefas: &mut Tarefas,
        ferramentas: &FerramentasUi,
    ) {
        ui.heading(textos::PAINEL_ASSETS);
        let Some(jogo) = self.jogo.clone() else {
            ui.label(textos::DEADLOCK_NAO_ENCONTRADO);
            ui.label(textos::ESCOLHER_PASTA);
            ui.text_edit_singleline(&mut self.pasta_manual);
            if ui.button(textos::USAR_PASTA).clicked() {
                match deadlock_em_pasta(&PathBuf::from(self.pasta_manual.trim())) {
                    Some(j) => {
                        config.pasta_deadlock = Some(j.pasta_app.clone());
                        let _ = config.salvar(dirs);
                        self.jogo = Some(j);
                        self.erro_pasta = false;
                        self.indexar(dirs, config, tarefas);
                    }
                    None => self.erro_pasta = true,
                }
            }
            if self.erro_pasta {
                ui.colored_label(egui::Color32::LIGHT_RED, textos::PASTA_INVALIDA);
            }
            return;
        };
        // Origem mudou ou um clone terminou: o VPK em uso pode ser outro, então reindexa.
        if self.modo_indexado != Some(config.modo_origem) || tarefas.terminou_com_sucesso("clone") {
            self.indexar(dirs, config, tarefas);
        }
        if clone_desatualizado(dirs, &jogo) {
            ui.colored_label(egui::Color32::YELLOW, textos::JOGO_ATUALIZADO);
        }
        let guarda = self.indice.lock().unwrap();
        let (indice, uso_indexado) = match guarda.as_ref() {
            None => {
                ui.label(textos::INDEXANDO);
                return;
            }
            Some(Err(e)) => {
                ui.colored_label(egui::Color32::LIGHT_RED, e);
                let tentar = ui.button(textos::TENTAR_DE_NOVO).clicked();
                drop(guarda);
                if tentar {
                    self.indexar(dirs, config, tarefas);
                }
                return;
            }
            Some(Ok((i, u))) => (i, u.clone()),
        };
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.aba, Categoria::Heroi, textos::ABA_HEROIS);
            ui.selectable_value(&mut self.aba, Categoria::Prop, textos::ABA_PROPS);
            ui.selectable_value(&mut self.aba, Categoria::Mapa, textos::ABA_MAPAS);
            ui.selectable_value(&mut self.aba, Categoria::Outro, textos::ABA_OUTROS);
        });
        ui.add(egui::TextEdit::singleline(&mut self.busca).hint_text(textos::BUSCAR));
        ui.small(textos::DICA_IMPORTAR);
        let busca = self.busca.to_lowercase();
        let itens: Vec<&str> = indice
            .por_categoria(self.aba)
            .map(|e| e.caminho.as_str())
            .filter(|c| busca.is_empty() || c.contains(&busca))
            .collect();
        let mut importar_item: Option<String> = None;
        let altura = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            altura,
            itens.len(),
            |ui, faixa| {
                for c in &itens[faixa] {
                    let sel = self.selecionado.as_deref() == Some(*c);
                    let r = ui.selectable_label(sel, *c);
                    if r.clicked() {
                        self.selecionado = Some(c.to_string());
                    }
                    if r.double_clicked() {
                        importar_item = Some(c.to_string());
                    }
                }
            },
        );
        drop(guarda);
        if let Some(caminho) = importar_item {
            match ferramentas.ferramenta(Ferramenta::Source2Viewer) {
                None => tarefas.iniciar("Importar", |_| Err(textos::PRECISA_S2V.into())),
                Some(s2v) => {
                    let uso = uso_indexado;
                    let d = dirs.clone();
                    let chave = format!("importar:{caminho}");
                    tarefas.iniciar_unica(&chave, &format!("Importar {caminho}"), move |ctx| {
                        let glb = importar(&d, &s2v, &uso.caminho, &caminho, uso.build_id, ctx)?;
                        ctx.log(format!("pronto: {}", glb.display()));
                        Ok(())
                    });
                }
            }
        }
    }
}
