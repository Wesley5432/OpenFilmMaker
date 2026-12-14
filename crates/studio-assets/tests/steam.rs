mod common;
use common::Tmp;
use std::path::{Path, PathBuf};
use studio_assets::{deadlock_em_pasta, encontrar_deadlock, parse_vdf, DEADLOCK_APPID};

fn escapar(p: &Path) -> String {
    p.display().to_string().replace('\\', "\\\\")
}

/// Monta uma raiz da Steam com as bibliotecas dadas; `com_jogo` diz quais têm o Deadlock.
fn montar_steam(raiz: &Path, bibliotecas: &[(PathBuf, bool)], com_vpk: bool) {
    let mut vdf = String::from("\"libraryfolders\"\n{\n");
    for (i, (lib, com_jogo)) in bibliotecas.iter().enumerate() {
        vdf.push_str(&format!(
            "\t\"{i}\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n",
            escapar(lib)
        ));
        if *com_jogo {
            vdf.push_str(&format!("\t\t\t\"{DEADLOCK_APPID}\"\t\t\"52000000000\"\n"));
        }
        vdf.push_str("\t\t\t\"228980\"\t\t\"1\"\n\t\t}\n\t}\n");
        let sa = lib.join("steamapps");
        std::fs::create_dir_all(&sa).unwrap();
        if *com_jogo {
            std::fs::write(
                sa.join(format!("appmanifest_{DEADLOCK_APPID}.acf")),
                "\"AppState\"\n{\n\t\"appid\"\t\t\"1422450\"\n\t\"installdir\"\t\t\"Deadlock\"\n\t\"buildid\"\t\t\"21233442\"\n}\n",
            )
            .unwrap();
            let citadel = sa
                .join("common")
                .join("Deadlock")
                .join("game")
                .join("citadel");
            std::fs::create_dir_all(&citadel).unwrap();
            if com_vpk {
                std::fs::write(citadel.join("pak01_dir.vpk"), b"x").unwrap();
            }
        }
    }
    vdf.push_str("}\n");
    std::fs::create_dir_all(raiz.join("steamapps")).unwrap();
    std::fs::write(raiz.join("steamapps").join("libraryfolders.vdf"), vdf).unwrap();
}

#[test]
fn vdf_basico() {
    let n = parse_vdf("// comentário\n\"A\" { \"b\" \"1\" \"C\" { \"d\" \"x y\" } }").unwrap();
    let a = n.get("a").unwrap();
    assert_eq!(a.get("B").unwrap().str(), Some("1"));
    assert_eq!(a.get("c").unwrap().get("d").unwrap().str(), Some("x y"));
}

#[test]
fn vdf_escapes() {
    let n = parse_vdf(r#""p" "D:\\Jogos Steam\\SteamLibrary" "q" "a\"b""#).unwrap();
    assert_eq!(
        n.get("p").unwrap().str(),
        Some(r"D:\Jogos Steam\SteamLibrary")
    );
    assert_eq!(n.get("q").unwrap().str(), Some("a\"b"));
}

#[test]
fn vdf_invalido_da_erro() {
    assert!(parse_vdf("\"a\" { \"b\" ").is_err());
}

#[test]
fn acha_em_segunda_biblioteca() {
    let t = Tmp::new("libs");
    let raiz = t.0.join("Steam");
    let lib2 = t.0.join("Jogos Steam ção").join("SteamLibrary");
    montar_steam(&raiz, &[(raiz.clone(), false), (lib2.clone(), true)], true);
    let inst = encontrar_deadlock(&[raiz]).unwrap();
    assert_eq!(inst.build_id, Some(21233442));
    assert_eq!(
        inst.pasta_app,
        lib2.join("steamapps").join("common").join("Deadlock")
    );
    assert_eq!(
        inst.vpk_principal,
        inst.pasta_app
            .join("game")
            .join("citadel")
            .join("pak01_dir.vpk")
    );
}

#[test]
fn sem_vpk_retorna_none() {
    let t = Tmp::new("semvpk");
    let raiz = t.0.join("Steam");
    montar_steam(&raiz, &[(raiz.clone(), true)], false);
    assert!(encontrar_deadlock(&[raiz]).is_none());
}

#[test]
fn sem_steam_retorna_none() {
    let t = Tmp::new("semsteam");
    assert!(encontrar_deadlock(&[t.0.join("nada"), t.0.join("nada2")]).is_none());
}

#[test]
fn pasta_manual_aceita_citadel_e_app() {
    let t = Tmp::new("manual");
    let raiz = t.0.join("Steam");
    montar_steam(&raiz, &[(raiz.clone(), true)], true);
    let app = raiz.join("steamapps").join("common").join("Deadlock");
    let a = deadlock_em_pasta(&app.join("game").join("citadel")).unwrap();
    let b = deadlock_em_pasta(&app).unwrap();
    assert_eq!(a.pasta_app, app);
    assert_eq!(a, b);
    assert_eq!(a.build_id, Some(21233442));
    assert!(deadlock_em_pasta(&t.0).is_none());
}
