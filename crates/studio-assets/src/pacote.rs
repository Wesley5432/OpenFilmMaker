//! Empacotamento local de um GLB verificado no formato de pasta Workshop do Studio.
use std::path::{Path, PathBuf};
use studio_core::{ensure_writable, StudioDirs};

pub fn empacotar_workshop(dirs: &StudioDirs, nome: &str, glb: &Path) -> Result<PathBuf, String> {
    if !glb.is_file() {
        return Err("O arquivo GLB de origem não existe.".into());
    }
    let nome_seguro = nome.trim();
    if nome_seguro.is_empty()
        || nome_seguro == "."
        || nome_seguro == ".."
        || nome_seguro.contains('/')
        || nome_seguro.contains('\\')
        || nome_seguro.contains(':')
    {
        return Err("Nome do pacote inválido; use um nome simples, sem caminho.".into());
    }
    let pasta_workshop = dirs.cache().join("workshop");
    std::fs::create_dir_all(&pasta_workshop)
        .map_err(|e| format!("Não foi possível criar a pasta do Workshop: {e}"))?;
    let destino = ensure_writable(dirs, &pasta_workshop.join(nome_seguro))
        .map_err(|e| format!("Não foi possível criar a pasta do Workshop: {e}"))?;
    std::fs::create_dir_all(&pasta_workshop)
        .map_err(|e| format!("Não foi possível criar a pasta do Workshop: {e}"))?;
    let tmp = PathBuf::from(format!("{}.tmp", destino.display()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| format!("Falha ao criar pacote temporário: {e}"))?;

    let resultado = (|| -> Result<(), String> {
        let glb_nome = glb
            .file_name()
            .ok_or_else(|| "O GLB não tem nome de arquivo válido.".to_string())?;
        std::fs::copy(glb, tmp.join(glb_nome))
            .map_err(|e| format!("Falha ao copiar o GLB: {e}"))?;
        let mut arquivos = vec![glb_nome.to_string_lossy().into_owned()];
        if let Some(pasta_origem) = glb.parent() {
            for entrada in std::fs::read_dir(pasta_origem)
                .map_err(|e| format!("Falha ao ler arquivos do modelo: {e}"))?
            {
                let entrada =
                    entrada.map_err(|e| format!("Falha ao ler arquivo do modelo: {e}"))?;
                let caminho = entrada.path();
                if caminho.is_file()
                    && caminho != glb
                    && caminho.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("png")
                            || e.eq_ignore_ascii_case("jpg")
                            || e.eq_ignore_ascii_case("jpeg")
                            || e.eq_ignore_ascii_case("webp")
                    })
                {
                    let nome = caminho.file_name().unwrap();
                    std::fs::copy(&caminho, tmp.join(nome))
                        .map_err(|e| format!("Falha ao copiar textura: {e}"))?;
                    arquivos.push(nome.to_string_lossy().into_owned());
                }
            }
        }
        arquivos.sort();
        let data = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "desconhecida".into());
        let mut manifesto = format!("nome={nome_seguro}\norigem=sfm\nconvertido_em={data}\n");
        for arquivo in arquivos {
            manifesto.push_str(&format!("arquivo={arquivo}\n"));
        }
        std::fs::write(tmp.join("manifesto.txt"), manifesto)
            .map_err(|e| format!("Falha ao gravar manifesto: {e}"))?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&destino);
    std::fs::rename(&tmp, &destino).map_err(|e| {
        let _ = std::fs::remove_dir_all(&tmp);
        format!("Falha ao finalizar pacote: {e}")
    })?;
    Ok(destino)
}
