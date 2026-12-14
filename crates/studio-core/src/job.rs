use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub type JobResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobMsg {
    Progresso { feito: u64, total: u64 },
    Log(String),
    Fim(Result<(), String>),
}

/// Lado da tarefa: reporta progresso e consulta o cancelamento.
pub struct JobCtx {
    tx: Sender<JobMsg>,
    cancelado: Arc<AtomicBool>,
}

impl JobCtx {
    /// Contexto sem destinatário (útil para chamar funções de fundo direto).
    pub fn desligado() -> JobCtx {
        let (tx, _rx) = channel();
        JobCtx {
            tx,
            cancelado: Arc::new(AtomicBool::new(false)),
        }
    }
    /// Contexto ligado a um canal e a uma flag de cancelamento dados (para testes e
    /// para quem roda a tarefa sem `spawn_job`).
    pub fn com_cancelamento(cancelado: Arc<AtomicBool>) -> (JobCtx, Receiver<JobMsg>) {
        let (tx, rx) = channel();
        (JobCtx { tx, cancelado }, rx)
    }
    pub fn progresso(&self, feito: u64, total: u64) {
        let _ = self.tx.send(JobMsg::Progresso { feito, total });
    }
    pub fn log(&self, s: impl Into<String>) {
        let _ = self.tx.send(JobMsg::Log(s.into()));
    }
    pub fn cancelado(&self) -> bool {
        self.cancelado.load(Ordering::SeqCst)
    }
}

/// Lado da interface: recebe mensagens e pede cancelamento.
pub struct Job {
    pub nome: String,
    rx: Receiver<JobMsg>,
    cancelado: Arc<AtomicBool>,
}

impl Job {
    pub fn recv_all(&self) -> Vec<JobMsg> {
        self.rx.try_iter().collect()
    }
    pub fn cancelar(&self) {
        self.cancelado.store(true, Ordering::SeqCst);
    }
}

pub fn spawn_job(nome: &str, f: impl FnOnce(&JobCtx) -> JobResult + Send + 'static) -> Job {
    let (tx, rx) = channel();
    let cancelado = Arc::new(AtomicBool::new(false));
    let ctx = JobCtx {
        tx: tx.clone(),
        cancelado: cancelado.clone(),
    };
    std::thread::Builder::new()
        .name(format!("job: {nome}"))
        .spawn(move || {
            let r = f(&ctx).map_err(|e| e.to_string());
            let _ = tx.send(JobMsg::Fim(r));
        })
        .expect("não foi possível criar a thread da tarefa");
    Job {
        nome: nome.to_string(),
        rx,
        cancelado,
    }
}
