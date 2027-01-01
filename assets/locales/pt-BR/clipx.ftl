# ClipX — Português (Brasil) localization (pt-BR)

## Navegação
nav-section-library = Biblioteca
nav-section-tools = Ferramentas
nav-downloads = Downloads
nav-favorites = Favoritos
nav-history = Histórico
nav-video = Vídeo
nav-audio = Áudio
nav-playlists = Playlists
nav-other = Outros
nav-terminal = Terminal
nav-converter = Conversor
nav-compressor = Compressor
nav-settings = Configurações

## Botão dividido e ações principais
action-new-download = Novo download
no-link-title = Nenhum link detectado
no-link-message = Nenhuma URL de mídia válida foi encontrada na área de transferência. Copie um link e tente novamente.
action-smart-download = Download inteligente
action-smart-download-desc = Baixar da área de transferência usando as preferências padrão
action-custom-download = Download personalizado
action-custom-download-desc = Escolher formato, qualidade e destino antes de baixar
action-batch-download = Download em lote
action-batch-download-soon = Em breve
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
action-reset = Restaurar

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
ctx-convert-media = Converter mídia
ctx-compress-media = Comprimir mídia
ctx-remove-from-history = Remover do histórico
ctx-cancel-all = Cancelar todos
ctx-delete-file = Excluir arquivo
ctx-delete-playlist = Excluir playlist
ctx-delete-selected = Excluir selecionados
ctx-pause-selected = Pausar downloads
ctx-resume-selected = Retomar downloads
ctx-retry-selected = Tentar novamente
ctx-copy-urls = Copiar links
ctx-pause = Pausar
ctx-resume = Retomar
ctx-cancel = Cancelar
ctx-retry = Tentar novamente
ctx-start-now = Iniciar agora
ctx-move-up = Mover para cima
ctx-move-down = Mover para baixo
ctx-view-error = Ver detalhes do erro
ctx-view-in-terminal = Ver no Terminal
ctx-tools = Ferramentas

## Estados de download
status-ready = Pronto
status-downloading = Baixando
status-completed = Concluído
status-processing = Processando
status-extracting = Obtendo metadados
ctx-remove-queued = Remover dos pendentes
status-queued = Pendente
ctx-download-priority = Prioridade do download
priority-high = Alta
priority-normal = Normal
priority-low = Baixa
priority-high-tooltip = Prioridade alta
priority-low-tooltip = Prioridade baixa
priority-active-note = Prioridade atualizada. Downloads ativos continuam sem reiniciar.
status-paused = Pausado
status-failed = Falhou
status-cancelled = Cancelado
status-connecting = Conectando
status-merging = Mesclando
status-converting = Convertendo
progress-eta-left = { $time } restantes

## Filtros
filter-all-media = Todas as mídias
filter-all = Todos
filter-active = Ativos
filter-queued = Pendentes
filter-completed = Concluídos
filter-failed = Com falha

## Placeholders contextuais de pesquisa
search-downloads = Pesquisar downloads
search-favorites = Pesquisar favoritos
search-history = Pesquisar no histórico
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
        [one] { $count } pendente
       *[other] { $count } pendentes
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
download-added-msg = Adicionado aos downloads: { $title }
download-duplicate-msg = Já está nos downloads: { $title }
file-missing-msg = Arquivo não encontrado no disco: { $path }
no-downloads-found = Nenhum download encontrado

## Estados vazios
empty-downloads-title = Nenhum download
empty-downloads-desc = Seus downloads aparecerão aqui.
empty-favorites-title = Nenhum favorito ainda
empty-favorites-desc = Marque um download concluído como favorito para mantê-lo aqui.
empty-history-title = Nenhum histórico de downloads
empty-history-desc = Seu histórico de downloads aparecerá aqui.
empty-playlists-title = Nenhuma playlist baixada
empty-search-title = Nenhum resultado encontrado
empty-search-desc = Tente pesquisar por outro termo.
empty-filter-title = Nenhum download correspondente
empty-terminal-title = Nenhuma saída de processo
empty-terminal-desc = A saída dos processos aparecerá aqui.

## Bandeja e notificações
tray-toggle = Mostrar/Ocultar ClipX
tray-open-downloads = Abrir pasta de downloads
tray-quit = Sair do ClipX
notif-completed-title = Download concluído
notif-failed-title = Falha no download
notif-clipboard-title = Link de mídia detectado
notif-clipboard-body = Clique em Novo download para baixar da área de transferência.

## Barra de status
statusbar-dock-left = Mover para a esquerda
statusbar-dock-right = Mover para a direita
statusbar-hide = Ocultar
statusbar-hide-bar = Ocultar barra de status
pref-sb-show = Mostrar barra de status
statusbar-collapse-sidebar-tooltip = Recolher barra lateral
statusbar-expand-sidebar-tooltip = Expandir barra lateral
statusbar-settings-tooltip = Abrir Configurações
statusbar-speed-tooltip = Velocidade atual de download
statusbar-status-tooltip = Estado do aplicativo

## Popover de notificações
tip-titlebar-settings = Configurações
notif-event-completed = Download concluído
notif-event-failed = Falha no download
notif-event-warning = Aviso
notif-event-info = Informação

## Configurações — Seções principais
settings-title = Configurações
settings-section-general = Geral
settings-section-appearance = Aparência
settings-section-downloads = Downloads
settings-section-advanced = Avançado
settings-section-about = Sobre

## Configurações — Subseções
settings-sub-theme = Tema
settings-sub-fonts = Fontes
settings-sub-metadata = Metadados dos downloads
settings-sub-statusbar = Barra de status
settings-sub-network = Rede
settings-sub-behavior = Comportamento dos downloads
settings-sub-postprocessing = Pós-processamento
settings-sub-tools = Ferramentas e diagnóstico
settings-sub-tools-general = Geral
settings-sub-tools-converter = Conversor
settings-sub-tools-compressor = Compressor
settings-sub-tools-diagnostics = Diagnóstico
settings-sub-terminal = Terminal

