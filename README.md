# ClipX · v0.1 Alpha

Gerenciador de downloads em Rust com interface desktop em inglês. O yt-dlp extrai as informações e os fluxos de mídia, e o FFmpeg faz a mesclagem e a conversão.

## Fedora Linux e fish

Use uma sessão gráfica Wayland ou X11 e um driver Vulkan funcional. A validação foi feita no Fedora 45 com Rust 1.100. Para desenvolvimento, instale as ferramentas do sistema. Se já usa os pacotes completos do FFmpeg, mantenha-os no lugar de ffmpeg-free.

```fish
sudo dnf install gcc gcc-c++ make cmake pkgconf-pkg-config clang-devel perl-core git curl fish
sudo dnf install fontconfig-devel freetype-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel libX11-devel libxcb-devel openssl-devel mesa-vulkan-drivers vulkan-loader
sudo dnf install yt-dlp ffmpeg-free
```

Instale o toolchain estável pelo rustup caso ainda não tenha Rust. Para uma instalação nova, reabra o fish ou carregue o ambiente.

```fish
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env.fish
rustup default stable
rustup component add rustfmt clippy
yt-dlp --version
ffmpeg -version
ffprobe -version
```

Na raiz do repositório, execute

```fish
cargo build --workspace --locked
cargo run --locked
```

O pacote padrão é clipx-app. Para abrir uma compilação existente, use `./target/debug/clipx-app`. Para uma compilação otimizada, use `cargo run --release --locked`. Em máquinas com pouca memória, reduza o paralelismo com `set -x CARGO_BUILD_JOBS 2`.

## Uso

1. Pressione **Ctrl+N** ou **Ctrl+L**, cole uma URL HTTP ou HTTPS e pressione Enter. Use somente mídia que você tenha autorização para baixar.
2. Confira o título, escolha Video ou Audio, a fonte e o formato de saída. A lista de fontes vem do yt-dlp. Para playlists, a primeira entrada fornece as opções e a tarefa percorre a lista inteira.
3. Edite o nome sem a extensão, selecione a pasta e clique em **Download**. A pasta padrão é a de downloads do sistema.
4. Pause e retome na própria linha. Em **Completed**, use o botão de reprodução ou a pasta. **Delete** remove o registro após confirmação e mantém os arquivos. F2 renomeia um arquivo concluído individual. Em playlists renomeia o registro.
5. Abra **Settings** com Ctrl+vírgula. O monitoramento opcional verifica o clipboard ao reativar a janela e preenche o campo vazio. A opção de minimizar ao fechar mantém o processo em segundo plano. Use **Quit ClipX** para sair.

Ctrl+F pesquisa. Ctrl+Tab e Ctrl+Shift+Tab alternam as páginas. As setas mudam a seleção na lista. Ctrl+A e Ctrl+C selecionam e copiam URLs quando a lista tem foco. Em campos editáveis valem as ações de edição. Escape dispensa o contexto atual.

## Dados e ferramentas

O diretório Linux é `$XDG_DATA_HOME/clipx` ou `~/.local/share/clipx`. Contém `history.sqlite`, `settings.toml` e `cache/`. O histórico inclui URLs completas, que podem conter tokens. Trate o banco como dado privado. Não abra duas instâncias sobre o mesmo banco. Pastas ocultas `.clipx-*` no destino guardam os parciais. Apague-as manualmente apenas depois de remover a tarefa e se não pretender retomá-la.

A pasta configurada em **Advanced** tem prioridade. Sem ela, o ClipX procura cada executável em `bin/` ao lado do aplicativo e depois no PATH. O painel About mostra a versão ou indisponibilidade. Reinicie após substituir binários no mesmo caminho. Sites podem exigir atualizações do yt-dlp ou recursos adicionais.

Para preparar uma pasta de distribuição Linux com executáveis independentes confiáveis da mesma arquitetura, rode `scripts/package.sh /caminho/das/ferramentas`. A pasta deve conter yt-dlp standalone, ffmpeg e ffprobe. O script valida as versões e monta `target/ClipX/`. Verifique bibliotecas dinâmicas, licenças e redistribuição antes de publicar. O script não instala Python nem baixa binários. A montagem release ainda requer validação em máquina limpa.

## Verificação

```fish
cargo fmt --all --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
scripts/smoke.sh
```

O último comando executa o teste de integração normalmente ignorado. Requer Bash, Python 3 apenas para servir a mídia de teste, a porta local 18372 livre e FFmpeg com MPEG-4, AAC e MP3. Gera vídeo sintético, testa extração, conversão, DASH, cancelamento e retomada HTTP. O teste usa os executáveis do PATH ou os empacotados junto ao binário de teste.

Consulte [o relatório da versão](docs/alpha.md) para as medições, cobertura e limitações.
