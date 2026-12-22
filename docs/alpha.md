# ClipX v26.1 Alpha · 22 de dezembro de 2026

## Arquitetura e convenções

Workspace Rust 2024 com resolução de dependências pelo Cargo.lock. O fluxo de comandos e eventos evita dependência do motor em relação ao GPUI.

| Crate | Responsabilidade |
| --- | --- |
| clipx-app | Inicialização, runtime Tokio com dois workers, tracing, encerramento |
| clipx-ui | Janela única, controles, atalhos, biblioteca virtualizada, painel e preferências |
| clipx-core | Settings, Media, Format, Job, Progress e estados |
| clipx-downloader | Fila FIFO, concorrência, execução e cancelamento, protocolos de saída do yt-dlp |
| clipx-media | Leitura dos metadados e progresso, seleção de faixas e formatos |
| clipx-storage | SQLite com WAL e configurações TOML gravadas por substituição |
| clipx-platform | Pastas, ferramentas auxiliares, controle de processos, abertura externa, notificações e bandeja |

GPUI 0.3.0, gpui-component e gpui-kit-assets 1.1.0, Tokio 1.55.0, rusqlite 0.32.1, Serde 1.0.230, TOML 0.8.23, tracing 0.1.45, notify-rust 4.19.1 e ksni 0.3.9. Ferramentas testadas no PATH do Fedora 45 com yt-dlp 2026.10.21 e FFmpeg e FFprobe 9.0.3.

Manter modelos independentes de widgets. Usar argumentos individuais de Command e saída estruturada para metadados, progresso e caminho final. Reservar operações de disco e rede aos workers após inicializar o armazenamento. Persistir mudanças de estado, evitando uma gravação por pacote. Cada medidor e o total de velocidade são entidades separadas. Manter labels em inglês, cores em design.rs, raios pequenos, ícones Lucide e a geometria original de assets/simple.svg. Validar com rustfmt e Clippy sem warnings.

## Implementação

- Área de downloads, fila, concluídos, histórico e configurações. Pesquisa, filtros, seleção, menus de contexto e renomeação. A fila mostra itens em espera ou pausados. O histórico mostra concluídos e falhas.
- Entrada HTTP/HTTPS delegada ao yt-dlp. Painel de configuração com dados disponíveis, escolha de fonte, áudio, contêiner, legendas externas, nome e pasta. Saída de vídeo original ou remux MKV. Conversão de áudio via yt-dlp e FFmpeg. O tamanho exibido é o da fonte quando conhecido.
- Miniaturas em cache e tentativa de gerar um quadro local após baixar vídeo sem capa. A ausência de capa antes do download é indicada com ícone.
- Configurações persistentes, verificação de versões, abertura pelo sistema, seleção nativa de diretórios, notificações e StatusNotifierItem em Linux. Minimizar ao fechar permite execução em segundo plano. A visibilidade da bandeja depende de um host compatível.
- Animações de página, abertura do painel, medidores, alternância da sidebar e spinner. Reduce Motion é repassado ao GPUI e às animações próprias.

## Validações

O ciclo final de fmt, check, clippy com todos os targets e -D warnings, test e build passou com as opções do README. Seis testes passaram no conjunto padrão. O teste de mídia, ignorado por padrão, passou separadamente em scripts/smoke.sh.

Na integração com mídia sintética via servidor HTTP local foram confirmados extração, MP4, MP3, preservação de arquivos com o mesmo nome base, progresso estruturado, poster local, mesclagem DASH e inspeção por FFprobe. O teste abortou uma transferência em andamento, retomou no byte 523264 via HTTP 206 e comparou o resultado byte a byte. A suspensão pela interface também encerrou o PID observado e preservou o parcial. Em servidor sem suporte a intervalos a nova tentativa reiniciou o download com resultado idêntico.

A interface foi exercitada com eventos XTest em Xvfb com Openbox e em Weston 15 aninhado, usando Vulkan por software. Foram observados abertura, fechamento, restauração do histórico, redimensionamento, sidebar compacta, seleção, pesquisa, navegação, tema claro, gravação de Reduce Motion, URL inválida, menus, tooltip, confirmação de remoção e painel de mídia. Foram exercitados Ctrl+N, Ctrl+L, Ctrl+F, Ctrl+vírgula, Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+Z, Delete, F2, Enter e Escape. Renomear alterou o arquivo real e Escape preservou o nome. Foram produzidos MP3 e MP4 pela interface. O MP4 DASH continha vídeo MPEG-4 e áudio AAC, com miniatura extraída localmente.

