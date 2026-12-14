//! Assets do Deadlock: Steam, origem do jogo, índice do VPK e importação.

mod config;
mod importar;
mod indice;
mod origem;
mod steam;
mod vdf;
mod vpk;

pub use config::ConfigStudio;
pub use importar::{argumentos_s2v, importar, pasta_cache};
pub use indice::{categorizar, indice_cacheado, Categoria, Indice};
pub use origem::{
    clonar, clone_desatualizado, espaco_livre_real, vpk_em_uso, ModoOrigem, VpkEmUso,
};
pub use steam::{
    deadlock_em_pasta, encontrar_deadlock, raizes_steam_padrao, DeadlockInstall, DEADLOCK_APPID,
};
pub use vdf::{parse_vdf, VdfErro, VdfNode};
pub use vpk::{ler_diretorio_vpk, EntradaVpk, VpkErro};
