//! Ferramentas externas: Python, Source2Viewer-CLI, ffmpeg e Blender.

mod detect;

pub use detect::{detectar, extrair_versao, Ferramenta, Origem, ToolInfo};
