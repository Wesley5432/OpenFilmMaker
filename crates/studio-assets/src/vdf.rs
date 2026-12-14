//! Leitor do formato KeyValues em texto da Steam (`.vdf`, `.acf`).

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VdfNode {
    Valor(String),
    Bloco(Vec<(String, VdfNode)>),
}

impl VdfNode {
    /// Filho pela chave, sem diferenciar maiúsculas.
    pub fn get(&self, chave: &str) -> Option<&VdfNode> {
        match self {
            VdfNode::Bloco(itens) => itens
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(chave))
                .map(|(_, v)| v),
            VdfNode::Valor(_) => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            VdfNode::Valor(s) => Some(s),
            VdfNode::Bloco(_) => None,
        }
    }

    pub fn itens(&self) -> &[(String, VdfNode)] {
        match self {
            VdfNode::Bloco(itens) => itens,
            VdfNode::Valor(_) => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdfErro(pub String);

impl fmt::Display for VdfErro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VDF inválido: {}", self.0)
    }
}
impl std::error::Error for VdfErro {}

#[derive(Debug, PartialEq)]
enum Tok {
    Texto(String),
    Abre,
    Fecha,
}

fn tokens(texto: &str) -> Result<Vec<Tok>, VdfErro> {
    let mut out = Vec::new();
    let mut it = texto.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            c if c.is_whitespace() => {}
            '{' => out.push(Tok::Abre),
            '}' => out.push(Tok::Fecha),
            '/' if it.peek() == Some(&'/') => {
                for c in it.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let mut s = String::new();
                loop {
                    match it.next() {
                        None => return Err(VdfErro("aspas sem fechar".into())),
                        Some('"') => break,
                        Some('\\') => match it.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some(o) => s.push(o),
                            None => return Err(VdfErro("escape no fim do arquivo".into())),
                        },
                        Some(o) => s.push(o),
                    }
                }
                out.push(Tok::Texto(s));
            }
            _ => {
                // Texto sem aspas até espaço ou chave.
                let mut s = String::from(c);
                while let Some(&p) = it.peek() {
                    if p.is_whitespace() || p == '{' || p == '}' || p == '"' {
                        break;
                    }
                    s.push(p);
                    it.next();
                }
                out.push(Tok::Texto(s));
            }
        }
    }
    Ok(out)
}

fn bloco(toks: &[Tok], i: &mut usize, dentro: bool) -> Result<VdfNode, VdfErro> {
    let mut itens = Vec::new();
    loop {
        match toks.get(*i) {
            None if dentro => return Err(VdfErro("bloco sem fechar".into())),
            None => return Ok(VdfNode::Bloco(itens)),
            Some(Tok::Fecha) if dentro => {
                *i += 1;
                return Ok(VdfNode::Bloco(itens));
            }
            Some(Tok::Fecha) => return Err(VdfErro("'}' sobrando".into())),
            Some(Tok::Abre) => return Err(VdfErro("'{' sem chave".into())),
            Some(Tok::Texto(k)) => {
                *i += 1;
                let valor = match toks.get(*i) {
                    Some(Tok::Texto(v)) => {
                        *i += 1;
                        VdfNode::Valor(v.clone())
                    }
                    Some(Tok::Abre) => {
                        *i += 1;
                        bloco(toks, i, true)?
                    }
                    _ => return Err(VdfErro(format!("chave '{k}' sem valor"))),
                };
                itens.push((k.clone(), valor));
            }
        }
    }
}

pub fn parse_vdf(texto: &str) -> Result<VdfNode, VdfErro> {
    let toks = tokens(texto)?;
    let mut i = 0;
    bloco(&toks, &mut i, false)
}
