//! Detecção e validação de modelos Source Filmmaker (Source 1).
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeloSfm {
    pub pasta: PathBuf,
    pub mdl: PathBuf,
    pub dmxs: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatorioRig {
    pub ossos: usize,
    pub tem_skin: bool,
    pub tem_pesos: bool,
    pub animacoes: usize,
    pub valido: bool,
}

/// Localiza um `.mdl` e arquivos `.dmx` na pasta escolhida e em subpastas.
pub fn detectar_modelo_sfm(pasta: &Path) -> Result<ModeloSfm, String> {
    if !pasta.is_dir() {
        return Err("A pasta do modelo SFM não existe ou não pode ser lida.".into());
    }
    let mut arquivos = Vec::new();
    coletar_arquivos(pasta, 0, &mut arquivos)?;
    arquivos.sort();
    let mdl = arquivos
        .iter()
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdl")))
        .cloned()
        .ok_or_else(|| "Nenhum arquivo .mdl de modelo SFM foi encontrado na pasta.".to_string())?;
    let mut dmxs: Vec<_> = arquivos
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dmx")))
        .collect();
    dmxs.sort();
    Ok(ModeloSfm {
        pasta: pasta.to_path_buf(),
        mdl,
        dmxs,
    })
}

fn coletar_arquivos(
    pasta: &Path,
    profundidade: usize,
    saida: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if profundidade > 8 {
        return Ok(());
    }
    let entradas = std::fs::read_dir(pasta)
        .map_err(|e| format!("Não foi possível ler a pasta do modelo SFM: {e}"))?;
    for entrada in entradas {
        let entrada = entrada.map_err(|e| format!("Falha ao ler a pasta: {e}"))?;
        let caminho = entrada.path();
        let tipo = entrada
            .file_type()
            .map_err(|e| format!("Não foi possível inspecionar um arquivo: {e}"))?;
        if tipo.is_symlink() {
            continue;
        }
        if tipo.is_dir() {
            coletar_arquivos(&caminho, profundidade + 1, saida)?;
        } else if tipo.is_file() {
            saida.push(caminho);
        }
    }
    Ok(())
}

/// Lê a estrutura JSON de um GLB e confirma skinning (skins, joints, JOINTS_0/WEIGHTS_0).
pub fn verificar_rig(glb: &Path) -> Result<RelatorioRig, String> {
    let bytes = std::fs::read(glb).map_err(|e| format!("Não foi possível ler o GLB: {e}"))?;
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("Arquivo GLB inválido ou truncado (cabeçalho ausente).".into());
    }
    let versao = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let tamanho = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    if versao != 2 || tamanho > bytes.len() || tamanho < 20 {
        return Err("GLB inválido: versão ou tamanho incompatível.".into());
    }
    let json_tamanho = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json_tipo = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    if json_tipo != 0x4e4f534a || json_tamanho > tamanho - 20 {
        return Err("GLB inválido: chunk JSON ausente ou truncado.".into());
    }
    let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + json_tamanho])
        .map_err(|e| format!("JSON interno do GLB inválido: {e}"))?;
    let skins = json["skins"].as_array().cloned().unwrap_or_default();
    let ossos = skins
        .iter()
        .map(|s| s["joints"].as_array().map_or(0, Vec::len))
        .sum();
    let tem_skin = !skins.is_empty();
    let tem_pesos = json["meshes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|m| m["primitives"].as_array().into_iter().flatten())
        .any(|p| {
            p["attributes"]["JOINTS_0"].is_number()
                && p["attributes"]["WEIGHTS_0"].is_number()
        });
    let animacoes = json["animations"].as_array().map_or(0, Vec::len);
    let valido = tem_skin && ossos > 0 && tem_pesos;
    Ok(RelatorioRig {
        ossos,
        tem_skin,
        tem_pesos,
        animacoes,
        valido,
    })
}
