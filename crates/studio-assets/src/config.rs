//! `config/studio.ron`: escrito e lido à mão (formato RON simples, sem crate externa).

use crate::origem::ModoOrigem;
use std::path::PathBuf;
use studio_core::{ensure_writable, StudioDirs};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigStudio {
    pub modo_origem: ModoOrigem,
    pub pasta_deadlock: Option<PathBuf>,
}

fn escapar(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Lê uma string RON entre aspas a partir de `s` (que começa com `"`).
fn ler_string(s: &str) -> Option<String> {
    let mut it = s.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match it.next()? {
            '"' => return Some(out),
            '\\' => out.push(it.next()?),
            c => out.push(c),
        }
    }
}

fn parse(texto: &str) -> Option<ConfigStudio> {
    let corpo = texto.trim().strip_prefix('(')?.strip_suffix(')')?;
    let modo_pos = corpo.find("modo_origem:")? + "modo_origem:".len();
    let modo_txt: String = corpo[modo_pos..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let modo_origem = match modo_txt.as_str() {
        "Install" => ModoOrigem::Install,
        "Clone" => ModoOrigem::Clone,
        "Auto" => ModoOrigem::Auto,
        _ => return None,
    };
    let pasta_pos = corpo.find("pasta_deadlock:")? + "pasta_deadlock:".len();
    let resto = corpo[pasta_pos..].trim_start();
    let pasta_deadlock = if resto.starts_with("None") {
        None
    } else {
        let dentro = resto.strip_prefix("Some(")?.trim_start();
        Some(PathBuf::from(ler_string(dentro)?))
    };
    Some(ConfigStudio {
        modo_origem,
        pasta_deadlock,
    })
}

impl ConfigStudio {
    fn arquivo(dirs: &StudioDirs) -> PathBuf {
        dirs.config().join("studio.ron")
    }

    /// Padrão quando o arquivo não existe ou é inválido.
    pub fn carregar(dirs: &StudioDirs) -> Self {
        std::fs::read_to_string(Self::arquivo(dirs))
            .ok()
            .and_then(|t| parse(&t))
            .unwrap_or_default()
    }

    pub fn salvar(
        &self,
        dirs: &StudioDirs,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let modo = match self.modo_origem {
            ModoOrigem::Install => "Install",
            ModoOrigem::Clone => "Clone",
            ModoOrigem::Auto => "Auto",
        };
        let pasta = match &self.pasta_deadlock {
            None => "None".to_string(),
            Some(p) => format!("Some(\"{}\")", escapar(&p.to_string_lossy())),
        };
        let texto = format!("(\n    modo_origem: {modo},\n    pasta_deadlock: {pasta},\n)\n");
        let destino = ensure_writable(dirs, &Self::arquivo(dirs))?;
        std::fs::create_dir_all(destino.parent().unwrap())?;
        let tmp = destino.with_extension("ron.tmp");
        std::io::Write::write_all(
            &mut studio_core::criar_arquivo_novo(dirs, &tmp)?,
            texto.as_bytes(),
        )?;
        std::fs::rename(tmp, destino)?;
        Ok(())
    }
}
