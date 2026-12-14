mod common;
use common::Tmp;
use std::path::Path;
use studio_assets::{categorizar, indice_cacheado, ler_diretorio_vpk, Categoria, Indice};
use studio_core::StudioDirs;

struct Arq<'a> {
    ext: &'a str,
    pasta: &'a str,
    nome: &'a str,
    crc: u32,
    preload: &'a [u8],
    tamanho: u32,
    arquivo: u16,
}

/// Monta um `_dir.vpk` versão 2 com os arquivos dados (agrupados na ordem recebida).
fn vpk_v2(arqs: &[Arq]) -> Vec<u8> {
    let mut arvore = Vec::new();
    let mut exts: Vec<&str> = arqs.iter().map(|a| a.ext).collect();
    exts.dedup();
    for ext in exts {
        arvore.extend_from_slice(ext.as_bytes());
        arvore.push(0);
        let mut pastas: Vec<&str> = arqs
            .iter()
            .filter(|a| a.ext == ext)
            .map(|a| a.pasta)
            .collect();
        pastas.dedup();
        for pasta in pastas {
            arvore.extend_from_slice(pasta.as_bytes());
            arvore.push(0);
            for a in arqs.iter().filter(|a| a.ext == ext && a.pasta == pasta) {
                arvore.extend_from_slice(a.nome.as_bytes());
                arvore.push(0);
                arvore.extend_from_slice(&a.crc.to_le_bytes());
                arvore.extend_from_slice(&(a.preload.len() as u16).to_le_bytes());
                arvore.extend_from_slice(&a.arquivo.to_le_bytes());
                arvore.extend_from_slice(&0u32.to_le_bytes());
                arvore.extend_from_slice(&a.tamanho.to_le_bytes());
                arvore.extend_from_slice(&0xFFFFu16.to_le_bytes());
                arvore.extend_from_slice(a.preload);
            }
            arvore.push(0);
        }
        arvore.push(0);
    }
    arvore.push(0);
    let mut out = Vec::new();
    for v in [0x55AA1234u32, 2, arvore.len() as u32, 0, 0, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&arvore);
    out
}

fn amostra() -> Vec<u8> {
    vpk_v2(&[
        Arq {
            ext: "txt",
            pasta: " ",
            nome: "LeiaMe",
            crc: 1,
            preload: &[],
            tamanho: 10,
            arquivo: 0x7FFF,
        },
        Arq {
            ext: "vmdl_c",
            pasta: "models/heroes_staging/haze",
            nome: "haze",
            crc: 0xDEADBEEF,
            preload: &[1, 2, 3, 4],
            tamanho: 100,
            arquivo: 3,
        },
        Arq {
            ext: "vpk",
            pasta: "maps",
            nome: "dl_hideout",
            crc: 7,
            preload: &[],
            tamanho: 5,
            arquivo: 1,
        },
    ])
}

#[test]
fn le_vpk_sintetico() {
    let t = Tmp::new("vpk");
    let p = t.0.join("pak01_dir.vpk");
    std::fs::write(&p, amostra()).unwrap();
    let e = ler_diretorio_vpk(&p).unwrap();
    assert_eq!(e.len(), 3);
    assert_eq!(e[0].caminho, "leiame.txt");
    assert_eq!((e[0].crc, e[0].tamanho, e[0].arquivo), (1, 10, 0x7FFF));
    assert_eq!(e[1].caminho, "models/heroes_staging/haze/haze.vmdl_c");
    assert_eq!((e[1].crc, e[1].tamanho, e[1].arquivo), (0xDEADBEEF, 104, 3));
    assert_eq!(e[2].caminho, "maps/dl_hideout.vpk");
}

#[test]
fn assinatura_invalida_da_erro() {
    let t = Tmp::new("vpkruim");
    let p = t.0.join("ruim.vpk");
    std::fs::write(&p, [0u8; 40]).unwrap();
    let erro = ler_diretorio_vpk(&p).unwrap_err().to_string();
    assert!(erro.contains("assinatura"), "{erro}");
}

#[test]
fn vpk_truncado_da_erro() {
    let t = Tmp::new("vpktrunc");
    let p = t.0.join("t.vpk");
    let mut b = amostra();
    b.truncate(b.len() - 20);
    std::fs::write(&p, b).unwrap();
    assert!(ler_diretorio_vpk(&p).is_err());
}

#[test]
fn categorias() {
    let casos = [
        ("models/heroes_staging/haze/haze.vmdl_c", Categoria::Heroi),
        ("models/heroes/abrams/abrams.vmdl_c", Categoria::Heroi),
        ("models/props/crate/crate.vmdl_c", Categoria::Prop),
        ("maps/dl_hideout.vpk", Categoria::Mapa),
        ("materials/x.vmat_c", Categoria::Outro),
        ("models/heroes_staging/haze/haze.vmat_c", Categoria::Outro),
    ];
    for (c, esperado) in casos {
        assert_eq!(categorizar(c), esperado, "{c}");
    }
}

#[test]
fn indice_busca_e_categoria() {
    let t = Tmp::new("idx");
    let p = t.0.join("pak01_dir.vpk");
    std::fs::write(&p, amostra()).unwrap();
    let idx = Indice {
        build_id: None,
        entradas: ler_diretorio_vpk(&p).unwrap(),
    };
    assert_eq!(idx.por_categoria(Categoria::Heroi).count(), 1);
    assert_eq!(idx.buscar("HAZE").len(), 1);
    assert_eq!(idx.buscar("nada").len(), 0);
}

#[test]
fn indice_reaproveita_cache() {
    let t = Tmp::new("idxcache");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let p = t.0.join("pak01_dir.vpk");
    std::fs::write(&p, amostra()).unwrap();
    let a = indice_cacheado(&dirs, &p, Some(42)).unwrap();
    assert!(dirs.cache().join("indice-42.txt").is_file());
    std::fs::remove_file(&p).unwrap();
    let b = indice_cacheado(&dirs, Path::new(&p), Some(42)).unwrap();
    assert_eq!(a, b);
    assert!(
        indice_cacheado(&dirs, &p, Some(43)).is_err(),
        "build novo exige ler o VPK"
    );
}
