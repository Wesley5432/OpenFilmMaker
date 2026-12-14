//! Leitor do diretório de um pacote VPK (versões 1 e 2), só para listar arquivos.

use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaVpk {
    /// Caminho dentro do VPK, em minúsculas e com `/`.
    pub caminho: String,
    pub crc: u32,
    /// Tamanho total (bytes de preload + bytes no arquivo de dados).
    pub tamanho: u32,
    /// Índice do `pak01_NNN.vpk` (0x7FFF = dentro do próprio `_dir.vpk`).
    pub arquivo: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpkErro(pub String);
impl fmt::Display for VpkErro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VPK inválido: {}", self.0)
    }
}
impl std::error::Error for VpkErro {}

const ASSINATURA: u32 = 0x55AA1234;

struct Leitor<'a> {
    b: &'a [u8],
    i: usize,
}

impl Leitor<'_> {
    fn bytes(&mut self, n: usize) -> Result<&[u8], VpkErro> {
        let fim = self.i.checked_add(n).filter(|f| *f <= self.b.len());
        let fim = fim.ok_or_else(|| VpkErro("arquivo truncado".into()))?;
        let s = &self.b[self.i..fim];
        self.i = fim;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, VpkErro> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, VpkErro> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    fn texto(&mut self) -> Result<String, VpkErro> {
        let resto = &self.b[self.i.min(self.b.len())..];
        let n = resto
            .iter()
            .position(|&c| c == 0)
            .ok_or_else(|| VpkErro("texto sem fim".into()))?;
        let s = String::from_utf8_lossy(&resto[..n]).into_owned();
        self.i += n + 1;
        Ok(s)
    }
}

pub fn ler_diretorio_vpk(
    caminho: &Path,
) -> Result<Vec<EntradaVpk>, Box<dyn std::error::Error + Send + Sync>> {
    let dados = std::fs::read(caminho)?;
    Ok(ler_bytes(&dados)?)
}

fn ler_bytes(dados: &[u8]) -> Result<Vec<EntradaVpk>, VpkErro> {
    let mut l = Leitor { b: dados, i: 0 };
    if l.u32()? != ASSINATURA {
        return Err(VpkErro("assinatura não confere (não é um _dir.vpk)".into()));
    }
    let versao = l.u32()?;
    let tamanho_arvore = l.u32()? as usize;
    match versao {
        1 => {}
        2 => {
            l.bytes(16)?;
        }
        v => return Err(VpkErro(format!("versão {v} não suportada"))),
    }
    let fim_arvore = l.i + tamanho_arvore;
    if fim_arvore > dados.len() {
        return Err(VpkErro("arquivo truncado".into()));
    }
    let mut out = Vec::new();
    loop {
        let ext = l.texto()?;
        if ext.is_empty() {
            break;
        }
        loop {
            let pasta = l.texto()?;
            if pasta.is_empty() {
                break;
            }
            loop {
                let nome = l.texto()?;
                if nome.is_empty() {
                    break;
                }
                let crc = l.u32()?;
                let preload = l.u16()?;
                let arquivo = l.u16()?;
                let _offset = l.u32()?;
                let tamanho = l.u32()?;
                if l.u16()? != 0xFFFF {
                    return Err(VpkErro(format!("terminador errado em {nome}")));
                }
                l.bytes(preload as usize)?;
                let mut c = String::new();
                if pasta != " " {
                    c.push_str(&pasta);
                    c.push('/');
                }
                c.push_str(&nome);
                if ext != " " {
                    c.push('.');
                    c.push_str(&ext);
                }
                out.push(EntradaVpk {
                    caminho: c.replace('\\', "/").to_lowercase(),
                    crc,
                    tamanho: tamanho + preload as u32,
                    arquivo,
                });
            }
        }
    }
    if l.i > fim_arvore {
        return Err(VpkErro("árvore maior que o cabeçalho diz".into()));
    }
    Ok(out)
}
