//! Núcleo do Studio: pastas, guarda de escrita e tarefas de fundo.

mod dirs;
mod guard;
mod job;

pub use dirs::StudioDirs;
pub use guard::{criar_arquivo_novo, ensure_writable, resolver_caminho, GuardError};
pub use job::{spawn_job, Job, JobCtx, JobMsg, JobResult};
