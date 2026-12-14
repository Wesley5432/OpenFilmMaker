use std::path::PathBuf;

/// Pastas onde o Studio pode escrever. Tudo fica dentro de `root`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioDirs {
    pub root: PathBuf,
}

impl StudioDirs {
    pub fn from_root(root: PathBuf) -> Self {
        StudioDirs { root }
    }

    /// `STUDIO_ROOT` se definida; senão, a pasta do executável.
    pub fn detect() -> Self {
        if let Some(r) = std::env::var_os("STUDIO_ROOT") {
            return Self::from_root(PathBuf::from(r));
        }
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        Self::from_root(exe_dir)
    }

    pub fn tools(&self) -> PathBuf {
        self.root.join("tools")
    }
    pub fn vpk_mirror(&self) -> PathBuf {
        self.root.join("vpk_mirror")
    }
    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn config(&self) -> PathBuf {
        self.root.join("config")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
}
