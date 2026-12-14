use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

/// Pasta temporária única por teste (apagada no Drop).
pub struct Tmp(pub PathBuf);
impl Tmp {
    pub fn new(nome: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!(
            "studio-test-{}-{}-{}",
            std::process::id(),
            nome,
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p.canonicalize().unwrap())
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
