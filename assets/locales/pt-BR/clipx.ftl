# ClipX — Português (Brasil) localization (pt-BR)

## Navegação
nav-section-library = Biblioteca
nav-section-types = Tipos
nav-section-tools = Ferramentas
nav-downloads = Downloads
nav-queue = Fila
nav-completed = Concluídos
nav-history = Histórico
nav-video = Vídeo
nav-audio = Áudio
nav-playlists = Playlists
nav-other = Outros
nav-terminal = Terminal
nav-settings = Configurações

## Botão dividido e ações principais
action-new-download = Novo download
action-smart-download = Download inteligente
action-smart-download-desc = Baixar da área de transferência usando as preferências padrão
action-custom-download = Download personalizado
action-custom-download-desc = Escolher formato, qualidade e destino antes de baixar
action-search = Pesquisar
action-filter = Filtrar
action-clear-search = Limpar pesquisa
action-paste-url-placeholder = Cole o link de um vídeo...
action-search-placeholder = Pesquisar downloads...
action-download = Baixar
action-add-to-queue = Adicionar à fila
action-close = Fechar
action-cancel = Cancelar
action-save = Salvar
action-ok = OK
action-confirm = Confirmar
action-browse = Procurar
action-copy = Copiar
action-copied = Copiado
action-reset-default = Restaurar padrão

## Menu de contexto e ações dos downloads
ctx-open-file = Abrir arquivo
ctx-open-folder = Abrir pasta do arquivo
ctx-copy-url = Copiar link
ctx-copy-title = Copiar título
ctx-copy-path = Copiar caminho do arquivo
ctx-open-source = Abrir página de origem
ctx-rename = Renomear
ctx-properties = Propriedades
ctx-download-again = Baixar novamente
ctx-remove-from-list = Remover da lista
ctx-remove-from-queue = Remover da fila
ctx-delete-file = Excluir arquivo
ctx-pause = Pausar
ctx-resume = Retomar
ctx-cancel = Cancelar
ctx-retry = Tentar novamente
ctx-start-now = Iniciar agora
ctx-move-up = Mover para cima
ctx-move-down = Mover para baixo
ctx-view-error = Ver detalhes do erro
ctx-view-in-terminal = Ver no Terminal

## Estados de download
status-ready = Pronto
status-downloading = Baixando
status-completed = Concluído
status-processing = Processando
status-extracting = Obtendo metadados
status-queued = Na fila
status-paused = Pausado
status-failed = Falhou
status-cancelled = Cancelado
status-connecting = Conectando
status-merging = Mesclando
status-converting = Convertendo

## Filtros
filter-all-media = Todas as mídias
filter-all = Todos
filter-active = Ativos
filter-queued = Na fila
filter-completed = Concluídos
filter-failed = Com falha

## Placeholders contextuais de pesquisa
search-downloads = Pesquisar downloads
search-queue = Pesquisar na fila
search-completed = Pesquisar concluídos
search-history = Pesquisar no histórico
search-video = Pesquisar vídeos
search-audio = Pesquisar áudios
search-playlists = Pesquisar playlists
search-other = Pesquisar arquivos
search-terminal = Pesquisar no terminal
placeholder-filename = Insira um nome de arquivo...
placeholder-folder = Selecione uma pasta...

## Mensagens dinâmicas e pluralização
active-downloads =
    { $count ->
        [one] { $count } download ativo
       *[other] { $count } downloads ativos
    }
queued-downloads =
    { $count ->
        [one] { $count } na fila
       *[other] { $count } na fila
    }
completed-files =
    { $count ->
        [one] { $count } arquivo concluído
       *[other] { $count } arquivos concluídos
    }
selected-items =
    { $count ->
        [one] { $count } item selecionado
       *[other] { $count } itens selecionados
    }
