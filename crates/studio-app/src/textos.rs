//! Textos da interface (pt-BR). Ficam aqui para facilitar a tradução depois.

pub const TITULO_JANELA: &str = "Studio";
pub const PAINEL_ASSETS: &str = "Assets";
pub const PAINEL_TAREFAS: &str = "Tarefas";
pub const SEM_WGPU: &str = "O renderer wgpu não iniciou nesta máquina.";
pub const NENHUMA_TAREFA: &str = "Nenhuma tarefa em andamento.";
pub const TELA_CENA: &str = "Cena";
pub const TELA_WORKSHOP: &str = "Workshop";
pub const TELA_FERRAMENTAS: &str = "Ferramentas";
pub const MOSTRAR_ASSETS: &str = "Assets";
pub const MOSTRAR_TAREFAS: &str = "Tarefas";
pub const WORKSHOP_PASTA: &str = "Pasta do modelo SFM (com .mdl e .dmx):";
pub const WORKSHOP_INSPECIONAR: &str = "Inspecionar modelo";
pub const WORKSHOP_EMPACOTAR: &str = "Empacotar workshop";
pub const WORKSHOP_VER_CENA: &str = "Ver na Cena";
pub const WORKSHOP_SEM_RESULTADO: &str = "Nenhuma validação feita ainda.";
pub const WORKSHOP_RIG_INVALIDO: &str = "Rig inválido";
pub const WORKSHOP_CONVERSAO_NAO_HABILITADA: &str = "A conversão Source 1 (.mdl/.dmx) → Source 2 ainda não está habilitada: o Source2Viewer disponível só está integrado para assets Source 2 de VPK. Nenhuma conversão será simulada.";

pub const DEADLOCK_NAO_ENCONTRADO: &str = "Deadlock não encontrado.";
pub const ESCOLHER_PASTA: &str = "Cole a pasta do Deadlock (ou game/citadel):";
pub const USAR_PASTA: &str = "Usar esta pasta";
pub const PASTA_INVALIDA: &str = "Essa pasta não tem game/citadel/pak01_dir.vpk.";
pub const INDEXANDO: &str = "Indexando…";
pub const BUSCAR: &str = "Buscar…";
pub const ABA_HEROIS: &str = "Heróis";
pub const ABA_PROPS: &str = "Props";
pub const ABA_MAPAS: &str = "Mapas";
pub const ABA_OUTROS: &str = "Outros";
pub const DICA_IMPORTAR: &str = "Duplo clique importa para o cache.";
pub const JOGO_ATUALIZADO: &str =
    "O jogo foi atualizado depois do clone. Clone de novo para usar a versão nova.";
pub const PRECISA_S2V: &str = "Instale o Source2Viewer-CLI na tela Ferramentas para importar.";

pub const FERRAMENTA_OK: &str = "pronto";
pub const FERRAMENTA_FALTA: &str = "não encontrado";
pub const INSTALAR: &str = "Instalar";
pub const BLENDER_FALTA: &str = "Não encontrado — instale o Blender 4.x ou 5.x";
pub const SEM_PACOTE: &str = "sem pacote para este sistema";
pub const ORIGEM_JOGO: &str = "Origem dos arquivos do jogo";
pub const ORIGEM_AUTO: &str = "Automático";
pub const ORIGEM_INSTALL: &str = "Instalação (só leitura)";
pub const ORIGEM_CLONE: &str = "Clone em vpk_mirror/";
pub const CLONAR: &str = "Clonar VPKs…";
pub const CANCELAR: &str = "Cancelar";
pub const TENTAR_DE_NOVO: &str = "Tentar de novo";
