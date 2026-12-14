//! Índice dos arquivos do VPK, separado por categoria e guardado em `cache/`.

use crate::vpk::{ler_diretorio_vpk, EntradaVpk};
use std::path::Path;
use studio_core::{ensure_writable, StudioDirs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Categoria {
    Heroi,
    Prop,
    Mapa,
    Outro,
}

pub fn categorizar(caminho: &str) -> Categoria {
    if caminho.ends_with(".vmdl_c") && caminho.starts_with("models/") {
        if caminho.starts_with("models/heroes") {
            Categoria::Heroi
        } else {
            Categoria::Prop
        }
    } else if caminho.starts_with("maps/") && caminho.ends_with(".vpk") {
        Categoria::Mapa
    } else {
        Categoria::Outro
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indice {
    pub build_id: Option<u64>,
    pub entradas: Vec<EntradaVpk>,
}

impl Indice {
    pub fn por_categoria(&self, c: Categoria) -> impl Iterator<Item = &EntradaVpk> {
        self.entradas
            .iter()
            .filter(move |e| categorizar(&e.caminho) == c)
    }

    pub fn buscar(&self, texto: &str) -> Vec<&EntradaVpk> {
        let t = texto.to_lowercase();
        self.entradas
            .iter()
            .filter(|e| e.caminho.contains(&t))
            .collect()
    }

    fn serializar(&self) -> String {
        let mut s = format!(
            "studio-indice 1\t{}\n",
            self.build_id
                .map(|b| b.to_string())
                .unwrap_or_else(|| "-".into())
        );
        for e in &self.entradas {
            s.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                e.crc, e.tamanho, e.arquivo, e.caminho
            ));
        }
        s
    }

    fn desserializar(texto: &str) -> Option<Indice> {
        let mut linhas = texto.lines();
        let cab = linhas.next()?.strip_prefix("studio-indice 1\t")?;
        let build_id = if cab == "-" {
            None
        } else {
            Some(cab.parse().ok()?)
        };
        let mut entradas = Vec::new();
        for l in linhas {
            let mut c = l.splitn(4, '\t');
            entradas.push(EntradaVpk {
                crc: c.next()?.parse().ok()?,
                tamanho: c.next()?.parse().ok()?,
                arquivo: c.next()?.parse().ok()?,
                caminho: c.next()?.to_string(),
            });
        }
        Some(Indice { build_id, entradas })
    }
}

/// Lê o índice do cache (`cache/indice-<build>.txt`) ou do VPK, e salva no cache.
pub fn indice_cacheado(
    dirs: &StudioDirs,
    vpk: &Path,
    build_id: Option<u64>,
) -> Result<Indice, Box<dyn std::error::Error + Send + Sync>> {
    let nome = match build_id {
        Some(b) => format!("indice-{b}.txt"),
        None => "indice-sem-build.txt".into(),
    };
    let arq = dirs.cache().join(nome);
    if let Some(i) = std::fs::read_to_string(&arq)
        .ok()
        .and_then(|t| Indice::desserializar(&t))
    {
        if i.build_id == build_id {
            return Ok(i);
        }
    }
    let indice = Indice {
        build_id,
        entradas: ler_diretorio_vpk(vpk)?,
    };
    let arq = ensure_writable(dirs, &arq)?;
    std::fs::create_dir_all(arq.parent().unwrap())?;
    let tmp = arq.with_extension("txt.tmp");
    std::io::Write::write_all(
        &mut studio_core::criar_arquivo_novo(dirs, &tmp)?,
        indice.serializar().as_bytes(),
    )?;
    std::fs::rename(tmp, arq)?;
    Ok(indice)
}