download-completed-msg = Download concluído: { $title }
download-failed-msg = Não foi possível baixar { $title }.
download-progress-msg = { $progress }% concluído
download-added-msg = Adicionado à fila: { $title }
download-duplicate-msg = Já está nos downloads: { $title }
file-missing-msg = Arquivo não encontrado no disco: { $path }
no-downloads-found = Nenhum download encontrado

## Estados vazios
empty-downloads-title = Nenhum download
empty-downloads-desc = Seus downloads aparecerão aqui.
empty-queue-title = Nenhum download na fila
empty-queue-desc = Os downloads na fila aparecerão aqui.
empty-completed-title = Nenhum download concluído
empty-completed-desc = Os downloads concluídos aparecerão aqui.
empty-history-title = Nenhum histórico de downloads
empty-history-desc = Seu histórico de downloads aparecerá aqui.
empty-video-title = Nenhum vídeo baixado
empty-video-desc = Os vídeos baixados aparecerão aqui.
empty-audio-title = Nenhum áudio baixado
empty-audio-desc = Os áudios extraídos e baixados aparecerão aqui.
empty-playlists-title = Nenhuma playlist baixada
empty-playlists-desc = As playlists baixadas aparecerão aqui.
empty-other-title = Nenhum outro download
empty-other-desc = Os demais arquivos baixados aparecerão aqui.
empty-search-title = Nenhum resultado encontrado
empty-search-desc = Tente pesquisar por outro termo.
empty-filter-title = Nenhum download correspondente
empty-terminal-title = Nenhuma saída de processo
empty-terminal-desc = A saída dos processos aparecerá aqui.

## Bandeja e notificações
tray-show = Mostrar ClipX
tray-quit = Sair do ClipX
notif-completed-title = Download concluído
notif-failed-title = Falha no download
notif-clipboard-title = Link de mídia detectado
notif-clipboard-body = Clique em Novo download para baixar da área de transferência.

## Barra de status
statusbar-dock-left = Mover para a esquerda
statusbar-dock-right = Mover para a direita
statusbar-hide = Ocultar
statusbar-toggle-sidebar-tooltip = Alternar barra lateral (Ctrl+B)
statusbar-settings-tooltip = Abrir Configurações
statusbar-notifications-tooltip = Notificações
statusbar-speed-tooltip = Velocidade atual de download
statusbar-status-tooltip = Estado do aplicativo

## Configurações — Seções principais
settings-title = Configurações
settings-section-general = Geral
settings-section-appearance = Aparência
settings-section-downloads = Downloads
settings-section-advanced = Avançado
settings-section-about = Sobre

## Configurações — Subseções
settings-sub-theme = Tema
settings-sub-metadata = Metadados dos downloads
settings-sub-statusbar = Barra de status
settings-sub-network = Rede
settings-sub-behavior = Comportamento dos downloads
settings-sub-postprocessing = Pós-processamento
settings-sub-tools = Ferramentas e diagnóstico
settings-sub-terminal = Terminal

## Configurações — Geral
pref-language = Idioma
pref-language-info = Altera o idioma da interface. Padrão do sistema segue o idioma do sistema operacional.
pref-language-system = Padrão do sistema
pref-clipboard = Verificar área de transferência ao obter foco
pref-clipboard-info = Verifica automaticamente a área de transferência em busca de links suportados quando o ClipX ganha foco.
pref-notifications = Notificações do sistema
pref-notifications-info = Exibe notificações do sistema quando downloads forem concluídos ou falharem.
pref-minimize = Minimizar ao fechar
pref-minimize-info = Mantém o ClipX em execução em segundo plano quando a janela for fechada.
pref-open-double-click = Abrir arquivos com clique duplo
pref-open-double-click-info = Abre arquivos concluídos no aplicativo padrão do sistema ao clicar duas vezes.
pref-open-enter = Abrir arquivos com Enter
pref-open-enter-info = Abre o arquivo concluído selecionado ao pressionar Enter.

