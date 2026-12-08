# RustGram

<div align="center">

![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=white)
![Telegram](https://img.shields.io/badge/Telegram-API-26A5E4?logo=telegram&logoColor=white)
![Plataforma](https://img.shields.io/badge/plataforma-Linux%20%7C%20Windows%20%7C%20macOS-1f2937)

**Um cliente Telegram rápido, focado em produtividade e escrito em Rust.**

Use o RustGram no terminal com uma interface TUI em painéis ou em uma janela desktop com egui.

[Recursos](#recursos) · [Captura de tela](#captura-de-tela) · [Instalação](#instalação) · [Uso](#uso) · [Comandos](#comandos) · [Configuração](#configuração)

</div>

## Por que RustGram?

O RustGram foi criado para conversas que acontecem em um fluxo de trabalho intenso:

- navegação rápida pelo teclado;
- várias conversas abertas em painéis;
- distribuição vertical ou horizontal de telas;
- interface leve e responsiva;
- recursos úteis diretamente no terminal;
- persistência da disposição da interface e das preferências.

## Captura de tela

![Interface do RustGram](docs/screenshot.svg)

## Recursos

### Interface desktop

- autenticação guiada para API ID, API Hash, telefone e código;
- suporte ao processo de login em duas etapas;
- navegação por contatos, grupos e canais;
- envio e recebimento de mensagens;
- layout desktop nativo com egui/eframe.

### Terminal

- painel lateral com conversas não lidas, ativas, outras e silenciadas;
- divisão vertical e horizontal;
- alternância rápida entre painéis;
- ajuste da largura da lista de conversas;
- suporte a mouse e teclado;
- resposta, edição, exclusão e encaminhamento de mensagens;
- busca dentro da conversa;
- aliases para nomes de remetentes;
- filtros por mídia, remetente ou links;
- abertura de mídias e pré-visualização gráfica no terminal compatível com Kitty;
- indicadores de reação, notificações, emojis, timestamps e números de linha;
- modo compacto e opções de borda/cores.

## Instalação

### Pré-requisitos

- Rust estável;
- Cargo;
- uma conta do Telegram;
- API ID e API Hash obtidos em <https://my.telegram.org>.

Clone o projeto e compile:

```bash
git clone https://github.com/hebert1934/RustGram.git
cd RustGram
cargo build --release
```

## Uso

### Interface desktop

```bash
cargo run --release --bin telegram_client_rs_gui
```

Na primeira execução, informe suas credenciais da API. Depois, entre com seu número de telefone no formato internacional, confirme o código recebido no Telegram e, se necessário, forneça a senha de verificação em duas etapas.

### Terminal

```bash
cargo run --release
```

Na primeira execução pelo terminal, o programa solicita o API ID e o API Hash caso ainda não exista um arquivo de configuração.

## Atalhos do terminal

| Recurso | Atalho |
|---|---|
| Sair | `Ctrl+Q` |
| Atualizar conversas | `Ctrl+R` |
| Mostrar/ocultar ajuda | `Ctrl+H` |
| Alternar painel focado | `Tab` / `Shift+Tab` |
| Painel anterior/próximo | `Alt+←` / `Alt+→` |
| Dividir verticalmente | `Ctrl+V` |
| Dividir horizontalmente | `Ctrl+B` |
| Alternar direção da divisão | `Ctrl+K` |
| Fechar painel | `Ctrl+W` |
| Limpar painel | `Ctrl+L` |
| Redimensionar lista de chats | `Ctrl+←` / `Ctrl+→` |
| Rolar mensagens | `PageUp` / `PageDown` |
| Alternar reações | `Ctrl+E` |
| Alternar notificações | `Ctrl+N` |
| Alternar modo compacto | `Ctrl+D` |
| Alternar emojis | `Ctrl+O` |
| Alternar números de linha | `Ctrl+G` |
| Alternar timestamps | `Ctrl+T` |
| Alternar cores de usuário | `Ctrl+U` |
| Alternar bordas | `Ctrl+Y` |
| Mostrar/ocultar lista | `Ctrl+S` |
| Mostrar/ocultar contagem de não lidas | `Ctrl+M` |
| Silenciar conversa selecionada | `Ctrl+P` |

Use `Enter` para abrir uma conversa ou enviar uma mensagem e `Alt+Enter` para inserir uma nova linha.

### Pré-visualização no Kitty

Com uma mídia aberta no terminal compatível com o protocolo gráfico do Kitty:

| Ação | Atalho |
|---|---|
| Fechar | `Esc` |
| Aumentar zoom | `+` ou `=` |
| Reduzir zoom | `-` |
| Próxima imagem | `N` ou `→` |
| Imagem anterior | `P` ou `←` |

## Comandos

Execute os comandos digitando `/comando` no campo de mensagem da conversa atual.

| Comando | Descrição |
|---|---|
| `/reply N [texto]` ou `/r N [texto]` | Responder à mensagem número `N` |
| `/search texto` ou `/s texto` | Buscar mensagens na conversa atual |
| `/media N` ou `/m N` | Baixar/abrir mídia da mensagem `N` |
| `/edit N texto` ou `/e N texto` | Editar a mensagem `N` |
| `/delete N` ou `/d N` | Excluir a mensagem `N` |
| `/alias N nome` | Criar um apelido para o remetente da mensagem `N` |
| `/unalias N` | Remover o apelido do remetente |
| `/filter tipo` | Filtrar por `media`, `sender` ou `link` |
| `/filter off` | Desativar o filtro |
| `/new @usuario` | Abrir uma conversa direta |
| `/newgroup nome` | Criar um grupo |
| `/add @usuario` | Adicionar usuário ao grupo atual |
| `/kick @usuario` ou `/remove @usuario` | Remover usuário do grupo atual |
| `/members` | Listar participantes do grupo atual |
| `/forward N @usuario` ou `/fwd N @usuario` | Encaminhar a mensagem `N` |

Os números das mensagens são locais à visualização atual e correspondem à ordem exibida pelo RustGram.

## Configuração

O RustGram procura primeiro por `telegram_config.json` no diretório atual. Caso não exista, utiliza o diretório de configuração padrão do sistema.

Arquivos usados:

| Arquivo | Conteúdo |
|---|---|
| `telegram_config.json` | API ID, API Hash, telefone e preferências |
| `telegram_session.session` | Sessão autenticada |
| `telegram_layout.json` | Painéis, foco e conversas silenciadas |
| `telegram_aliases.json` | Apelidos dos remetentes |

Exemplo mínimo de credenciais:

```json
{
  "api_id": 123456,
  "api_hash": "sua_api_hash"
}
```

> Mantenha o API Hash e os arquivos de sessão em segurança. Não faça commit de credenciais ou sessões reais.

## Estrutura do projeto

```text
src/
├── main.rs           Interface TUI e loop de eventos
├── gui_main.rs       Ponto de entrada da interface desktop
├── gui.rs            Interface egui/eframe
├── app.rs            Estado, painéis e fluxo da TUI
├── commands.rs       Tratamento dos comandos /
├── telegram.rs       Integração com a API do Telegram
├── config.rs         Credenciais e preferências
├── persistence.rs    Layout, aliases e estado da aplicação
├── split_view.rs     Árvore e renderização dos painéis
├── formatting.rs     Formatação e quebra de mensagens
├── kitty_preview.rs  Pré-visualização gráfica no Kitty
├── widgets.rs        Estruturas de chats e mensagens
└── utils.rs          Helpers e notificações
```

## Desenvolvimento

```bash
cargo build
cargo test
cargo check
cargo fmt
cargo clippy
```

Para validar apenas o binário desktop:

```bash
cargo check --bin telegram_client_rs_gui
```

## Contribuições

Contribuições são bem-vindas. Abra uma issue para discutir mudanças maiores e envie pull requests com alterações focadas e testes quando aplicável.
