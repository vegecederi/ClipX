# ClipX — Português (Brasil) localization (pt-BR)

## Navegação
nav-section-library = Biblioteca
nav-section-tools = Ferramentas
nav-downloads = Downloads
nav-completed = Concluídos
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
search-completed = Pesquisar concluídos
search-history = Pesquisar no histórico
search-terminal = Pesquisar no terminal
search-converter = Pesquisar conversões
search-compressor = Pesquisar compressões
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
empty-completed-title = Nenhum download concluído
empty-completed-desc = Os downloads concluídos aparecerão aqui.
empty-history-title = Nenhum histórico de downloads
empty-history-desc = Seu histórico de downloads aparecerá aqui.
empty-playlists-title = Nenhuma playlist baixada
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
filter-group-platform = Plataforma
filter-group-resolution = Resolução
filter-group-sort = Ordenar por
filter-all-types = Todos os tipos
filter-all-formats = Todos os formatos
filter-all-states = Todos os estados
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
conv-drop-desc = Ou clique em Adicionar arquivos para converter vídeos, áudios e imagens animadas locais.
conv-add-files = Adicionar arquivos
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
settings-tools-output-dir = Pasta padrão de conversões
settings-tools-output-dir-desc = Pasta de destino usada para mídias convertidas (padrão: Documentos/ClipX/Converted)
settings-tools-accel = Modo padrão de aceleração
settings-tools-accel-desc = Escolha detecção automática de hardware, forçar hardware ou usar sempre software
settings-tools-max-concurrent = Máximo de conversões simultâneas
settings-tools-max-concurrent-desc = Quantidade de conversões FFmpeg executadas ao mesmo tempo

## Filtro de origem do Terminal
terminal-source-all = Todas as origens
terminal-source-ytdlp = yt-dlp
terminal-source-ffmpeg = FFmpeg

## Compressor de Mídia
cmp-drop-title = Arraste arquivos de mídia para comprimir
cmp-drop-desc = Arraste vídeos, áudios ou imagens — ou clique em Adicionar arquivos para reduzir o tamanho.
cmp-add-files = Adicionar arquivos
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
ctx-copy-original-url = Copiar URL original

# Atualização automática
settings-section-updates = Atualizações
pref-auto-check-updates = Verificar atualizações automaticamente
pref-auto-check-updates-info = Consulta periodicamente as releases oficiais do GitHub em segundo plano (a cada 24 horas). Nunca instala sem sua autorização.
pref-check-app-updates = Verificar atualizações
pref-check-updates-info = Consultar agora as releases oficiais do ClipX.
pref-check-updates-btn = Verificar agora
pref-check-updates-checking = Verificando…
pref-check-updates-up-to-date = O ClipX está atualizado.
pref-current-version = Versão atual
pref-last-checked = Última verificação
pref-last-checked-never = Nunca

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
