mod common;
use common::Tmp;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(unix)]
use studio_assets::espaco_livre_real;
use studio_assets::{
    clonar, clone_desatualizado, vpk_em_uso, ConfigStudio, DeadlockInstall, ModoOrigem,
};
use studio_core::{JobCtx, JobMsg, StudioDirs};

fn jogo_falso(base: &Path, build: u64) -> DeadlockInstall {
    let app = base.join("steamapps").join("common").join("Deadlock");
    let citadel = app.join("game").join("citadel");
    std::fs::create_dir_all(&citadel).unwrap();
    std::fs::write(citadel.join("pak01_dir.vpk"), vec![1u8; 1000]).unwrap();
    std::fs::write(citadel.join("pak01_000.vpk"), vec![2u8; 300_000]).unwrap();
    std::fs::write(citadel.join("pak01_001.vpk"), vec![3u8; 5000]).unwrap();
    std::fs::write(citadel.join("gameinfo.gi"), b"nao copiar").unwrap();
    DeadlockInstall {
        vpk_principal: citadel.join("pak01_dir.vpk"),
        pasta_app: app,
        build_id: Some(build),
    }
}

fn ctx() -> (JobCtx, std::sync::mpsc::Receiver<JobMsg>, Arc<AtomicBool>) {
    let flag = Arc::new(AtomicBool::new(false));
    let (c, rx) = JobCtx::com_cancelamento(flag.clone());
    (c, rx, flag)
}

