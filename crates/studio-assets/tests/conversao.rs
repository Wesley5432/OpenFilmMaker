mod common;
use common::Tmp;
use std::io::Write;
use studio_assets::{detectar_modelo_sfm, verificar_rig};
use studio_core::StudioDirs;

fn glb_minimo(json: &str) -> Vec<u8> {
    let mut json_bytes = json.as_bytes().to_vec();
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let total = 12 + 8 + json_bytes.len();
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"glTF");
    bytes.extend_from_slice(&2u32.to_le_bytes());
    bytes.extend_from_slice(&(total as u32).to_le_bytes());
    bytes.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&0x4e4f_534a_u32.to_le_bytes());
    bytes.extend_from_slice(&json_bytes);
    bytes
}

#[test]
fn modelo_sfm_encontra_mdl_e_dmx() {
    let t = Tmp::new("sfm-ok");
    let pasta = t.0.join("modelo");
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::File::create(pasta.join("personagem.MDL")).unwrap();
    std::fs::File::create(pasta.join("corrida.dmx")).unwrap();
    let modelo = detectar_modelo_sfm(&pasta).unwrap();
    assert!(modelo.mdl.ends_with("personagem.MDL"));
    assert_eq!(modelo.dmxs.len(), 1);
}

#[test]
fn pasta_sem_mdl_eh_erro_claro() {
    let t = Tmp::new("sfm-vazio");
    let erro = detectar_modelo_sfm(&t.0).unwrap_err();
    assert!(erro.contains("modelo"), "{erro}");
}

#[test]
fn rig_valido_e_reprovado() {
    let t = Tmp::new("sfm-rig");
    let valido = t.0.join("valido.glb");
    let mut f = std::fs::File::create(&valido).unwrap();
    f.write_all(&glb_minimo(
        r#"{"meshes":[{"primitives":[{"attributes":{"JOINTS_0":0,"WEIGHTS_0":1}}]}],"skins":[{"joints":[0,1]}],"animations":[{}]}"#,
    ))
    .unwrap();
    let r = verificar_rig(&valido).unwrap();
    assert!(r.valido && r.ossos == 2 && r.tem_pesos && r.animacoes == 1);

    let invalido = t.0.join("invalido.glb");
    let mut f = std::fs::File::create(&invalido).unwrap();
    f.write_all(&glb_minimo(
        r#"{"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#,
    ))
    .unwrap();
    let r = verificar_rig(&invalido).unwrap();
    assert!(!r.valido && !r.tem_skin && !r.tem_pesos);
}

#[test]
fn pacote_workshop_gera_pacote_com_manifesto() {
    let t = Tmp::new("sfm-pacote");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let origem = t.0.join("origem");
    std::fs::create_dir_all(&origem).unwrap();
    let glb = origem.join("personagem.glb");
    let mut f = std::fs::File::create(&glb).unwrap();
    f.write_all(&glb_minimo("{}")).unwrap();
    drop(f);
    std::fs::write(origem.join("textura.png"), b"png").unwrap();
    let pacote = studio_assets::empacotar_workshop(&dirs, "meu_pacote", &glb).unwrap();
    assert!(pacote.join("personagem.glb").is_file());
    let manifesto = std::fs::read_to_string(pacote.join("manifesto.txt")).unwrap();
    assert!(manifesto.contains("nome=meu_pacote"));
    assert!(manifesto.contains("origem=sfm"));
    assert!(manifesto.contains("arquivo=personagem.glb"));
    assert!(manifesto.contains("arquivo=textura.png"));
}