## Configurações — Aparência
pref-theme = Tema
pref-theme-light = Claro
pref-theme-dark = Escuro
pref-accent = Cor de destaque
pref-accent-info = Altera a cor de destaque principal usada em toda a interface.
pref-accent-invalid = Informe uma cor hexadecimal válida (#RRGGBB).
pref-reduce-motion = Reduzir animações
pref-reduce-motion-info = Reduz animações não essenciais da interface.
pref-meta-show = Exibir metadados técnicos
pref-meta-format = Exibir formato do arquivo
pref-meta-resolution = Exibir resolução
pref-meta-fps = Exibir taxa de quadros (FPS)
pref-meta-codecs = Exibir codecs
pref-meta-bitrate = Exibir bitrate
pref-meta-size = Exibir tamanho do arquivo
pref-meta-duration = Exibir duração
pref-meta-author = Exibir canal ou autor
pref-meta-platform = Exibir plataforma de origem
pref-meta-date = Exibir data de conclusão
pref-sb-sidebar = Alternar barra lateral
pref-sb-status = Estado do aplicativo
pref-sb-speed = Velocidade de download
pref-sb-alerts = Notificações
pref-sb-settings = Atalho de configurações
pref-sb-reset = Restaurar layout da barra de status

## Configurações — Downloads
pref-folder = Pasta padrão
pref-folder-info = Pasta de destino onde os downloads concluídos serão salvos.
pref-limit = Downloads simultâneos
pref-limit-info = Quantidade máxima de downloads executados ao mesmo tempo.
pref-video-format = Formato de vídeo preferido
pref-audio-format = Formato de áudio preferido
pref-height = Resolução preferida

## Configurações — Avançado · Rede
pref-limit-speed = Limitar velocidade de download
pref-limit-speed-info = Aplica um limite individual por download usando yt-dlp --limit-rate (não é um limite global de rede).
pref-speed-limit = Limite de velocidade de download
pref-concurrent-fragments = Fragmentos simultâneos
pref-concurrent-fragments-info = Quantidade de fragmentos baixados em paralelo por download.
pref-timeout = Tempo limite de conexão
pref-timeout-info = Tempo limite de conexão e leitura em segundos.
pref-retries = Tentativas de download
pref-fragment-retries = Tentativas por fragmento
pref-proxy = Proxy
pref-proxy-info = URL opcional de proxy HTTP ou SOCKS repassada ao yt-dlp. Credenciais nunca são registradas em logs.
pref-proxy-placeholder = http://host:porta ou socks5://host:porta

## Configurações — Avançado · Comportamento dos downloads
pref-resume = Retomar downloads incompletos
pref-keep-partial = Manter arquivos parciais
pref-restrict-filenames = Restringir nomes de arquivos
pref-embed-metadata = Incorporar metadados
pref-embed-thumbnail = Incorporar miniatura
pref-embed-subtitles = Incorporar legendas
pref-write-description = Salvar arquivo de descrição
pref-write-info-json = Salvar metadados em JSON

## Configurações — Avançado · Pós-processamento
pref-keep-original = Manter arquivos originais
pref-audio-quality = Qualidade de áudio preferida
pref-audio-codec = Codec de áudio preferido
pref-ffmpeg-threads = Threads do FFmpeg
pref-auto = Automático

## Configurações — Avançado · Ferramentas e diagnóstico
pref-ytdlp-path = Executável yt-dlp
pref-ffmpeg-path = Executável FFmpeg
pref-ffprobe-path = Executável FFprobe
pref-path-auto = Detectado automaticamente
pref-check-updates = Verificar atualizações do yt-dlp
pref-update-ytdlp = Atualizar yt-dlp
pref-open-logs = Abrir pasta de logs
pref-clear-thumbs = Limpar cache de miniaturas
pref-copy-diag = Copiar informações de diagnóstico
pref-verbose = Saída detalhada
pref-verbose-info = Ativa logs detalhados do yt-dlp no Terminal e nos arquivos de log.
tool-not-found = Não encontrado
tool-system-managed = Gerenciado pelo sistema
tool-checking = Verificando...
tool-updating = Atualizando...
tool-cache-cleared = Cache de miniaturas limpo.
tool-diag-copied = Informações de diagnóstico copiadas para a área de transferência.

## Configurações — Avançado · Terminal
pref-terminal-enable = Ativar Terminal
pref-terminal-enable-info = Exibe a ferramenta Terminal integrada com a saída em tempo real do yt-dlp e do FFmpeg.
pref-terminal-autoscroll = Rolagem automática
pref-terminal-wordwrap = Quebra de linha
pref-terminal-scrollback = Limite de linhas do histórico
pref-terminal-preserve = Preservar logs da sessão
pref-terminal-font-size = Tamanho da fonte do terminal

## Página Terminal
terminal-title = Terminal
terminal-all-processes = Todos os processos
terminal-search-placeholder = Pesquisar na saída...
terminal-copy-output = Copiar saída
terminal-export-log = Exportar log
terminal-clear = Limpar terminal
terminal-autoscroll = Rolagem automática
terminal-wordwrap = Quebra de linha
terminal-scroll-bottom = Rolar até o final
terminal-empty = Nenhuma saída de processo ainda. Inicie um download para acompanhar a saída do yt-dlp em tempo real.
terminal-export-notice = Log exportado. Revise o conteúdo antes de compartilhar para garantir que não haja dados privados.
terminal-disabled-title = O Terminal está desativado
terminal-disabled-desc = Ative o Terminal nas Configurações para inspecionar a saída em tempo real do yt-dlp.

## Diálogos
dialog-enable-terminal-title = Ativar terminal avançado?
dialog-enable-terminal-desc = O Terminal oferece acesso direto à saída dos processos do yt-dlp e a informações de diagnóstico. É destinado a usuários avançados.
dialog-enable-terminal-warn-1 = A saída dos processos pode conter links, caminhos locais de arquivos e informações técnicas.
dialog-enable-terminal-warn-2 = A saída detalhada pode aumentar o uso de memória e armazenamento.
dialog-enable-terminal-warn-3 = Logs exportados podem conter informações privadas.
dialog-enable-terminal-warn-4 = A saída do Terminal destina-se à solução de problemas e diagnósticos avançados.
dialog-enable-terminal-confirm = Ativar Terminal

dialog-delete-title = Excluir arquivo do disco?
dialog-delete-desc = Tem certeza de que deseja excluir "{ $title }" do disco?
dialog-delete-confirm = Excluir arquivo

dialog-remove-title = Remover da biblioteca?
dialog-remove-confirm = Remover

notice-already-active = Já está baixando ou na fila
notice-terminal-copied = Saída do terminal copiada (tokens sensíveis ocultados)
notice-terminal-empty-export = Nenhuma saída do terminal para exportar

dialog-quit-title = Downloads ativos em andamento
dialog-quit-desc =
    { $count ->
        [one] Há { $count } download ativo. Sair agora irá cancelá-lo.
       *[other] Há { $count } downloads ativos. Sair agora irá cancelá-los.
    }
dialog-quit-confirm = Sair do ClipX

dialog-rename-title = Renomear download
dialog-rename-placeholder = Novo título...
dialog-error-title = Detalhes do erro

## Painel de download personalizado
custom-title = Download personalizado
custom-mode-video = Vídeo
custom-mode-audio = Áudio
custom-format = Formato
custom-quality = Qualidade
custom-destination = Destino
custom-loading = Obtendo metadados da mídia...
custom-start = Iniciar download

## Painel de propriedades
props-title = Propriedades
props-field-title = Título
props-field-url = Link de origem
props-field-platform = Plataforma
props-field-author = Canal / Autor
props-field-path = Caminho do arquivo
props-field-format = Formato
props-field-codecs = Codecs
props-field-resolution = Resolução
props-field-fps = Taxa de quadros (FPS)
props-field-bitrate = Bitrate
props-field-duration = Duração
props-field-size = Tamanho do arquivo
props-field-status = Estado
props-field-completed = Concluído em

## Seção Sobre
about-description = ClipX é um gerenciador de downloads de mídia moderno e leve, desenvolvido com Rust, GPUI e yt-dlp.
about-built-with = Desenvolvido com
about-build-info = Informações da compilação
about-project-credits = Projeto e créditos
about-app-version = Versão do aplicativo
about-build-profile = Perfil de compilação
about-target-arch = Arquitetura de destino
about-os = Sistema operacional
about-display-backend = Servidor gráfico
about-git-commit = Commit Git
about-rustc-version = Compilador Rust
about-ytdlp-version = Versão do yt-dlp
about-ffmpeg-version = Versão do FFmpeg
about-ffprobe-version = Versão do FFprobe
about-copy-sysinfo = Copiar informações do sistema
about-sysinfo-copied = Informações do sistema copiadas para a área de transferência.
about-third-party = Licenças de terceiros
about-license = Licença
about-repository = Repositório
about-issues = Rastreador de problemas
about-quit = Sair do ClipX
about-tech-rust = Linguagem de sistemas e runtime principal
about-tech-gpui = Framework de interface desktop acelerado por GPU
about-tech-gpui-component = Componentes de interface para GPUI
about-tech-ytdlp = Motor de extração e download de mídia
about-tech-ffmpeg = Muxing, conversão e inspeção de mídia
about-tech-tokio = Runtime assíncrono para E/S de processos
about-tech-sqlite = Persistência local para configurações e histórico

## v26.2 — Janela de Configurações, Auto-Retry, Organização, Menu Geral e Playlists
settings-search-placeholder = Pesquisar configurações...
settings-no-results = Nenhuma configuração corresponde à pesquisa.
settings-cat-general = Geral
settings-cat-appearance = Aparência
settings-cat-downloads = Downloads
settings-cat-network = Rede
settings-cat-advanced = Avançado
settings-cat-terminal = Terminal
settings-cat-about = Sobre

pref-auto-retry = Tentar novamente automaticamente
pref-auto-retry-info = Tenta baixar novamente falhas temporárias de rede com intervalo progressivo (erros permanentes não são repetidos).
pref-max-auto-retries = Máximo de tentativas automáticas
pref-max-auto-retries-info = Quantidade máxima de novas tentativas automáticas para cada download que falhar.
pref-organize-by-type = Organizar downloads por tipo
pref-organize-by-type-info = Salva arquivos automaticamente nas subpastas Videos, Audio, Playlists e Other dentro da pasta raiz de downloads.
retry-attempt-status = Tentativa { $attempt }/{ $max } · em { $secs }s
ctx-cancel-retry = Cancelar tentativa

ctx-paste-url = Colar link
ctx-select-all = Selecionar todos
ctx-pause-all = Pausar todos
ctx-resume-all = Retomar todos
ctx-retry-failed = Tentar novamente os com falha
ctx-clear-completed = Limpar concluídos
ctx-open-downloads-folder = Abrir pasta de downloads

playlist-mode-single = Apenas o vídeo atual
playlist-mode-all = Playlist inteira
playlist-mode-select = Selecionar vídeos
playlist-select-all = Selecionar todos
playlist-deselect-all = Desmarcar todos
playlist-count =
    { $count ->
        [one] { $count } vídeo
       *[other] { $count } vídeos
    }
settings-open-file = Editar em settings.toml
panel-source = Fonte
panel-output = Formato de saída
panel-subtitles = Legendas
panel-off = Desativadas
panel-filename = Nome do arquivo
panel-playlist-hint = Playlist inteira · qualidade baseada no primeiro item
