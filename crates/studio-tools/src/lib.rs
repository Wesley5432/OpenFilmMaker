//! Ferramentas externas: Python, Source2Viewer-CLI, ffmpeg e Blender.

mod detect;
mod install;
mod manifest;

pub use detect::{detectar, extrair_versao, Ferramenta, Origem, ToolInfo};
pub use install::{instalar, instalar_ferramenta, sha256_arquivo, Baixador, BaixadorHttp, Erro};
pub use manifest::{carregar_manifesto, pacote_para, plataforma_atual, Formato, Pacote, PACOTES};
