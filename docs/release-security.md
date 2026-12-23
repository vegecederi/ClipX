# Segurança da distribuição do ClipX

O procedimento abaixo se aplica aos instaladores x86_64 para Linux e Windows. As ferramentas usadas na distribuição são versões fixas. Todos os downloads devem passar pela verificação SHA-256 antes da extração, execução ou inclusão nos instaladores.

## Versões e proveniência

| Ferramenta | Versão ou artefato | Fonte dos checksums |
| --- | --- | --- |
| yt-dlp | 2026.12.12 | [SHA2-256SUMS oficial](https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/SHA2-256SUMS) |
| FFmpeg e FFprobe | N-129410-g7deb6639f9, GPL estático, autobuild-2026-11-30-12-45 | [checksums.sha256 oficial](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/checksums.sha256) |
| Deno | v2.9.10 | [Linux](https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-unknown-linux-gnu.zip.sha256sum), [Windows](https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip.sha256sum) |
| AppImageTool | 1.9.1 | [Metadados oficiais da release](https://api.github.com/repos/AppImage/appimagetool/releases/tags/1.9.1), campo `assets[].digest` |
| Runtime AppImage tipo 2 | 20251108 | [Metadados oficiais da release](https://api.github.com/repos/AppImage/type2-runtime/releases/tags/20251108), campo `assets[].digest` |

Em 23/12/2026, os oito artefatos foram baixados das releases acima e tiveram seus SHA-256 calculados localmente e comparados com os digests da API oficial do GitHub. Os checksums publicados separadamente por yt-dlp, FFmpeg e Deno também coincidiram. Os hashes dos executáveis Linux extraídos de arquivos já verificados foram calculados localmente e registrados em [tools.sha256](../packaging/linux/tools.sha256). Durante a Parte 2 foi corrigida uma transcrição incompleta do digest do Deno Windows no workflow. O valor correto, confirmado pelo ZIP baixado e pelo checksum oficial, é `a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d`.

O build mensal do FFmpeg preserva a variante GPL estática usada pelo projeto. A [política de retenção](https://github.com/FFmpeg-Builds/FFmpeg-Builds#release-retention-policy) do fornecedor mantém o último build de cada mês por dois anos e os 14 últimos builds diários. Atualize para outro snapshot mensal verificado antes do término da retenção. Se um artefato desaparecer ou mudar, o build falhará.

## Atualização segura das ferramentas

1. Selecione uma versão publicada pelo projeto oficial. Para o FFmpeg, selecione um snapshot mensal retido, com pacotes estáticos GPL de Linux e Windows correspondentes à mesma revisão. Confira as mudanças e os requisitos de plataforma.
2. Obtenha o checksum oficial para cada arquivo e valide a assinatura publicada, quando disponível, com a chave oficial cuja identidade foi verificada previamente. Quando houver apenas o digest na API de releases, consulte a release por tag, identifique o nome exato do asset e registre o digest SHA-256. Baixe os arquivos dessa release e calcule seus hashes de forma independente. Interrompa a atualização se houver divergência.
3. Atualize em conjunto as URLs versionadas em [release.yml](../.github/workflows/release.yml), os nomes dos arquivos e os respectivos SHA-256 em [downloads.sha256](../packaging/linux/downloads.sha256) e nas chamadas `Get-VerifiedDownload` do Windows. Atualize também [external-components.json](../packaging/external-components.json), que registra a origem e a versão das ferramentas incluídas no SBOM. Confira os diretórios de extração do FFmpeg. Ao trocar o yt-dlp distribuído, atualize também a versão EJS embutida no inventário com base no pacote oficial, e substitua os fixtures assinados `crates/clipx-downloader/tests/fixtures/SHA2-256SUMS{,.sig}` pelos da release fixada, verificados com a chave oficial. O teste Rust exige que os hashes assinados dos dois executáveis correspondam aos pinos de distribuição.
4. Extraia os arquivos Linux somente após a verificação dos downloads, coloque os quatro executáveis em `target/tools` com seus nomes finais e regenere o manifesto de executáveis:

   ```bash
   (cd target/tools && sha256sum yt-dlp ffmpeg ffprobe deno) > packaging/linux/tools.sha256
   ```

5. Para atualizar AppImageTool ou o runtime, altere conjuntamente a URL e o SHA-256 correspondente em [build-appimage.sh](../packaging/linux/build-appimage.sh). O runtime é passado explicitamente por `--runtime-file` para evitar um download implícito. Arquivos locais em `target/` e qualquer `APPIMAGETOOL` fornecido também precisam corresponder ao hash fixado. Se houver um arquivo antigo ou incompleto no cache local, remova esse arquivo e repita o build após verificar sua origem.
6. Revise as mudanças em um único commit, mantendo a referência das fontes dos novos checksums. Execute os testes descritos abaixo e valide os instaladores em ambos os sistemas antes de publicar.

### Validações

- `cargo test --workspace --locked` e `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `actionlint` e `bash -n packaging/linux/build-appimage.sh scripts/package.sh`.
- Execute `PATH="$PWD/target/tools:$PATH" bash scripts/smoke.sh` para testar downloads e retomada com as ferramentas verificadas.
- Empacote com `./packaging/linux/build-appimage.sh target/tools` e execute o AppImage para verificar seu funcionamento. Teste também a rejeição de uma cópia alterada de um dos binários e do AppImageTool.
- Dispare o workflow Release manualmente em uma branch para produzir os instaladores e o artefato `release-checksums`. Confira a execução do instalador Windows e o AppImage em ambientes x86_64. A publicação automática exige um push de tag `v*`. A execução manual em uma branch ou tag gera os artefatos e as attestations sem publicar.

## GitHub Actions e publicação

As referências das Actions estão fixadas por SHA completo. Ao atualizá-las, confira a revisão no repositório oficial da Action, revise as mudanças desde a revisão anterior e altere o SHA e seu comentário juntos. A instalação do Rust continua selecionando o canal stable explicitamente. Os builds de distribuição usam `cargo build --release --locked` e são executados em runners novos, sem restaurar o cache de build do CI. A compilação recebe somente leitura do conteúdo. O job de checksums dispensa permissões do token de repositório; os jobs de publicação e recuperação recebem escrita de conteúdo apenas para os respectivos uploads.

O job de checksums produz `SHA256SUMS.txt` a partir dos dois instaladores e dos dois SBOMs CycloneDX, inclusive em builds manuais. O job de attestations verifica o manifesto e registra a procedência dos cinco arquivos com `actions/attest` fixada em um SHA completo. Somente esse job recebe `id-token: write` e `attestations: write`. O job de publicação verifica os cinco arquivos, a identidade do workflow e o commit da tag antes de criar a release; a opção `--verify-tag` exige que a tag já exista. A release automática acontece exclusivamente em push de tag. Ao preparar uma nova versão, atualize os nomes dos instaladores e dos SBOMs e a versão/notes nos locais de distribuição juntamente com a versão Cargo. [Documentação oficial de artifact attestations](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations).

### Recuperação de assets de uma release existente

O workflow [Update Release Assets](../.github/workflows/update-release-assets.yml) é executado na branch padrão e aceita apenas runs concluídas com sucesso de `release.yml`, identificadas pelo ID do workflow, caminho e repositório, com evento de push ou execução manual. A tag informada é resolvida pela API Git do GitHub, inclusive para tags anotadas, e o commit precisa ser idêntico a `head_sha` da execução. A verificação criptográfica exige o ref literal `refs/tags/<tag>`, o commit e o workflow assinante, incluindo seu digest. A extensão assinada runInvocationURI do certificado deve apontar para o ID da execução selecionada e para uma tentativa dessa execução (tentativas anteriores da mesma run são aceitas para permitir reruns). Assim, uma branch com o mesmo nome da tag não é suficiente. Cada artefato é selecionado pelo ID da execução, com validação dos metadados de origem (repositório, tag e commit) e do digest SHA-256 do ZIP retornado pela API antes da extração. O script verifica os membros exatos dos ZIPs, todos os arquivos esperados e o manifesto antes de fazer upload. Uma execução manual em uma tag existente permite reconstruir os arquivos para recuperação sem tentar criar outra release.

O upload normal acrescenta somente arquivos ausentes e pula arquivos com digest idêntico. Se houver arquivos diferentes, o workflow interrompe a operação antes de alterar qualquer asset, salvo se o mantenedor selecionar explicitamente `replace_existing`. Nesse caso, apenas os arquivos diferentes que passaram por todas as verificações podem ser substituídos individualmente. Releases imutáveis recusam qualquer alteração e arquivos com digest anterior indisponível também são recusados. O upload do manifesto acompanha o conjunto de arquivos verificados; atualizações de múltiplos assets pela API do GitHub não são atômicas, e uma falha durante a substituição pode exigir repetir a recuperação. A concorrência por tag serializa publicação e recuperação nos dois workflows; a tag é consultada novamente antes de cada upload. Tags de release devem ser mantidas protegidas contra movimentação ou exclusão pelos mantenedores do repositório.

### Verificação pelos usuários

Para releases produzidas após este endurecimento, instale o GitHub CLI e autentique-se se necessário. Use a tag da release que você baixou. O exemplo usa a futura v26.3; execute-o quando essa versão estiver publicada.

Linux:

```bash
tag=v26.3
repo=vegecederi/ClipX
commit=$(gh api "repos/$repo/commits/$tag" --jq .sha)
file="ClipX-${tag#v}-linux-x86_64.AppImage"

gh attestation verify "$file" --repo "$repo" \
  --signer-workflow "$repo/.github/workflows/release.yml" \
  --source-ref "refs/tags/$tag" --source-digest "$commit" \
  --signer-digest "$commit" --deny-self-hosted-runners
sha256sum --check --strict --ignore-missing SHA256SUMS.txt
```

Windows (PowerShell):

```powershell
$tag = 'v26.3'
$repo = 'vegecederi/ClipX'
$commit = gh api "repos/$repo/commits/$tag" --jq .sha
$file = "ClipX-$($tag.Substring(1))-windows-x64-setup.exe"
gh attestation verify $file --repo $repo --signer-workflow "$repo/.github/workflows/release.yml" --source-ref "refs/tags/$tag" --source-digest $commit --signer-digest $commit --deny-self-hosted-runners
if ($LASTEXITCODE -ne 0) { throw 'Falha na verificação de procedência' }
$line = @(Get-Content SHA256SUMS.txt | Where-Object { $_ -match "^[a-fA-F0-9]{64}  $([regex]::Escape($file))$" })
if ($line.Count -ne 1) { throw 'Checksum esperado ausente ou duplicado' }
$expected = $line[0].Substring(0, 64)
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -ne $expected) { throw 'SHA-256 divergente' }
```

Para verificar todos os arquivos de uma vez no Linux, coloque os dois instaladores, os dois SBOMs e o manifesto no mesmo diretório e execute `sha256sum --check --strict SHA256SUMS.txt`. O manifesto e os SBOMs também podem ser verificados pelo mesmo comando `gh attestation verify` com o nome do arquivo correspondente. Confira que tanto o SHA-256 quanto a attestation sejam válidos antes de instalar. Releases anteriores não receberam essas attestations retroativamente. [Manual do GitHub CLI](https://cli.github.com/manual/gh_attestation_verify).

## Inventário CycloneDX

Cada build gera seu próprio SBOM CycloneDX 1.6 em JSON com [generate-sbom.py](../scripts/generate-sbom.py), após criar seu instalador. O hash SHA-256 do instalador final é registrado no componente principal. As dependências Rust são obtidas por `cargo metadata --locked --filter-platform`, percorrendo as arestas normais e de build a partir de clipx-app, excluindo arestas exclusivamente de desenvolvimento. As crates do registry recebem PURLs Cargo e SHA-256 de seus arquivos-fonte conforme o lockfile. O inventário representa o grafo resolvido para a plataforma, incluindo dependências de compilação, e não uma análise de símbolos do binário otimizado.

Os executáveis externos distribuídos (yt-dlp, FFmpeg, FFprobe, Deno e, no Linux, runtime AppImage) aparecem separadamente com `clipx:component-kind=external-binary`, versão, SHA-256 do executável preparado e referência ao download oficial com o digest do arquivo original. O runtime é registrado pelo hash do insumo utilizado pelo AppImageTool, que adiciona metadados durante o empacotamento. AppImageTool e cargo-deny são ferramentas do build e não componentes distribuídos. Desde a Parte 3, a biblioteca yt-dlp-ejs 0.9.0 também é inventariada como dependência do yt-dlp 2026.12.12. Seu conteúdo está abrangido pelo digest do executável oficial, e o gerador confirma em cada runner nativo que a biblioteca local possui a versão esperada. A composição é explicitamente marcada como incompleta porque os binários externos não fornecem, neste processo, um inventário de todas as dependências internas; também não é feito inventário exaustivo da toolchain, bibliotecas do sistema ou engine do instalador Inno Setup.

Os arquivos são `ClipX-<versão>-windows-x64.cdx.json` e `ClipX-<versão>-linux-x86_64.cdx.json`. Para validação local de uma plataforma sem instalador nativo, o gerador aceita explicitamente `--inventory-only` com o caminho de instalador `-`. Esse inventário registra a ausência do instalador e omite seu hash; o workflow de distribuição continua exigindo o instalador real. O projeto usa Python da imagem de runner e sua biblioteca padrão para geração, sem introduzir novos pacotes Rust.

## Auditoria automatizada das dependências Rust

O CI executa [dependency-audit.sh](../scripts/dependency-audit.sh), que baixa cargo-deny 0.22.3 para Linux x86_64, valida o SHA-256 publicado antes da extração e executa `cargo-deny --locked check advisories bans sources`. A política [deny.toml](../deny.toml) inclui os alvos Linux GNU e Windows MSVC, consulta RustSec a cada execução, bloqueia vulnerabilidades conhecidas, crates yanked, avisos de unsoundness e fontes de terceiros não autorizadas. Apenas crates.io é autorizada como registry, e nenhuma fonte Git é autorizada. Versões duplicadas e dependências wildcard (incluindo os caminhos internos do workspace) são apontadas como warnings. As atualizações de dependências devem passar por revisão do Cargo.lock. [Configuração oficial do cargo-deny](https://embarkstudios.github.io/cargo-deny/checks/index.html).

### Resultado da primeira auditoria (23/12/2026)

- `bans: ok`, com warnings de duplicações e dependências internas por path; `sources: ok`.
- `advisories: FAILED`. O cargo-deny encontrou [RUSTSEC-2026-0459 / CVE-2026-119375](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) em `libsqlite3-sys 0.30.1`, incluído por `rusqlite 0.32.1` com SQLite bundled, via clipx-storage. O advisory relata potencial exposição local de memória ao abrir determinados pares SQLite/WAL manipulados. A versão corrigida do crate indicada pelo RustSec é 0.39.0 ou posterior. Naquele momento o CI sinalizou o problema como erro e nenhuma exceção foi criada. A correção e a nova validação estão descritas na Parte 3, abaixo.
- Este achado é concreto no grafo Rust atual, mas a lista específica da auditoria externa ainda é necessária para mapear os componentes relatados naquela revisão.

## Investigação do Cargo.lock

Os scripts de distribuição nas tags v26.1-alpha e v26.2 já usavam `cargo build --release --locked`. Durante as Partes 1 e 2, o Cargo.lock era idêntico ao de v26.2 (SHA-256 `2c6441abde3b6396d2e05d55cc61f7a0362d2c351156b5697bffa5043b2d7c8e`). As árvores de dependências do aplicativo para Linux e Windows foram resolvidas com `cargo tree --locked --target <triple> -p clipx-app`.

O lockfile cobre a resolução de crates do workspace ClipX. Os instaladores também trazem executáveis externos pré-compilados, com suas próprias árvores de dependências. Por exemplo, o [Cargo.lock do Deno v2.9.10](https://github.com/denoland/deno/blob/v2.9.10/Cargo.lock) contém pares nome/versão como `deno_core 0.415.0`, `deno_runtime 0.270.0` e `v8 158.0.0`, ausentes do lockfile do ClipX. A comparação encontrou 770 pares nome/versão presentes no lockfile do Deno e ausentes no do ClipX. Esse conjunto inclui dependências de desenvolvimento e de plataforma, sendo maior que a composição efetiva de um único executável.

FFmpeg e FFprobe incluem bibliotecas nativas do build GPL, yt-dlp inclui dependências do seu próprio empacotamento e o AppImage inclui um runtime ELF. Bibliotecas de sistema e componentes da toolchain Rust também ficam fora da resolução de crates do workspace. Assim, a presença de componentes extras na distribuição é explicável pelo empacotamento e não demonstra, por si só, uma resolução Cargo divergente.

A release v26.2 foi construída pela execução [51318064979](https://github.com/vegecederi/ClipX/actions/runs/51318064979), no commit 8ef1439. A lista específica de componentes e versões detectados pela auditoria externa será necessária para atribuir cada ocorrência a um binário ou ao aplicativo Rust com precisão. O histórico e a comparação dos lockfiles demonstram uma origem possível, mas não confirmam a origem de cada achado da auditoria.

Os checksums documentados para os instaladores se aplicam às versões iniciais distribuídas. A Parte 3 adiciona autenticação independente para as atualizações posteriores do yt-dlp.

## Validações da Parte 2 (23/12/2026)

- Testes de política de procedência: 13 aprovados, incluindo rejeição de commits, tags, repositórios e workflows divergentes, runs sem sucesso, certificados de outra run, tentativas futuras, ZIPs alterados, caminhos inesperados, manifests adulterados e substituições não autorizadas. Metadados reais da run histórica v26.2 (51318064979) foram consultados em modo leitura; a run de CI 51327923054 e a run Release 51053154286 foram rejeitadas. A run histórica correta, sem o novo artefato de checksums, também é rejeitada para recuperação. O ZIP real do artefato Linux histórico (ID 17656597160) foi baixado em modo leitura pela API de artefatos e seu SHA-256 coincidiu com o digest oficial, confirmando o formato de verificação empregado pelo script.
- SBOM Linux gerado com o AppImage real de validação e os binários verificados (603 componentes Rust e 5 binários externos, além do componente principal). SBOM Windows de teste gerado com as ferramentas Windows reais verificadas e um instalador sintético (508 componentes Rust e 4 binários externos, além do componente principal). Ambos foram validados contra o schema JSON oficial do [CycloneDX 1.6](https://github.com/CycloneDX/specification/tree/1.6/schema), incluindo a consistência das referências de dependência.
- Geração e checagem de SHA256SUMS.txt cobrindo quatro arquivos testadas com arquivos de teste. Um SBOM adulterado foi rejeitado antes da etapa de attestation.
- Cargo test: 54 testes aprovados, 3 ignorados. Smoke local com ferramentas fixadas: 2 testes aprovados, incluindo retomada. Cargo fmt, Clippy, actionlint e bash -n aprovados. O scan cargo-deny resultou no erro documentado acima; o teste de fontes e o de bans passaram.
- A emissão e a consulta de attestations da nova pipeline exigem uma execução real no GitHub Actions. A compilação e instalação nativas Windows também exigem um runner Windows. Os testes locais não publicaram release, não criaram tag e não fizeram push. A versão Cargo continua 26.2.0 até a preparação da próxima release.


## Parte 3 — Correção do SQLite e atualizações autenticadas

### SQLite

O [advisory RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) (CVE-2026-119375) lista as versões de libsqlite3-sys de 0.6.0 a 0.38.2 como afetadas quando o SQLite vulnerável é compilado com o código integrado. A correção começa em 0.39.0 (SQLite 3.54.0). O problema permite possível exposição de memória ao abrir certos pares de banco/WAL manipulados.

O ClipX atualizou rusqlite de 0.32.1 para 0.41.1, mantendo a feature bundled. A resolução fixada no Cargo.lock é libsqlite3-sys 0.39.1 (SQLite 3.54.1). O scan cargo-deny voltou a retornar advisories, bans e sources OK, sem exceções ou advisories ignorados. O SQLite continua compilado junto com o aplicativo nas duas plataformas. A tabela jobs e o formato JSON dos registros não foram migrados nem descartados.

Os fixtures history-v26.2.sqlite e history-v26.2.sqlite-wal em crates/clipx-storage/tests/fixtures foram gerados com o SQLite 3.46.0 compilado pela versão anterior do libsqlite3-sys. Contêm exclusivamente registros sintéticos de vídeo, áudio e playlist, com um registro de playlist confirmado no WAL ainda sem checkpoint. O teste abre o banco e o WAL com o Store atual, confirma a recuperação do download interrompido, a biblioteca e o histórico oculto, grava um novo registro e reabre o banco com PRAGMA integrity_check.

### Atualizador do yt-dlp

O botão existente de atualização usa [ytdlp_update.rs](../crates/clipx-downloader/src/ytdlp_update.rs). Ele identifica a origem e variante do executável atual, preserva os canais oficiais stable/nightly/master e respeita instalações gerenciadas pelo sistema. A descoberta da última release usa o redirecionamento HTTPS oficial do canal, exige uma tag de versão válida no mesmo repositório e recusa downgrade.

Após descobrir uma nova versão, o atualizador baixa SHA2-256SUMS e SHA2-256SUMS.sig de URLs que contêm a versão explícita, com TLS obrigatório, limites de tamanho e prazo para as requisições. A assinatura OpenPGP é verificada pelo rPGP em Rust usando a chave pública fixada e incorporada no executável do ClipX. A impressão digital fixada é:

```
AC0CBBE6848D6A873464AF4E57CF65933B5A7581
```

A chave foi obtida do [public.key da versão oficial 2026.12.12](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/public.key). As assinaturas dos manifests oficiais 2026.12.06 e 2026.12.12 também foram verificadas independentemente com gpgv. O processo normal de atualização não depende de GnuPG instalado na máquina do usuário. A chave de confiança não é baixada durante uma atualização. Uma eventual rotação de chave exige verificação independente de identidade e revisão do código, com atualização da impressão digital e dos fixtures assinados.

Somente após validar a assinatura o atualizador seleciona o SHA-256 exato da variante oficial e baixa o executável para um arquivo temporário exclusivo no diretório de destino. Antes de executá-lo, o hash do download precisa corresponder ao manifesto assinado. A versão, origem, variante, presença de EJS e execução de --version são verificadas no candidato autenticado. Após nova checagem de hash, a substituição por rename atômico é feita na mesma unidade. Qualquer falha deixa o executável anterior intacto e descarta o temporário. Atualizações simultâneas dentro da instância são recusadas enquanto a anterior está em andamento.

Instalações padrão com binário incluído no ClipX usam um override por usuário no diretório de dados local, em clipx/tool-updates/<versão do ClipX>/yt-dlp (ou yt-dlp.exe). Isso permite atualizar AppImages montadas somente para leitura e instalações Windows em Program Files sem alterar o instalador nem exigir privilégios administrativos. O binário original do bundle continua disponível e o override é separado por versão do aplicativo. Caminhos personalizados continuam prevalecendo e podem ser atualizados no local quando forem variantes oficiais standalone graváveis. As verificações são aplicadas no momento da atualização; o diretório local do usuário e os caminhos configurados continuam sujeitos às permissões do sistema operacional.

### Componentes EJS locais

As releases oficiais PyInstaller do yt-dlp já incluem o pacote yt-dlp-ejs. A versão fixada 2026.12.12 incorpora EJS 0.9.0, conforme o [pyproject.toml oficial](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/pyproject.toml) e os diagnósticos do binário verificado. O [guia oficial EJS](https://github.com/yt-dlp/yt-dlp/wiki/EJS) confirma que os executáveis standalone já incluem os scripts. Por isso, os instaladores ClipX e seus overrides autenticados usam --no-remote-components, mantendo --js-runtimes e o Deno distribuído. O SHA-256 do executável e a assinatura da release abrangem os scripts embutidos; não há necessidade de baixar um pacote EJS separado nem de alterar a integração normal de YouTube e YouTube Music.

Para instalações externas selecionadas pelo usuário ou resolvidas pelo PATH, foi preservado o fallback ejs:github, pois alguns pacotes de sistema ou PyPI não incluem o EJS local. O código upstream 2026.12.12 seleciona a versão EJS compatível e valida os hashes SHA3-512 esperados dos scripts conhecidos, inclusive dos scripts remotos e cacheados, conforme seu [provedor EJS](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/yt_dlp/extractor/youtube/jsc/_builtin/ejs.py). Para maximizar a procedência controlada, use os executáveis distribuídos pelo ClipX ou um yt-dlp oficial com EJS local. Os componentes e garantias de instalações externas dependem da versão instalada pelo usuário.

### Validações da Parte 3

- Cargo.lock atualizado de forma direcionada: rusqlite 0.41.1, libsqlite3-sys 0.39.1 e hashlink 0.12.3; rPGP 0.23.1 sem features padrão, com as dependências de verificação OpenPGP. Nenhuma exceção adicionada ao cargo-deny. O auditor confirmou advisories ok, bans ok e sources ok.
- Os testes de assinatura incluem os bytes originais do manifesto e a assinatura oficial do yt-dlp 2026.12.12, comparação com os hashes fixados no inventário para Windows e Linux, rejeição de assinatura/manifesto adulterados e de candidatos alterados. O teste real atualizou uma cópia descartável do executável oficial 2026.12.06 para 2026.12.12, verificou EJS e a versão após a substituição.
- Cargo test --workspace --locked: 58 aprovados e 5 testes marcados como ignorados por dependerem de servidor local ou rede. O teste de recuperação do banco legado com WAL e PRAGMA integrity_check aprovou a leitura e escrita.
- Testes reais com yt-dlp 2026.12.12 e Deno 2.9.10, sem permitir downloads EJS remotos: extração de metadados no YouTube e YouTube Music, download de um trecho de 5 segundos de vídeo Creative Commons, conversão para MP3 pelo domínio YouTube Music, download de dois trechos de uma playlist de filmes abertos e um trecho de Elephants Dream do Internet Archive. Os arquivos de teste foram validados com FFprobe. O teste Rust ignorado archive_media, que baixa o filme inteiro, foi interrompido após 180 segundos com download parcial; a consulta de metadados e o download curto do mesmo item passaram.
- Os testes de procedência da Parte 2 continuam aprovados (13 casos) e actionlint validou todos os workflows. Os arquivos assinados e os fixtures de SQLite são marcados para preservar bytes exatos no checkout do Git.
- O Clippy final, Rustfmt e o novo cargo test --workspace --locked passaram. Os três testes de smoke do ClipX passaram, incluindo playlist completa, seleção de item, áudio/vídeo, DASH e retomada com offset 523264.
- AppImage local reconstruído com cargo build --release --locked, verificação dos binários e AppImageTool/runtime fixados, compactação concluída e execução --appimage-extract-and-run --version aprovada. Arquivo de validação dist/ClipX-security-part3-validation.AppImage, SHA-256 3b8d892a27720e40ffba8618c67d5103fcdb284db75f98a9f14aa0d5106b01ff. O AppImage passou de 237.787.640 para 238.807.544 bytes neste host, aumento aproximado de 1 MB.
- SBOM Linux real target/security-part3/ClipX-linux.cdx.json (692 componentes Rust, 5 binários externos, 1 biblioteca EJS, além do componente principal); o SHA-256 do instalador registrado no SBOM foi conferido com o arquivo final. Inventário Windows target/security-part3/ClipX-windows-inventory.cdx.json (600 Rust, 4 binários externos, 1 EJS, além do componente principal) validado com os arquivos Windows oficiais. O inventário Windows não registra hash de instalador, pois este não foi compilado no host Linux. Ambos passaram na validação do schema CycloneDX 1.6 e nas referências do grafo. Incluem rusqlite 0.41.1, libsqlite3-sys 0.39.1, pgp 0.23.1 e yt-dlp-ejs 0.9.0.
- O build/instalação Windows nativo e a execução hospedada de attestations permanecem pendentes de runner GitHub Actions. Nenhuma release, tag ou push foi realizado. O aplicativo continua na versão 26.2.0 durante a preparação da v26.3.