fn conteudo(p: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(p)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn auto_usa_instalacao_sem_clone() {
    let t = Tmp::new("auto1");
    let inst = jogo_falso(&t.0.join("steam"), 1);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    assert_eq!(
        vpk_em_uso(&dirs, &inst, ModoOrigem::Auto).caminho,
        inst.vpk_principal
    );
    assert_eq!(
        vpk_em_uso(&dirs, &inst, ModoOrigem::Install).caminho,
        inst.vpk_principal
    );
    assert_eq!(
        vpk_em_uso(&dirs, &inst, ModoOrigem::Clone).caminho,
        dirs.vpk_mirror().join("pak01_dir.vpk")
    );
}

#[test]
fn auto_usa_clone_quando_existe() {
    let t = Tmp::new("auto2");
    let inst = jogo_falso(&t.0.join("steam"), 1);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    std::fs::create_dir_all(dirs.vpk_mirror()).unwrap();
    std::fs::write(dirs.vpk_mirror().join("pak01_dir.vpk"), b"x").unwrap();
    assert_eq!(
        vpk_em_uso(&dirs, &inst, ModoOrigem::Auto).caminho,
        dirs.vpk_mirror().join("pak01_dir.vpk")
    );
}

#[test]
fn clona_e_pula_existentes() {
    let t = Tmp::new("clone");
    let inst = jogo_falso(&t.0.join("steam"), 77);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    std::fs::create_dir_all(dirs.vpk_mirror()).unwrap();
    std::fs::copy(
        inst.pasta_app.join("game/citadel/pak01_001.vpk"),
        dirs.vpk_mirror().join("pak01_001.vpk"),
    )
    .unwrap();
    let (c, rx, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    let logs: Vec<String> = rx
        .try_iter()
        .filter_map(|m| {
            if let JobMsg::Log(s) = m {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        logs.iter().filter(|l| l.starts_with("copiado")).count(),
        2,
        "{logs:?}"
    );
    assert_eq!(
        logs.iter().filter(|l| l.starts_with("já existe")).count(),
        1,
        "{logs:?}"
    );
    let mut origem = conteudo(&inst.pasta_app.join("game/citadel"));
    origem.retain(|(n, _)| n.ends_with(".vpk"));
    let mut copia = conteudo(&dirs.vpk_mirror());
    let build = copia
        .iter()
        .find(|(n, _)| n == "build.txt")
        .cloned()
        .unwrap();
    assert_eq!(build.1, b"77");
    copia.retain(|(n, _)| n.ends_with(".vpk"));
    assert_eq!(origem, copia);
}

#[test]
fn recusa_sem_espaco() {
    let t = Tmp::new("espaco");
    let inst = jogo_falso(&t.0.join("steam"), 1);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let (c, _, _) = ctx();
    let r = clonar(&dirs, &inst, &|_| 10, &c);
    assert!(r.is_err());
    let n = std::fs::read_dir(dirs.vpk_mirror())
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(n, 0);
}

#[test]
fn cancelamento_apaga_parcial() {
    let t = Tmp::new("cancel");
    let inst = jogo_falso(&t.0.join("steam"), 1);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let (c, _, flag) = ctx();
    // Cancela logo depois da checagem de espaço: a cópia começa e precisa parar.
    let r = clonar(
        &dirs,
        &inst,
        &|_| {
            flag.store(true, Ordering::SeqCst);
            u64::MAX
        },
        &c,
    );
    assert!(r.is_err());
    let restos: Vec<_> = std::fs::read_dir(dirs.vpk_mirror())
        .map(|d| d.map(|e| e.unwrap().file_name()).collect())
        .unwrap_or_default();
    assert!(
        restos
            .iter()
            .all(|n| !n.to_string_lossy().ends_with(".part")),
        "{restos:?}"
    );
    assert!(!dirs.vpk_mirror().join("pak01_dir.vpk").exists());
}

#[test]
fn origem_intacta() {
    let t = Tmp::new("intacta");
    let inst = jogo_falso(&t.0.join("steam"), 1);
    let antes = conteudo(&inst.pasta_app.join("game/citadel"));
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let (c, _, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    assert_eq!(antes, conteudo(&inst.pasta_app.join("game/citadel")));
}

#[test]
fn desatualizado_quando_build_muda() {
    let t = Tmp::new("build");
    let mut inst = jogo_falso(&t.0.join("steam"), 5);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    assert!(
        !clone_desatualizado(&dirs, &inst),
        "sem clone não há o que atualizar"
    );
    let (c, _, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    assert!(!clone_desatualizado(&dirs, &inst));
    inst.build_id = Some(6);
    assert!(clone_desatualizado(&dirs, &inst));
}

#[test]
fn config_ida_e_volta() {
    let t = Tmp::new("cfg");
    let dirs = StudioDirs::from_root(t.0.clone());
    let cfg = ConfigStudio {
        modo_origem: ModoOrigem::Clone,
        pasta_deadlock: Some(t.0.join("Jogos \"Steam\"").join("ção")),
    };
    cfg.salvar(&dirs).unwrap();
    assert_eq!(ConfigStudio::carregar(&dirs), cfg);
}

#[test]
fn config_invalida_usa_padrao() {
    let t = Tmp::new("cfg2");
    let dirs = StudioDirs::from_root(t.0.clone());
    std::fs::create_dir_all(dirs.config()).unwrap();
    std::fs::write(dirs.config().join("studio.ron"), "lixo {{{").unwrap();
    let c = ConfigStudio::carregar(&dirs);
    assert_eq!(c.modo_origem, ModoOrigem::Auto);
    assert_eq!(c.pasta_deadlock, None);
}

#[cfg(unix)]
#[test]
fn espaco_livre_real_funciona() {
    assert!(espaco_livre_real(&std::env::temp_dir()) > 0);
}

#[cfg(unix)]
#[test]
fn part_symlink_antigo_nao_estraga_o_jogo() {
    let t = Tmp::new("partlink");
    let inst = jogo_falso(&t.0.join("steam"), 1);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    std::fs::create_dir_all(dirs.vpk_mirror()).unwrap();
    let alvo = inst.pasta_app.join("game/citadel/pak01_000.vpk");
    let antes = std::fs::read(&alvo).unwrap();
    std::os::unix::fs::symlink(&alvo, dirs.vpk_mirror().join("pak01_000.vpk.part")).unwrap();
    std::os::unix::fs::symlink(&alvo, dirs.vpk_mirror().join("build.txt")).unwrap();
    let (c, _, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    assert_eq!(std::fs::read(&alvo).unwrap(), antes);
}

#[test]
fn auto_com_clone_antigo_informa_build_do_clone() {
    let t = Tmp::new("stale");
    let mut inst = jogo_falso(&t.0.join("steam"), 5);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let (c, _, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    inst.build_id = Some(6);
    let uso = vpk_em_uso(&dirs, &inst, ModoOrigem::Auto);
    assert_eq!(uso.caminho, dirs.vpk_mirror().join("pak01_dir.vpk"));
    assert_eq!(uso.build_id, Some(5));
    let uso = vpk_em_uso(&dirs, &inst, ModoOrigem::Install);
    assert_eq!(
        (uso.caminho, uso.build_id),
        (inst.vpk_principal.clone(), Some(6))
    );
}

#[test]
fn build_novo_recopia_mesmo_com_mesmo_tamanho() {
    let t = Tmp::new("recopia");
    let mut inst = jogo_falso(&t.0.join("steam"), 5);
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let (c, _, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    let chunk = inst.pasta_app.join("game/citadel/pak01_001.vpk");
    std::fs::write(&chunk, vec![9u8; 5000]).unwrap(); // mesmo tamanho, conteúdo novo
    inst.build_id = Some(6);
    let (c, _, _) = ctx();
    clonar(&dirs, &inst, &|_| u64::MAX, &c).unwrap();
    assert_eq!(
        std::fs::read(dirs.vpk_mirror().join("pak01_001.vpk")).unwrap(),
        vec![9u8; 5000]
    );
}