## Configurações — Geral
pref-language = Idioma
pref-language-info = Altera o idioma da interface. Padrão do sistema segue o idioma do sistema operacional.
pref-language-system = Padrão do sistema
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
pref-theme-system = Sistema
pref-theme-default-dark = Default Dark
pref-theme-default-light = Default Light
pref-theme-light = Claro
pref-theme-dark = Escuro
pref-accent = Cor de destaque
pref-accent-info = Altera a cor de destaque principal usada em toda a interface.
pref-accent-invalid = Informe uma cor hexadecimal válida (#RRGGBB).
pref-reduce-motion = Reduzir animações
pref-reduce-motion-info = Reduz animações não essenciais da interface.
pref-primary-font = Fonte principal
pref-primary-font-info = Usada nos textos da interface, botões, campos, menus, tooltips, diálogos e barra de status.
pref-secondary-font = Fonte secundária
pref-ui-font-size = Tamanho da fonte da interface
pref-ui-font-size-info = Tamanho base dos textos da interface. Títulos e textos secundários acompanham.
pref-secondary-font-info = Usada nos cabeçalhos de grupo da barra lateral, títulos de seções e cabeçalhos de listas. A fonte monoespaçada permanece na saída do Terminal.
pref-meta-show = Exibir metadados técnicos
pref-meta-type-icons = Mostrar ícones de tipo de mídia
pref-meta-type-icons-info = Exibe ícones de tipo de mídia ao lado dos títulos.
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
pref-sb-update = Indicador de atualização
pref-sb-settings = Atalho de configurações
pref-sb-reset = Restaurar layout da barra de status
pref-sb-reset-desc = Restaura a disposição padrão da barra de status.

## Configurações — Downloads
pref-folder = Pasta padrão
pref-folder-info = Pasta de destino onde os downloads concluídos serão salvos.
pref-limit = Máximo de downloads simultâneos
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
dialog-delete-file-desc = "{ $title }" será movido para a lixeira do sistema (ou excluído permanentemente) e removido do ClipX.
dialog-delete-confirm = Excluir arquivo
dialog-delete-playlist-confirm = Excluir playlist
dialog-delete-multi-title = Excluir { $count } itens do disco?
dialog-delete-multi-files-only = Os { $files } arquivo(s) selecionado(s) serão movidos para a lixeira do sistema (ou excluídos permanentemente) e removidos do ClipX.
dialog-delete-multi-playlists-only = As { $playlists } playlist(s) selecionada(s) e seus arquivos baixados serão movidos para a lixeira do sistema (ou excluídos permanentemente) e removidos do ClipX.
dialog-delete-multi-mixed = { $files } arquivo(s) e { $playlists } playlist(s) serão movidos para a lixeira do sistema (ou excluídos permanentemente) e removidos do ClipX.
dialog-delete-multi-confirm = Excluir tudo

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
props-section-general = Geral
props-section-media = Mídia
props-section-file = Arquivo
props-section-dates = Datas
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
props-field-added = Adicionado
props-field-completed = Concluído
props-field-folder = Pasta de destino
props-field-total-videos = Total de vídeos
props-field-selected-videos = Vídeos selecionados
props-field-completed-videos = Concluídos
props-field-failed-videos = Falhas
props-field-total-size = Tamanho acumulado

## Seção Sobre
about-description = ClipX é um gerenciador de downloads de mídia moderno e leve, desenvolvido com Rust, GPUI e yt-dlp.
about-built-with = Desenvolvido com
about-build-info = Informações da compilação
about-project-credits = Projeto e créditos
about-app-version = Versão do aplicativo
about-version-arch = Versão { $version } ({ $arch })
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
settings-cat-notifications = Notificações
settings-section-notifications = Notificações nativas
pref-notif-enabled = Ativar notificações nativas
pref-notif-enabled-info = Exibe notificações do sistema operacional para operações concluídas ou com falha.
pref-notif-downloads = Notificações de downloads
pref-notif-downloads-info = Notifica quando downloads ou playlists forem concluídos.
pref-notif-conversions = Notificações de conversões
pref-notif-conversions-info = Notifica quando conversões de mídia forem concluídas.
pref-notif-compressions = Notificações de compressões
pref-notif-compressions-info = Notifica quando compressões de mídia forem concluídas.
pref-notif-errors = Notificações de erros
pref-notif-errors-info = Notifica quando um download, conversão ou compressão falhar.
pref-notif-when-focused = Notificar com o ClipX em foco
pref-notif-when-focused-info = Também envia notificações nativas enquanto a janela principal estiver em foco.
notif-playlist-completed = Download de playlist concluído
notif-batch-conv-completed = Conversão em lote concluída
notif-batch-cmp-completed = Compressão em lote concluída
settings-cat-downloads = Downloads
settings-cat-storage = Armazenamento
settings-sub-storage-disk = Espaço em disco
settings-sub-storage-usage = Uso de armazenamento do ClipX
settings-cat-network = Rede
settings-cat-advanced = Avançado
settings-cat-terminal = Terminal
settings-cat-tools = Ferramentas
settings-cat-about = Sobre

pref-auto-retry = Tentar novamente automaticamente
pref-auto-retry-info = Tenta baixar novamente falhas temporárias de rede com intervalo progressivo (erros permanentes não são repetidos).
pref-auto-paste-links = Colar links automaticamente
pref-auto-paste-links-info = Insere automaticamente links de mídia da área de transferência ao abrir Novo download.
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

## Diálogo de obtenção de metadados
meta-dialog-title = Analisando mídia
meta-stage-platform = Identificando plataforma
meta-stage-metadata = Obtendo metadados
meta-stage-formats = Consultando formatos disponíveis
meta-stage-playlist = Analisando playlist
meta-stage-prepare = Preparando download
notice-clipboard-empty = A área de transferência está vazia — cole um link
notice-clipboard-invalid = A área de transferência não contém um link válido

## Tooltips
tip-paste-url = Colar link
tip-dismiss = Dispensar
tip-close-search = Fechar pesquisa
tip-search = Pesquisar
tip-cancel-lookup = Cancelar busca
tip-open-file = Abrir arquivo
tip-open-destination = Abrir pasta do arquivo
tip-view-error = Ver erro
tip-resume-retry = Retomar / tentar novamente
tip-pause-download = Pausar download
tip-cancel-download = Cancelar download
tip-copy-value = Copiar valor
tip-minimize = Minimizar
tip-maximize = Maximizar
tip-restore = Restaurar
tip-close = Fechar
tip-choose-folder = Escolher pasta
tip-choose-executable = Escolher executável
meta-media-fallback = Mídia

## Ícones de identificação de mídia
media-badge-audio = Áudio { $format }
media-badge-audio-generic = Áudio
media-badge-video = Vídeo { $format }
media-badge-video-generic = Vídeo
media-badge-playlist = Playlist
media-badge-other = Arquivo { $format }
media-badge-other-generic = Arquivo

## Coleção e seletor de playlists
playlist-selected-count = { $selected } de { $total } selecionados
playlist-unavailable = Indisponível
playlist-partial-count = { $done }/{ $selected } ({ $total } no total)

## Filtros contextuais e ordenação
filter-group-type = Tipo de mídia
filter-group-format = Formato de arquivo
filter-group-state = Estado
filter-group-status = Status
filter-group-platform = Plataforma
filter-group-resolution = Resolução
filter-group-sort = Ordenar por
filter-all-types = Todos os tipos
filter-all-formats = Todos os formatos
filter-all-states = Todos os estados
filter-all-downloads = Todos os downloads
filter-all-platforms = Todas as plataformas
filter-all-resolutions = Todas as resoluções
filter-sort-added = Data de adição
filter-sort-name = Nome
filter-sort-size = Tamanho
filter-sort-duration = Duração
filter-order-asc = Crescente
filter-order-desc = Decrescente
filter-reset = Restaurar filtros
filter-group-period = Período
history-period-all = Todas as datas
history-period-today = Hoje
history-period-yesterday = Ontem
history-period-7d = Últimos 7 dias
history-period-30d = Últimos 30 dias
history-period-earlier = Datas anteriores

## Aba Histórico
history-group-today = Hoje
history-group-yesterday = Ontem
history-group-earlier = Datas anteriores
history-clear-button = Limpar histórico
dialog-clear-history-title = Limpar histórico de downloads?
dialog-clear-history-desc = Isso removerá permanentemente todas as entradas do seu histórico de downloads. Os arquivos baixados não serão excluídos.
dialog-clear-history-confirm = Limpar histórico
tip-clear-search = Limpar pesquisa

## Mensagens de erro amigáveis
err-js-runtime-missing = O YouTube requer um runtime JavaScript (Deno ou Node.js) para decifrar os links de mídia. Instale o Deno ou verifique Ferramentas nas Configurações.
err-http-403-expired = O servidor recusou o link da mídia (HTTP 403). O ClipX atualizará os metadados e tentará novamente se o Auto-Retry estiver ativado. Veja o Terminal para detalhes.

## Fluxo unificado de downloads e ações simplificadas
pref-new-download-behavior = Comportamento de novos downloads
pref-new-download-behavior-desc = Escolha o método padrão ao iniciar um novo download.
behavior-ask = Sempre perguntar
behavior-smart = Download inteligente
behavior-custom = Download personalizado
behavior-batch = Download em lote
tip-more-options = Mais opções
tip-play-first = Reproduzir primeiro item disponível
tip-playlist-tracks = Mídias da playlist
ctx-delete-files = Excluir arquivos
dialog-delete-playlist-title = Excluir arquivos da playlist do disco?
dialog-delete-playlist-desc = Apenas os { $count } arquivo(s) baixado(s) associado(s) a "{ $title }" serão movidos para a lixeira do sistema (ou excluídos) e removidos do ClipX.
playlist-no-playable-files = Nenhum arquivo baixado disponível para reprodução
playlist-file-missing = O arquivo não está mais disponível no disco
panel-choose-mode = Escolha como baixar

## Janela Wizard de novo download
wizard-step-method = Método
wizard-step-configure = Configuração
wizard-step-review = Revisão
wizard-continue = Continuar
wizard-back = Voltar
wizard-section-playlist = Conteúdo da playlist
wizard-section-format = Formato e qualidade
wizard-section-file = Arquivo e destino
wizard-review-type = Tipo de mídia
wizard-review-output = Formato de saída
wizard-review-quality = Qualidade
wizard-review-items = Mídias selecionadas
wizard-review-folder = Pasta de destino
wizard-review-size = Tamanho estimado
wizard-media-type-video = Vídeo
wizard-media-type-audio = Áudio
wizard-media-type-playlist = Playlist
wizard-playlist-total-items = { $count } mídias na playlist
smart-playlist-disabled-desc = Playlists exigem configuração personalizada.
playlist-popover-title = Mídias da playlist
playlist-items-count =
    { $count ->
        [one] { $count } item
       *[other] { $count } itens
    }
playlist-popover-available =
    { $count ->
        [one] { $count } arquivo disponível
       *[other] { $count } arquivos disponíveis
    }
playlist-popover-search = Pesquisar mídias da playlist...
playlist-popover-open-folder = Abrir pasta da playlist
playlist-popover-empty-search = Nenhum arquivo encontrado

## Validação e erros de renomeação
err-rename-active = Não é possível renomear durante um download ou pós-processamento ativo.
err-rename-invalid = Nome inválido. Informe um nome válido para o arquivo ou pasta.
err-rename-exists = Já existe um arquivo ou pasta com esse nome.
err-rename-failed = Não foi possível renomear no disco: { $reason }

## Conversor de Mídia
conv-drop-title = Arraste arquivos de mídia aqui
conv-drop-desc = Ou clique em Abrir mídia para converter vídeos e áudios locais.
conv-convert-selected = Converter selecionado
conv-convert-all = Converter todos
conv-queue-title = Mídias adicionadas
conv-output-settings = Configurações de saída
conv-open-source-folder = Abrir pasta original
conv-copy-name = Copiar nome do arquivo
conv-copy-source-path = Copiar caminho original
conv-copy-output-path = Copiar caminho convertido
conv-cancel = Cancelar
conv-cancel-all = Cancelar todos
conv-clear-completed = Limpar concluídos
conv-retry = Tentar novamente
conv-remove = Remover
conv-open-file = Abrir arquivo
conv-open-folder = Abrir pasta
conv-settings-title = Configurações de conversão
conv-format = Formato de saída
conv-format-video = Vídeo
conv-format-audio = Áudio
conv-format-animated = Imagens animadas
conv-resolution = Resolução
conv-fps = Taxa de quadros (FPS)
conv-video-codec = Codec de vídeo
conv-audio-codec = Codec de áudio
conv-video-bitrate = Bitrate de vídeo
conv-audio-bitrate = Bitrate de áudio
conv-quality = Qualidade de compressão
conv-quality-high = Alta (CRF 18)
conv-quality-balanced = Equilibrada (CRF 23)
conv-quality-compact = Compacta (CRF 28)
conv-quality-small = Pequena (CRF 32)
conv-preserve-metadata = Preservar metadados
conv-preserve-subtitles = Preservar legendas
conv-extract-audio = Extrair apenas áudio
conv-remux = Remux sem recodificação
conv-remux-desc = Copia os streams diretamente quando compatível com o contêiner
conv-accel-mode = Aceleração
conv-accel-hw = Aceleração por hardware
conv-accel-auto = Automática
conv-accel-sw = Codificação por software
conv-accel-detected = Detectados: { $backends }
conv-accel-none = Somente software (nenhum encoder HW validado)
conv-output-folder = Pasta de destino
conv-browse = Procurar
conv-original = Original
conv-auto = Automático
conv-state-pending = Pronto
conv-state-queued = Na fila
conv-state-converting = Convertendo
conv-state-completed = Concluído
conv-state-failed = Falhou
conv-state-cancelled = Cancelado
conv-eta = Restam { $time }
conv-elapsed = { $time } decorridos
conv-fallback-sw = Fallback para software
conv-ffmpeg-unavailable = FFmpeg não foi encontrado. Instale o FFmpeg ou configure o caminho nas Configurações.
conv-notif-completed = Conversão concluída
conv-notif-failed = Falha na conversão
conv-empty-title = Nenhum arquivo na fila de conversão
conv-empty-desc = Arraste arquivos locais ou use Converter mídia no menu de qualquer download.
conv-file-picker-title = Selecionar arquivos de mídia para converter

## Configurações — Seção Ferramentas
settings-tools-converter-enabled = Exibir Conversor
settings-tools-converter-enabled-desc = Mostrar a aba Conversor de mídia em Ferramentas na barra lateral
settings-tools-compressor-enabled = Exibir Compressor
settings-tools-compressor-enabled-desc = Mostrar a aba Compressor de mídia em Ferramentas na barra lateral
settings-tools-terminal-enabled = Exibir Terminal
settings-tools-terminal-enabled-desc = Mostrar a aba Terminal em Ferramentas na barra lateral
settings-tools-output-dir = Pasta padrão de conversões
settings-tools-output-dir-desc = Pasta de destino usada para mídias convertidas (padrão: Documentos/ClipX/Converted)
settings-tools-cmp-output-dir = Pasta padrão de compressões
settings-tools-cmp-output-dir-desc = Pasta de destino usada para mídias comprimidas (padrão: Documentos/ClipX/Compressed)
settings-tools-accel = Modo padrão de aceleração
settings-tools-accel-desc = Compartilhado entre Conversor e Compressor: escolha detecção automática de hardware, forçar hardware ou usar sempre software
settings-tools-max-concurrent = Máximo de tarefas simultâneas
settings-tools-max-concurrent-desc = Limite compartilhado de execuções simultâneas do FFmpeg para conversão ou compressão

## Filtro de origem do Terminal
terminal-source-all = Todas as origens
terminal-source-ytdlp = yt-dlp
terminal-source-ffmpeg = FFmpeg

## Compressor de Mídia
cmp-drop-title = Arraste arquivos de mídia para comprimir
cmp-drop-desc = Arraste vídeos ou áudios — ou clique em Abrir mídia para reduzir o tamanho.
cmp-queue-title = Mídias adicionadas
cmp-queue-count-one = 1 arquivo pronto
cmp-queue-count-many = { $count } arquivos prontos
cmp-queue-compressing = Comprimindo ({ $done }/{ $total })
cmp-overall-progress = { $done }/{ $total } concluídos
cmp-clear-completed = Limpar concluídos
cmp-compress-selected = Comprimir selecionada
cmp-compress-all = Comprimir todas
cmp-cancel-all = Cancelar todas
cmp-cancel = Cancelar
cmp-retry = Tentar novamente
cmp-remove = Remover
cmp-open-file = Abrir arquivo
cmp-open-folder = Abrir pasta
cmp-open-source-folder = Abrir pasta original
cmp-copy-name = Copiar nome do arquivo
cmp-copy-source-path = Copiar caminho original
cmp-copy-output-path = Copiar caminho comprimido
cmp-apply-compatible = Aplicar às compatíveis
cmp-settings-title = Configurações de compressão
cmp-mode = Modo de compressão
cmp-mode-quality = Qualidade
cmp-mode-balanced = Equilibrado
cmp-mode-max = Compressão máxima
cmp-mode-custom = Personalizado
cmp-video-codec = Codec de vídeo
cmp-crf = Qualidade (CRF)
cmp-video-bitrate = Bitrate de vídeo
cmp-target-size = Tamanho alvo (MB)
cmp-target-size-none = Automático
cmp-resolution = Resolução
cmp-fps = Taxa de quadros (FPS)
cmp-preset = Preset de codificação
cmp-keep-aspect = Preservar proporção
cmp-accel-mode = Aceleração
cmp-audio-codec = Codec de áudio
cmp-audio-bitrate = Bitrate de áudio
cmp-audio-vbr = Bitrate variável (VBR)
cmp-sample-rate = Taxa de amostragem
cmp-channels = Canais
cmp-channels-mono = Mono (1)
cmp-channels-stereo = Estéreo (2)
cmp-image-format = Formato de saída
cmp-image-same = Igual ao original
cmp-image-quality = Qualidade da imagem
cmp-lossless = Compressão sem perdas
cmp-preserve-transparency = Preservar transparência
cmp-alpha-warning = JPEG não suporta transparência; pixels transparentes serão achatados.
cmp-preserve-metadata = Preservar metadados
cmp-original = Original
cmp-auto = Automático
cmp-copy = Copiar
cmp-output-folder = Pasta de destino
cmp-browse = Procurar
cmp-comparison-title = Comparação de tamanho
cmp-original-size = Tamanho original
cmp-estimated-size = Tamanho estimado
cmp-estimated-reduction = Redução estimada
cmp-final-size = Tamanho final
cmp-actual-reduction = Redução real
cmp-estimate-unavailable = Indisponível (bitrate variável / CRF)
cmp-estimate-target = ~{ $size } (alvo)
cmp-saved = { $size } economizados
cmp-larger = { $size } maior
cmp-pending-final = Pendente
cmp-state-pending = Pronto
cmp-state-queued = Na fila
cmp-state-compressing = Comprimindo
cmp-state-completed = Concluído
cmp-state-failed = Falhou
cmp-state-cancelled = Cancelado
cmp-fallback-sw = Fallback para software
cmp-ffmpeg-unavailable = FFmpeg não foi encontrado. Instale o FFmpeg ou configure o caminho nas Configurações.
cmp-notif-completed = Compressão concluída
cmp-notif-failed = Falha na compressão
cmp-empty-title = Nenhum arquivo na fila do compressor
cmp-file-picker-title = Selecionar arquivos de mídia para comprimir
cmp-elapsed = { $time } decorridos
cmp-eta = Restam { $time }

state-deleted = Excluído
tip-deleted-file = Este arquivo não existe mais no disco.
state-unavailable = Indisponível
ctx-remove-from-list = Remover da lista
ctx-add-favorite = Adicionar aos favoritos
ctx-remove-favorite = Remover dos favoritos
tip-favorited = Favorito
ctx-copy-original-url = Copiar URL original

# Atualização automática
settings-section-updates = Atualizações
pref-auto-check-updates = Verificar atualizações automaticamente
pref-auto-check-updates-info = Verifica novas releases do ClipX em segundo plano.
pref-auto-download-updates = Baixar atualizações automaticamente
pref-auto-download-updates-info = Baixa atualizações disponíveis silenciosamente em segundo plano.
pref-auto-install-updates = Instalar atualizações automaticamente
pref-auto-install-updates-info = Aplica atualizações preparadas quando o ClipX é fechado.
pref-release-channel = Canal de lançamento
pref-release-channel-stable = Estável
pref-check-app-updates = Verificar atualizações
pref-check-updates-info = Consultar agora as releases oficiais do ClipX.
pref-check-updates-btn = Verificar agora
pref-check-updates-download-btn = Baixar atualização
pref-check-updates-restart-btn = Reiniciar para atualizar
pref-check-updates-checking = Verificando…
pref-check-updates-up-to-date = O ClipX está atualizado.
pref-current-version = Versão atual
pref-last-checked = Última verificação
pref-last-checked-never = Nunca

statusbar-update-checking = Verificando atualizações...
statusbar-update-downloading = Baixando atualização...
statusbar-update-downloading-pct = Baixando atualização · { $pct }%
statusbar-update-verifying = Verificando atualização...
statusbar-update-ready = Reiniciar para atualizar
statusbar-update-installing = Instalando atualização...
statusbar-update-available = Atualização disponível · { $version }
statusbar-update-failed = Falha na atualização
statusbar-update-ready-tooltip = Reinicie o ClipX para aplicar { $version }
statusbar-update-blocked = Conclua { $count } operação(ões) ativa(s) antes de reiniciar para atualizar.
update-inline-downloading = Baixando { $version } · { $progress } ({ $speed })
update-inline-verifying = Verificando integridade e proveniência de { $version }…
update-inline-ready = { $version } foi verificada e está pronta. Será aplicada ao fechar o ClipX.
update-inline-ready-manual = { $version } foi verificada e está pronta. Reinicie o ClipX para aplicá-la.
update-inline-available = A versão { $version } está disponível ({ $size }).
update-inline-bg-check-off = A verificação automática está desativada. Você ainda pode verificar manualmente.

update-dialog-title = Atualização disponível
update-dialog-current = Versão atual
update-dialog-new = Nova versão
update-dialog-size = Tamanho do download
update-dialog-size-unknown = Desconhecido
update-dialog-view-notes = Ver notas da versão
update-dialog-later = Depois
update-dialog-download-install = Baixar e instalar
update-dialog-install-now = Instalar e reiniciar
update-dialog-defer = Instalar depois
update-dialog-retry = Tentar novamente
update-dialog-close = Fechar
update-dialog-cancel = Cancelar
update-dialog-open-release = Abrir página da release
update-dialog-downloading = Baixando atualização…
update-dialog-verifying = Verificando integridade e proveniência…
update-dialog-ready = Atualização verificada e pronta para instalar.
update-dialog-installing = Iniciando atualização…
update-dialog-cancelled = Download da atualização cancelado.
update-dialog-failed = Falha na atualização
update-dialog-rate-limit = Limite da API do GitHub atingido. Tente novamente mais tarde.
update-dialog-dev-build = A instalação automática não está disponível em builds de desenvolvimento. Abra a página oficial da release para baixar manualmente.
update-dialog-not-writable = A pasta do AppImage não permite escrita. Abra a página oficial da release para baixar manualmente.
update-dialog-active-ops-title = Operações em andamento
update-dialog-active-ops-desc = { $count } operação(ões) está(ão) em execução. Concluí-las antes de reiniciar evita interrupções.
update-notif-available-title = Atualização do ClipX disponível
update-notif-available-body = A versão { $version } está disponível para download.
update-notif-ready-title = Atualização do ClipX pronta
update-notif-ready-body = A versão { $version } foi verificada e está pronta para instalar.

# Download em lote
batch-title = Download em lote
batch-step-links = Links
batch-step-configure = Configurar
batch-step-review = Revisar
batch-links-label = URLs de mídia (uma por linha)
batch-links-placeholder = Cole uma ou mais URLs, uma por linha…
batch-btn-paste = Colar
batch-btn-clear = Limpar
batch-count-valid = { $count } válida(s)
batch-count-invalid = { $count } inválida(s)
batch-count-duplicate = { $count } duplicada(s)
batch-count-truncated = { $count } ignorada(s) (limite { $max })
batch-btn-continue = Continuar
batch-btn-download-all = Baixar tudo
batch-inspecting-progress = Obtendo metadados ({ $done } / { $total })…
batch-inspect-done = Metadados prontos ({ $ready } / { $total })
batch-mode-global = Configurações globais
batch-mode-individual = Configurações individuais
batch-section-media-list = Mídias do lote
batch-item-loading = Obtendo metadados…
batch-item-ready = Pronta
batch-item-failed = Falhou
batch-item-retry = Tentar novamente
batch-item-remove = Remover
batch-item-customized = Personalizada
batch-item-reset = Restaurar global
batch-item-playlist-dup = Já está no lote
batch-item-playlist-select = Selecionar itens
batch-item-playlist-all = Playlist inteira
batch-field-type = Tipo de mídia
batch-field-format = Formato de saída
batch-field-quality = Qualidade
batch-field-fps = Taxa de quadros
batch-field-audio-quality = Qualidade de áudio
batch-field-subtitles = Legendas
batch-field-priority = Prioridade
batch-type-video = Vídeo
batch-type-audio = Áudio
batch-fps-auto = Automático
batch-quality-best = Melhor disponível
batch-review-items = Mídias selecionadas
batch-review-playlists = Playlists
batch-review-errors = Indisponíveis / falhas
batch-review-destination = Destino
batch-review-priority = Prioridade
batch-review-estimated-size = Tamanho estimado
batch-review-approx = ~{ $size } (aprox.)
batch-review-unknown = Desconhecido
batch-review-mode-mixed = Global + { $count } personalizada(s)
batch-review-mode-global = Configurações globais
batch-review-skipped-hint = Itens com falha ou vazios serão ignorados.
batch-added-msg = { $count } download(s) adicionado(s) em Downloads.
notif-batch-summary-title = Download em lote concluído
notif-batch-summary-body = { $completed } concluído(s) · { $failed } falha(s) · { $cancelled } cancelado(s)

# Preview temporário do diálogo de atualização (somente builds debug)
pref-preview-update-dialog = Visualizar diálogo de atualização
pref-preview-update-dialog-info = Apenas em desenvolvimento: abre o diálogo real de atualização com dados simulados (sem rede).
update-preview-badge = Modo de visualização (dados simulados — sem rede ou instalação)

# Janela Unificada de Download
dl-mode-smart = Inteligente
dl-mode-custom = Personalizado
dl-mode-batch = Lote
dl-url-placeholder = Cole uma URL de mídia...
dl-url-invalid = Informe uma URL HTTP ou HTTPS válida.
dl-url-duplicate = Esta URL já está na fila ou sendo baixada.
dl-mode-smart-desc = Usa suas preferências padrão para obter os metadados e iniciar o download automaticamente.
dl-mode-custom-desc = Obtém os metadados primeiro para escolher formato, qualidade, legendas, nome e destino.
dl-mode-batch-desc = Cole uma URL por linha para obter metadados simultaneamente e configurar os downloads em conjunto ou individualmente.
dl-batch-preserved = { $count } URLs preservadas no modo Lote
dl-clipboard-unavailable = Nenhuma URL HTTP ou HTTPS válida foi encontrada na área de transferência.
dl-smart-playlist-fallback = O Download inteligente não está disponível para playlists — alternado para Personalizado.
dl-btn-clear = Limpar
dl-btn-paste = Colar
dl-quick-smart-tip = Download inteligente rápido da área de transferência
dl-new-download-tip = Novo download
dl-loading-title = Preparando seu download
dl-loading-desc-smart = Analisando o link para que o ClipX escolha a melhor opção com suas preferências padrão.
dl-loading-desc-custom = Analisando o link para que você possa escolher formato, qualidade, legendas e destino.
dl-loading-desc-batch = Obtendo metadados de cada link antes de configurar seus downloads em lote.
dl-loading-footer-active = Obtendo detalhes da mídia…
dl-loading-footer-failed = Não foi possível preparar este download.
dl-loading-retry = Tentar novamente

# Perfis de Download Inteligente e Gerenciamento
settings-sub-downloads-general = Geral
settings-sub-smart-download = Download inteligente
profile-section-profiles = Perfis de download
profile-section-media = Configurações de mídia
profile-section-metadata = Metadados e pós-processamento
profile-section-file = Arquivo e destino
profile-section-behavior = Comportamento de download
profile-active = Perfil ativo
profile-active-desc = Perfil padrão usado pelo Download inteligente em todo o ClipX.
profile-manage = Gerenciar perfis
profile-manage-desc = Crie, edite, duplique, renomeie ou restaure perfis de download.
profile-window-title = Perfis de download
profile-new = Novo perfil
profile-set-active = Definir como ativo
profile-rename = Renomear
profile-duplicate = Duplicar
profile-reset-defaults = Restaurar padrões
profile-delete = Excluir
profile-builtin-badge = Predefinido
profile-restore-all = Restaurar padrões
profile-media-type = Tipo de mídia
profile-media-video = Vídeo
profile-media-audio = Áudio
profile-output-format = Formato de saída
profile-format-auto = Automático
profile-max-resolution = Resolução máxima
profile-resolution-original = Original
profile-fps = Taxa de quadros
profile-fps-original = Original
profile-video-codec = Codec de vídeo
profile-audio-codec = Codec de áudio
profile-audio-bitrate = Bitrate de áudio
profile-bitrate-best = Melhor disponível
profile-audio-quality = Qualidade de áudio
profile-embed-metadata = Incorporar metadados
profile-embed-thumbnail = Incorporar capa
profile-embed-chapters = Incorporar capítulos
profile-download-subs = Baixar legendas
profile-embed-subs = Incorporar legendas
profile-sub-lang = Idioma das legendas
profile-use-default-folder = Usar pasta padrão de downloads
profile-custom-folder = Pasta do perfil
profile-organize-by-type = Organizar downloads por tipo
profile-filename-template = Modelo de nome de arquivo
profile-filename-template-desc = Suporta { $vars }.
profile-duplicate-behavior = Arquivos duplicados
profile-dup-skip = Ignorar existente
profile-dup-keep = Manter ambos
profile-dup-replace = Substituir existente
profile-priority = Prioridade de download
profile-quality-fallback = Quando a qualidade desejada estiver indisponível
profile-fallback-best = Melhor disponível dentro dos limites
profile-fallback-ask = Perguntar antes de baixar
profile-fallback-cancel = Cancelar download
profile-playlist-behavior = Ao receber uma playlist
profile-playlist-custom = Abrir no Download personalizado
profile-playlist-all = Baixar playlist inteira
profile-playlist-cancel = Cancelar download
profile-lossless-note = FLAC e bitrates altos preservam ou recodificam a fonte disponível e não melhoram a qualidade original.
profile-summary-format = Formato
profile-summary-quality = Qualidade
profile-summary-audio = Áudio
profile-summary-bitrate = Bitrate
profile-summary-metadata = Metadados
profile-summary-meta-on = Incorporados
profile-summary-meta-off = Nenhum
dl-profile-section = Perfil de download
dl-profile-smart-note = Baixar automaticamente usando o perfil selecionado.
update-dialog-subtitle = ClipX { $version }
update-dialog-ready-desc = Uma nova versão do ClipX está pronta para instalar.
update-preview-pill = Modo de visualização · dados simulados
storage-available = disponíveis
storage-used = Usado
storage-free = Livre
storage-total = Total
storage-open-folder = Abrir pasta
storage-refresh = Atualizar
storage-refreshing = Verificando armazenamento…
storage-badge-global = Padrão global
storage-used-by = Usado por: { $profiles }
storage-volume-disconnected = Volume desconectado ou indisponível
storage-volume-unavailable = Não foi possível consultar as informações de armazenamento
storage-read-only = Somente leitura
storage-usage-videos = Vídeos
storage-usage-audio = Áudio
storage-usage-playlists = Playlists
storage-usage-other = Outros
storage-usage-cache = Cache
storage-usage-temp = Arquivos temporários
storage-usage-total = Uso total de armazenamento
storage-usage-note = Contabiliza apenas arquivos gerenciados pelo ClipX, excluindo arquivos pessoais em pastas compartilhadas.
storage-low-space-warn = Pouco espaço em disco
storage-critical-space-warn = Espaço em disco crítico
profile-save-to = Salvar em
profile-save-default = Pasta padrão de downloads
profile-save-custom = Pasta personalizada
profile-organize-inherit = Herdar configuração global
profile-organize-enabled = Ativado
profile-organize-disabled = Desativado
profile-dest-empty = Escolha uma pasta personalizada
profile-dest-disconnected = Volume desconectado ou indisponível
profile-dest-not-writable = Sem permissão de escrita na pasta
profile-dest-invalid = Caminho de pasta inválido
dl-dest-error-empty-custom = Este perfil exige uma pasta personalizada válida. Corrija-a em Perfis ou Configurações antes de baixar.
dl-dest-error-unavailable = Pasta de destino indisponível ou sem permissão de escrita: { $path }
dl-smart-destination = Destino

# Destino por operação (Novo download: Smart, Personalizado, Em lote)
dest-mode-profile = Padrão do perfil
dest-mode-custom = Pasta personalizada
tip-dest-restore = Restaurar padrão do perfil

# Validação de arquivos de mídia locais
media-input-rejected-image = “{ $file }” é uma imagem. O ClipX aceita apenas arquivos de vídeo e áudio.
media-input-rejected-unsupported = “{ $file }” não é um formato de vídeo ou áudio suportado.
media-input-rejected-many = { $count ->
    [one] { $count } arquivo foi ignorado
   *[other] { $count } arquivos foram ignorados
} — o ClipX aceita apenas arquivos de vídeo e áudio.
media-picker-filter = Vídeo e áudio

settings-sub-layout = Layout
pref-navigation-layout = Layout de navegação
pref-navigation-layout-info = Barra lateral à esquerda ou barra de ferramentas abaixo da barra de título.
layout-vertical = Vertical
layout-horizontal = Horizontal
pref-show-menu-bar = Mostrar barra de menus
pref-show-menu-bar-info = Menus Arquivo, Editar, Exibir, Ferramentas e Ajuda na barra de título. F10 abre.
menu-file = Arquivo
menu-edit = Editar
menu-view = Exibir
menu-tools = Ferramentas
menu-help = Ajuda
menu-open = Menu
menu-exit = Sair
menu-rename = Renomear
menu-copy-url = Copiar URL
menu-select-all = Selecionar tudo
menu-remove = Remover
menu-properties = Propriedades
menu-find = Pesquisar
menu-preferences = Preferências…
menu-show-sidebar = Barra lateral expandida
menu-show-status-bar = Barra de status
menu-font-larger = Aumentar fonte
menu-font-smaller = Diminuir fonte
menu-font-reset = Restaurar fonte padrão
menu-website = Website
menu-report-issue = Relatar um problema
menu-check-updates = Verificar atualizações
menu-about = Sobre o ClipX
menu-diagnostics = Diagnóstico
update-dialog-title-check = Atualização do software
update-dialog-check-failed = Não foi possível verificar atualizações. Confira sua conexão.
tool-section-format = Formato
tool-section-video = Vídeo
tool-section-audio = Áudio
tool-section-image = Imagem
tool-section-compression = Compressão
tool-section-estimate = Estimativa de tamanho
tool-advanced = Configurações avançadas
tool-settings = Configurações
tool-drop-compact = Solte mais arquivos aqui
tool-files-count = { $count ->
    [one] { $count } arquivo
   *[other] { $count } arquivos
}
tool-status-running = { $count } em andamento
tool-status-done = Concluídos: { $count }
tool-status-failed = Com falha: { $count }
action-select-profile = Selecionar perfil

## Trimmer
nav-trimmer = Trimmer
ctx-trim-media = Recortar mídia
settings-tools-trimmer-enabled = Trimmer
settings-tools-trimmer-enabled-desc = Exibe a ferramenta de recorte de vídeo e áudio.
media-open = Abrir mídia
trim-close = Fechar mídia
trim-no-media = Nenhuma mídia aberta
trim-empty-title = Abra um vídeo ou áudio
trim-empty-hint = Escolha em Abrir mídia, arraste o arquivo para cá ou use “Recortar mídia” em um download.
trim-loading = Lendo a mídia…
trim-analyzing = Analisando o áudio…
trim-open-failed = Não foi possível abrir este arquivo
trim-audio-unavailable = Saída de áudio indisponível: a prévia fica sem som. O áudio é mantido na exportação.
trim-play = Reproduzir (Espaço)
trim-pause = Pausar (Espaço)
trim-back = Voltar 5 segundos
trim-forward = Avançar 5 segundos
trim-prev-frame = Quadro anterior (←)
trim-next-frame = Próximo quadro (→)
trim-set-start = Definir início no cursor (I)
trim-set-end = Definir fim no cursor (O)
trim-play-selection = Reproduzir seleção (P)
trim-mute = Silenciar (M)
trim-zoom-in = Aproximar (+, Ctrl+rolagem)
trim-zoom-out = Afastar (−)
trim-fit = Ajustar linha do tempo (0)
trim-start = Início
trim-end = Fim
trim-duration = Duração
trim-reset = Selecionar tudo (R)
trim-accurate = Recorte preciso
trim-lossless = Recorte sem perdas
trim-accurate-note = Cortes exatos. A mídia é recodificada, mantendo os codecs de origem quando há codificador disponível.
trim-lossless-note = Sem recodificação. O início recua até o keyframe anterior e alguns formatos podem variar levemente o corte.
trim-keyframe-note = Sem recodificação. O arquivo começará em { $time }, { $delta } s antes da sua marca.
trim-name-placeholder = Nome do arquivo (opcional)
trim-export = Exportar
trim-notif-done = Recorte concluído
trim-notif-failed = Falha no recorte
media-from-computer = Do computador…
media-from-library = Da biblioteca
media-library-empty = Nenhuma mídia baixada
trim-export-settings = Configurações de exportação
trim-method = Método de recorte
trim-file-name = Nome do arquivo de saída
trim-destination = Pasta de destino

# API
settings-cat-api = API
pref-api-enabled = Ativar o servidor de API
pref-api-enabled-info = Permite que programas deste computador se comuniquem com o ClipX por HTTP. Ele nunca fica acessível pela rede.
pref-api-port = Porta
pref-api-port-info = Um número de 1024 a 65535. É aplicada ao pressionar Enter ou sair do campo.
pref-api-status = Status
api-status-disabled = Desligado
api-status-starting = Iniciando…
api-status-running = Em execução
api-status-port-in-use = Parado: a porta { $port } já está em uso
api-status-failed = Parado: { $error }
pref-api-token = Token de acesso
pref-api-token-info = Envie como Bearer token. Gerar um novo desconecta os programas que usam o antigo.
api-token-copy = Copiar
api-token-regenerate = Gerar novo
api-token-copied = Token copiado
api-token-regenerated = Um novo token está em uso
api-token-error = Não foi possível acessar o token: { $error }
pref-api-folders = Pastas autorizadas
pref-api-folders-info = A API pode converter, comprimir e cortar arquivos destas pastas, além das pastas de download e de saída do ClipX.
api-section-server = Servidor
api-section-access = Acesso
api-section-media = Mídia
api-folders-empty = Nenhuma pasta adicionada
api-folders-add = Adicionar pasta
api-folders-remove = Remover
api-folders-refused = Não é possível autorizar um disco inteiro; escolha uma pasta
pref-api-swagger = Documentação da API
pref-api-swagger-info = Abre o Swagger UI no navegador enquanto o servidor está em execução.
api-swagger-open = Abrir Swagger UI
api-trims-title = Cortes da API
api-trim-queued = Na fila
api-trim-running = Cortando
api-trim-completed = Concluído
api-trim-failed = Falhou
api-trim-cancelled = Cancelado
api-trim-cancel = Cancelar
api-trim-dismiss = Dispensar

# Clippy
assistant-toggle = Clippy
assistant-new = Nova conversa
assistant-history = Histórico
assistant-settings = Configurações do Chat
assistant-close = Fechar
assistant-chat = Conversa
assistant-greeting = Olá! Como posso ajudar?
assistant-intro = Pergunte sobre seus downloads e mídias ou comece por uma sugestão.
assistant-suggest-download = Baixar um vídeo a partir de um link
assistant-suggest-convert = Converter um arquivo para MP4
assistant-suggest-recent = O que baixei recentemente?
assistant-suggest-organize = Como organizar meus downloads?
assistant-placeholder = Pergunte ao Clippy…
assistant-attach-remove = Remover anexo
assistant-send =  Enviar
assistant-thinking = Pensando
assistant-setting-model = Modelo
assistant-setting-provider = Provedor
assistant-setting-none = Ainda não conectado
settings-cat-clippy = Clippy
clippy-section-assistant = Assistente
clippy-section-provider = Provedor
clippy-section-replies = Respostas
pref-clippy-enabled = Ativar Clippy
pref-clippy-enabled-info = Mostra o botão e o painel do assistente
pref-clippy-confirm = Confirmar ações
pref-clippy-confirm-info = Perguntar antes de uma operação que modifique dados ou arquivos
pref-clippy-provider = Provedor
pref-clippy-provider-info = O serviço que responde
pref-clippy-base-url = URL base
pref-clippy-base-url-info = Endereço do servidor
pref-clippy-api-key = Chave de API
pref-clippy-api-key-info = Guardada no cofre de credenciais do sistema, nunca no arquivo de configurações
pref-clippy-model = Modelo
pref-clippy-model-info = Digite um identificador ou escolha na lista
pref-clippy-test = Testar conexão
pref-clippy-test-info = Verifica o endereço, a chave e o modelo sem gerar conteúdo
pref-clippy-temperature = Temperatura
pref-clippy-temperature-info = Quanto maior, mais criativo. Vazio usa o padrão do provedor
pref-clippy-max-tokens = Máximo de tokens de saída
pref-clippy-max-tokens-info = Limite de cada resposta. Vazio usa o padrão do provedor
pref-clippy-instructions = Instruções do sistema
pref-clippy-instructions-info = Orientações complementares para todas as conversas
clippy-provider-choose = Escolher…
clippy-url-required = Informe o endereço do servidor, como http://localhost:1234/v1
clippy-url-used = As requisições vão para { $url }
clippy-key-checking = Verificando…
clippy-key-stored = Salva
clippy-key-save = Salvar
clippy-key-cancel = Cancelar
clippy-key-show = Mostrar
clippy-key-hide = Ocultar
clippy-key-replace = Substituir
clippy-key-remove = Remover
clippy-model-refresh = Atualizar lista
clippy-model-loading = Carregando modelos…
clippy-model-none = O provedor não listou modelos. Digite o identificador acima.
clippy-model-no-match = Nenhum modelo corresponde
clippy-test-button = Testar
clippy-test-running = Testando…
clippy-test-ok = Conectado. O modelo está disponível.
clippy-error-store = O cofre de credenciais do sistema não está disponível ou está bloqueado
clippy-error-store-failed = O cofre de credenciais do sistema recusou a operação
clippy-error-missing-key = Salve uma chave de API primeiro
clippy-error-invalid-key = A chave de API tem caracteres inválidos
clippy-error-invalid-url = A URL base não é válida
clippy-error-insecure-url = A chave só é enviada por HTTPS ou para este computador
clippy-error-invalid-model = Informe um identificador de modelo válido
clippy-error-unreachable = Não foi possível acessar o servidor
clippy-error-timeout = O servidor não respondeu a tempo
clippy-error-unauthorized = A chave de API não foi aceita
clippy-error-forbidden = Acesso negado para esta chave
clippy-error-model = Este modelo não está disponível
clippy-error-not-found = Nenhuma API foi encontrada neste endereço
clippy-error-rate-limit = Limite de requisições atingido. Tente mais tarde.
clippy-error-rate-limit-wait = Limite de requisições atingido. Tente em { $seconds } s.
clippy-error-status = O servidor retornou o erro { $status }
clippy-error-response = A resposta do servidor não foi compreendida
assistant-setup-title = Configure o Clippy
assistant-setup-body = Escolha um provedor e um modelo para começar.
assistant-open-settings = Abrir configurações
assistant-model-none = Sem modelo
assistant-model-manage = Gerenciar nas configurações…
assistant-attach = Anexar vídeo ou áudio
assistant-stop = Parar
assistant-stopping = Parando…
assistant-retry = Tentar novamente
assistant-jump = Ir para o mais recente
assistant-history-delete = Excluir conversa
assistant-history-search = Pesquisar conversas
assistant-history-today = Hoje
assistant-history-yesterday = Ontem
assistant-history-week = Últimos 7 dias
assistant-history-older = Mais antigas
assistant-history-empty = Nenhuma conversa ainda
assistant-history-empty-hint = O que você pedir ao Clippy fica guardado aqui.
assistant-history-no-match = Nada encontrado
assistant-history-no-match-hint = Tente outras palavras.
assistant-delete-title = Excluir conversa?
assistant-delete-body = “{ $title }” será excluída permanentemente.
assistant-delete-confirm = Excluir
assistant-group-model = Modelo ativo
assistant-group-conversation = Esta conversa
assistant-group-context = Uso do contexto
assistant-style = Estilo de resposta
assistant-style-concise = Concisa
assistant-style-balanced = Equilibrada
assistant-style-detailed = Detalhada
assistant-language = Idioma das respostas
assistant-language-auto = Automático
assistant-temporary = Conversa temporária
assistant-temporary-hint = Não é salva no histórico.
assistant-temporary-started = Escolha antes da primeira mensagem.
assistant-tools = Permitir ferramentas
assistant-tools-hint = Permite ao Clippy agir sobre downloads e mídias.
assistant-confirm = Confirmar ações
assistant-confirm-hint = Perguntar antes de cada alteração nesta conversa.
assistant-confirm-global = Já exigido pelas configurações globais.
assistant-context-used = { $used } de { $window } tokens ({ $percent }%)
assistant-context-tokens = { $used } tokens. O modelo não informa o tamanho da janela.
assistant-context-unknown = Aparece após uma resposta, quando o provedor informa.
assistant-restore = Restaurar preferências
assistant-question-multiple = Escolha quantas quiser.
assistant-question-own = Ou responda com suas palavras
assistant-question-confirm = Confirmar
assistant-question-dismiss = Dispensar
assistant-question-unanswered = Sem resposta
assistant-tool-list-profiles = Consultando os perfis de download
assistant-tool-get-profile = Verificando um perfil de download
assistant-tool-set-favorite = Atualizando os favoritos
assistant-ask-set-favorite = Alterar seus favoritos?
assistant-op-missing = Concluído · arquivo não encontrado
assistant-op-unknown = Resultado desconhecido: o ClipX foi fechado antes
assistant-op-untitled = Sem título
assistant-op-locate = Localizar na biblioteca
assistant-confirm-repeated = Isso já foi feito antes nesta conversa.
assistant-edit = Editar mensagem
assistant-edit-send = Reenviar
assistant-message-delete = Excluir mensagem
assistant-message-delete-title = Excluir esta mensagem?
assistant-message-delete-body = Ela e tudo o que veio depois nesta conversa serão removidos. Downloads, operações e arquivos continuam como estão.
assistant-hint-download = Baixe um vídeo em MP3…
assistant-hint-convert = Converta meu último download para MP4…
assistant-hint-profile = Quais perfis de download eu tenho?
assistant-hint-trim = Corte os primeiros 30 segundos de um vídeo…
assistant-hint-recent = O que baixei recentemente?
assistant-event-done = { $title } foi concluído
assistant-event-failed = { $title } falhou
assistant-event-cancelled = { $title } foi cancelado
assistant-event-interrupted = { $title } foi interrompido
assistant-clipping = Clipando
assistant-processing = Processando
assistant-working = Trabalhando nisso
assistant-connecting = Ligando os pontos
assistant-tool-update-plan = Atualizando o plano
assistant-plan = Plano
assistant-history-rename = Renomear conversa
assistant-command-download = Baixar de um endereço
assistant-command-convert = Converter um arquivo
assistant-command-compress = Reduzir um arquivo
assistant-command-trim = Salvar um trecho
assistant-command-search = Buscar na biblioteca
assistant-command-favorites = Mostrar favoritos
assistant-command-help = O que o Clippy faz
assistant-pop-out = Abrir em janela separada
assistant-dock = Voltar para a janela principal
assistant-op-attempt = Tentativa { $count }
assistant-tool-create-profile = Criar perfil
assistant-tool-update-profile = Alterar perfil
assistant-tool-select-profile = Selecionar perfil
assistant-tool-delete-profile = Excluir perfil
assistant-ask-create-profile = Criar este perfil?
assistant-ask-update-profile = Sobrescrever as configurações deste perfil?
assistant-ask-select-profile = Tornar este o perfil ativo?
assistant-ask-delete-profile = Excluir este perfil?
clippy-temperature-example = Ex.: 0.7
clippy-max-tokens-example = Ex.: 4096
clippy-instructions-example = Ex.: Responda de forma concisa e priorize downloads em MP4.
assistant-sidebar-show = Mostrar conversas
assistant-sidebar-hide = Ocultar conversas
pref-clippy-separate-window = Sempre abrir na janela independente
pref-clippy-separate-window-info = Abrir o Clippy exibe a própria janela em vez da barra lateral
assistant-history-pin = Fixar
assistant-history-unpin = Desafixar
assistant-history-pinned = Fixadas
assistant-history-more = Opções da conversa
assistant-failed-auth = Falha de autenticação
assistant-failed-rate = Limite de requisições atingido
assistant-failed-connection = Problema de conexão
assistant-failed-model = Modelo incompatível
assistant-failed-context = Conversa longa demais
assistant-failed-request = Requisição inválida
assistant-failed-details = Detalhes técnicos
assistant-failed-copy = Copiar detalhes
assistant-tool-remove-from-library = Removendo da biblioteca
assistant-tool-delete-media-files = Excluindo arquivos
assistant-ask-remove-from-library = Remover da biblioteca?
assistant-ask-delete-media-files = Excluir estes arquivos?
assistant-removal-keeps = Os arquivos continuam no computador. Só o ClipX deixa de listá-los.
assistant-removal-deletes = Os arquivos vão para a lixeira do sistema e saem da biblioteca.
assistant-removal-total = Mídias: { $items } · Arquivos: { $files } · { $size }
assistant-removal-no-file = Nenhum arquivo no disco
assistant-removal-remove = Remover da biblioteca
assistant-removal-delete = Excluir arquivo
assistant-op-removed = Removida da biblioteca
assistant-op-deleted = Arquivo excluído
assistant-failed-dismiss = Fechar aviso
assistant-confirm-allow = Permitir
assistant-confirm-cancel = Cancelar
assistant-notice-stopped = Interrompido
assistant-notice-length = A resposta atingiu o limite de tokens
assistant-notice-refused = O modelo recusou responder
assistant-notice-limit = Interrompido após muitas chamadas de ferramentas
assistant-tool-arguments = Argumentos
assistant-tool-result = Resultado
assistant-tool-list-downloads = Consultar a biblioteca
assistant-tool-get-download = Consultar um download
assistant-tool-start-download = Iniciar um download
assistant-tool-wait-for-download = Aguardando o download
assistant-tool-wait-for-operation = Aguardando a operação
assistant-tool-cancel-download = Cancelar um download
assistant-tool-retry-download = Repetir um download
assistant-tool-list-operations = Listar operações
assistant-tool-get-operation = Consultar uma operação
assistant-tool-convert-media = Converter um arquivo
assistant-tool-compress-media = Comprimir um arquivo
assistant-tool-trim-media = Cortar um arquivo
assistant-tool-cancel-operation = Cancelar uma operação
assistant-ask-start-download = Iniciar este download?
assistant-ask-cancel-download = Cancelar este download?
assistant-ask-retry-download = Repetir este download?
assistant-ask-convert-media = Converter este arquivo?
assistant-ask-compress-media = Comprimir este arquivo?
assistant-ask-trim-media = Cortar este arquivo?
assistant-ask-cancel-operation = Cancelar esta operação?
assistant-op-queued = Na fila
assistant-op-downloading = Baixando
assistant-op-processing = Processando
assistant-op-running = Em andamento
assistant-op-done = Concluído
assistant-op-failed = Falhou
assistant-op-cancelled = Cancelado
assistant-op-paused = Pausado
clippy-error-context = A conversa ficou longa demais para o modelo. Inicie uma nova.
clippy-error-tools = Este modelo não usa ferramentas. Escolha outro.
clippy-model-unverified = Não foi possível confirmar que este modelo suporta conversa e ferramentas.
