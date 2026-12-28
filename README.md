<h1 align="center"><img src="assets/brand/logo.png" width="112" alt=""><br>Markdown Rust</h1>

<p align="center"><strong>Editor e leitor de Markdown nativo para Windows x64.</strong><br>
Edite documentação técnica, consulte relatórios e filtre logs no mesmo aplicativo.</p>

<p align="center">
  <a href="#recursos">Recursos</a> ·
  <a href="#capturas-de-tela">Capturas de tela</a> ·
  <a href="#pacotes-da-preview">Pacotes da Preview</a> ·
  <a href="#compilação">Compilação</a>
</p>

Markdown Rust é um projeto de código aberto escrito em Rust. Usa o Markdown Core 1.3.0 como referência funcional e visual e tem perfil e canal de atualizações próprios.

A **0.5.3 Preview** foi publicada. Os pacotes foram homologados no Windows 11, incluindo instalação e desinstalação pelo assistente interativo. A compatibilidade com Windows 10 ainda não foi verificada. [Notas da Preview](docs/RELEASE-NOTES.md) · [Relatório do teste com a compilação anterior](docs/HOMOLOGATION-0.5.3.md)

## Recursos

| Área | O que você pode fazer |
| --- | --- |
| Edição e leitura | Alternar entre edição visual, código-fonte e leitura. Navegar pelo índice ou por marcadores. Usar o painel de formatação, a paleta de comandos e a inserção rápida de blocos e links. |
| Arquivos e recuperação | Trabalhar em abas, abrir pastas, pesquisar nos arquivos e comparar mudanças feitas por outro programa. Recuperar abas e texto não salvo após uma interrupção. O salvamento automático é opcional. |
| Análise de logs | Filtrar por nível, buscar nas linhas e exportar o resultado. As linhas mantêm a numeração original, e os rastros de erro aparecem junto da mensagem. |
| Aparência | Usar a interface em português do Brasil, inglês ou espanhol. Ajustar a escala, escolher temas para a interface, o documento e o código, e pré-visualizar as mudanças. |
| Documentos e saídas | Ler tabelas, listas de tarefas, fórmulas e diagramas Mermaid. Imprimir ou exportar para PDF e HTML. Com Pandoc instalado, importar documentos e exportar para outros formatos. |

## Capturas de tela

As três imagens foram capturadas no executável da candidata 0.5.3, em português, com documentos fictícios e perfis descartáveis.

### Edição visual

Abas, índice e painel de formatação ao editar uma lista de tarefas e uma tabela.

![Editor no tema claro com três abas, índice à esquerda e painel de formatação à direita](docs/images/preview-edicao.png)

### Leitura

Tema escuro com um gráfico de barras renderizado a partir de dados embutidos em Vega-Lite.

![Documento em modo Leitura com um gráfico de barras de testes por dia](docs/images/preview-leitura.png)

### Análise de logs

Filtros `ERROR` e `WARN` ativos, com números de linha e rastros dos erros à vista.

![Análise de logs exibindo apenas erros e avisos, com as linhas originais do arquivo](docs/images/preview-logs.png)

## Pacotes da Preview

Baixe os pacotes para Windows x64 na [página da versão 0.5.3 Preview](https://github.com/rsehenth/MarkdownRust/releases/tag/v0.5.3).

| Pacote | Uso |
| --- | --- |
| `markdown-rust-win-x64-0.5.3-setup.exe` | Instala no perfil do usuário e oferece registro opcional dos tipos de arquivo. A escolha do aplicativo padrão fica nas Configurações do Windows. |
| `markdown-rust-win-x64-0.5.3-portable.zip` | Extraia em uma pasta e abra `MarkdownRust.exe`. O ZIP inclui avisos e licenças de terceiros. |
| `markdown-rust-win-x64-0.5.3-portable.exe` | Execute diretamente. As licenças das dependências acompanham o pacote separado `THIRD_PARTY_LICENSES.zip`. |

A edição portátil também usa `%APPDATA%\Markdown Rust` por padrão. Para experimentar com um perfil separado, execute o arquivo portátil pelo PowerShell com a opção `--profile`.

```powershell
$perfil = Join-Path $env:TEMP ('markdown-rust-teste-' + [guid]::NewGuid().ToString('N'))
.\markdown-rust-win-x64-0.5.3-portable.exe --profile $perfil
```

Confira o SHA-256 de cada pacote em `SHA256SUMS.txt`. Os executáveis desta Preview estão sem assinatura Authenticode e o SmartScreen pode exibir um aviso. O atualizador de produção está desativado. [Guia dos pacotes](docs/WINDOWS-PACKAGE.md) · [Verificação de atualizações](docs/UPDATES.md)

## Recursos parciais e pendências

| Área | Limite atual |
| --- | --- |
| Diagramas | Há suporte a flowchart.js e js-sequence. Vega-Lite aceita um subconjunto com dados locais em `data.values`. Transformações, camadas, facetas e Vega completo estão pendentes. PlantUML usa um servidor opcional, desativado por padrão. |
| HTML e metadados | O editor exibe um subconjunto seguro de HTML em linha. Layouts HTML arbitrários e a expansão de `<details>` estão pendentes. Metadados YAML e nomes de emojis aparecem como texto. |
| Temas | Os temas são nativos. A importação de temas CSS aproveita apenas as cores e informa as regras ignoradas, como fontes e espaçamento. |
| Pastas e documentos | A árvore já permite abrir e renomear arquivos. Copiar, recortar, colar e arrastar arquivos dentro da árvore estão pendentes, assim como a migração de dados da versão 1.x. |
| Revisão e conversão | A correção ortográfica usa o Windows na edição visual, em um idioma por vez. A importação via Pandoc ainda deixa de fora as imagens incorporadas. |
| Codificações e acessibilidade | UTF-32 está pendente. Ao salvar, quebras de linha mistas são normalizadas. A validação manual com NVDA e Narrador continua pendente. |

Consulte o [roteiro](ROADMAP.md) e a [matriz de paridade com o Markdown Core 1.3.0](docs/PARITY.md) para acompanhar o que falta.

## Compilação

Use o Git para Windows com Git Bash, Rust 1.100 ou posterior para `x86_64-pc-windows-msvc`, as ferramentas C++ do Visual Studio e um SDK do Windows. Node.js executa as verificações do repositório. O empacotamento do instalador usa NSIS 3.11.

```powershell
.\tools\build-windows.ps1
```

O executável fica em `target/x86_64-pc-windows-msvc/release/markdown-rust.exe`. O script chama `cargo.sh`, que usa o cache do projeto em `.tools/cargo-home`. Defina `MR_RUSTUP_HOME` se a ferramenta Rust estiver em uma pasta local dedicada. Os passos de empacotamento e os testes isolados estão no [guia dos pacotes](docs/WINDOWS-PACKAGE.md).

## Histórico e licença

[Histórico de alterações](CHANGELOG.md) · [Notas da Preview](docs/RELEASE-NOTES.md) · [Licença MIT](LICENSE) · [Avisos de terceiros](THIRD_PARTY_NOTICES.md)