![Captura da sessão de teste Wayland dentro do Weston](wayland.png)

## Janela e menu nativo

O TitleBar do gpui-component e o WindowBorder fornecido por Root tratam arraste e bordas em decorações do cliente. A barra usa os controles próprios no Linux. No Wayland o registro WAYLAND_DEBUG mostrou xdg_toplevel.show_window_menu com seat, serial 8 e coordenadas locais (440, 19) após clique global (530, 91) na sessão aninhada. A chamada chegou ao protocolo. O kiosk-shell do Weston não exibiu um menu. Também foram registradas solicitações de maximização e minimização. O modo quiosque restringiu o efeito visual.

No X11 o backend converte para coordenadas da janela raiz e envia _GTK_SHOW_WINDOW_MENU. Openbox não anunciou _GTK_FRAME_EXTENTS mesmo com xcompmgr. O GPUI recorreu a decoração do servidor. A implementação final deixa nesse caso a barra a cargo do gerenciador para evitar duplicação. Antes dessa alteração, os controles GPUI de maximizar, restaurar por duplo clique e fechar funcionaram no X11. Revalidar a versão final nesse modo e em Mutter nativo. Não há menu simulado.

No Windows, a leitura de gpui_platform_windows 0.3.0 mostrou WindowControlArea::Drag mapeada para HTCAPTION e eventos WM_NCRBUTTONDOWN/UP com propagação ao tratamento padrão se não consumidos. O código usa essa integração. Falta validar o System Menu e os controles em Windows real. O cancelamento usa taskkill /T /F no Windows e grupo de processos no Unix.

## Recursos observados

Build dev sem símbolos de depuração, quatro CPUs lógicas, renderizador llvmpipe. Amostras de /proc por PID a cada aproximadamente 25 ms. RSS inclui páginas compartilhadas, então a soma pode contá-las mais de uma vez. As medições de repouso e conversão foram feitas em execuções distintas.

| Observação | Resultado |
| --- | --- |
| Interface Wayland em repouso com histórico | 228,1 a 228,2 MiB RSS por 7,9 s |
| CPU nesse intervalo | 0 ticks adicionais de usuário e sistema |
| Maior soma observada na conversão em X11 | 386,6 MiB RSS |
| Interface nessa amostra | 241,3 MiB |
| yt-dlp nessa amostra | 79,0 MiB |
| FFmpeg nessa amostra | 66,3 MiB |
| Tempo do primeiro get_registry ao primeiro buffer Wayland | 1,82 s e 2,04 s em duas execuções |

As metas de 80 MiB e inicialização abaixo de um segundo não foram alcançadas nesse ambiente. O intervalo de inicialização exclui o tempo anterior à primeira chamada Wayland. Medir novamente em release, com GPU física e no GNOME. O backend EGL registrou erro de inicialização durante a sondagem e o Vulkan funcionou. O último ensaio de repouso terminou quando o compositor de teste recebeu SIGTERM e o cliente perdeu a conexão.

## Correções e pendências

A integração inicial permitia que a conversão de áudio removesse um vídeo de mesmo nome. Cada tarefa passou a processar em uma pasta separada e a publicar sem substituir o destino. O teste de regressão cobre o caso. Também foram corrigidos três nomes de ícones, o diálogo de remoção que cortava texto e o link do xkbcommon-x11 na instalação local.

- Testar sites externos, playlists heterogêneas e legendas reais. A seleção da playlist deriva do primeiro item e o progresso pertence ao fluxo corrente. A ação de abrir arquivo aponta para a última entrada. A pasta contém o conjunto.
- Verificar simultaneidade sob carga, cancelamento durante mesclagem com processos descendentes, falhas de disco, cliques fora da renomeação e retomada após queda abrupta. A pausa preserva parciais. A remoção do registro não os apaga.
- Verificar GNOME Wayland com múltiplos monitores e escala fracionária, arraste e resize pelas bordas, menu nativo visível, navegação completa por teclado nos menus, seletor de diretório, abertura externa, bandeja e notificações. O seletor depende do portal disponível. Não houve validação de Windows, release ou distribuição com ferramentas standalone.
- Faltam um indicador de rede offline independente, política de expiração do cache, animações dedicadas de remoção e fechamento do painel e controle de múltiplas instâncias. A bandeja está restrita ao Linux. O monitor de clipboard verifica ao voltar o foco.
- A validação de ferramentas executa as opções de versão. Não certifica suporte a todos os codecs. Ainda faltam testes de atualização de versões e instalação limpa.
