---
title: Not printed
---

# Relatório de impressão

Ir para [Fórmulas](#fórmulas), para o [site](https://example.com/a?b=1&c="x") ou escrever para [alguém](mailto:a@example.com). Texto com **negrito**, *itálico*, ***os dois***, ~~riscado~~ e `código # [x]`.
Uma nota[^1], outra[^longa] e a primeira de novo[^1].

Quebra dura  
na mesma frase.

## Blocos

> [!WARNING]
> Um alerta com **ênfase**.

> Uma citação
>
> > dentro de outra.

1. Primeiro
2. Segundo
   - Um
   - Dois

     Parágrafo do item.
3. Terceiro

7. Sete
8. Oito

- [x] Feito
- [ ] Aberto
  - [x] Aninhado

```rust
fn main() {
    println!("olá, {}", "mundo"); // uma linha comprida o bastante para passar da largura útil da página impressa
}
```

    recuado

```vega-lite
{"mark": "bar"}
```

---

## Fórmulas

Em linha: $e^{i\pi} + 1 = 0$, $\frac{a}{b}$ e $\sum_{i=1}^n x_i$ no texto.

$$
\begin{pmatrix} a & b \\ c & d \end{pmatrix} \int_0^\infty e^{-x^2} dx = \frac{\sqrt{\pi}}{2}
$$

Fórmula inválida: $\frac{a$.

## Diagrama e imagem

```mermaid
flowchart LR
  A[Rascunho] --> B{Revisão}
  B -->|sim| C[Publicar]
  B -->|não| A
```

```mermaid
sequenceDiagram
  Ana->>Rui: Olá
  Rui-->>Ana: Oi
```

![Uma imagem local](picture.svg)

![Imagem remota](https://example.com/a.png)

## Escritas

Português: ação, à, ç, ê, õ. 中文汉字。日本語のかな。한국어. العربية مرحبا بالعالم. עברית שלום. Ελληνικά. Русский. हिन्दी. ไทย. Emoji: 😀 👩‍💻 🇧🇷 ✓ → ∑.

<details><summary>HTML</summary>mantido</details>

Linha<br/>quebrada por HTML.

## Tabela longa

| Nº | Nome | Caixas | Nota |
| -: | :--- | :----: | ---- |
| 1 | Caixa fictícia 1 | 7 | linha longa o bastante para quebrar dentro da célula da tabela |
| 2 | Caixa fictícia 2 | 14 | linha longa o bastante para quebrar dentro da célula da tabela |
| 3 | Caixa fictícia 3 | 21 | linha longa o bastante para quebrar dentro da célula da tabela |
| 4 | Caixa fictícia 4 | 28 | linha longa o bastante para quebrar dentro da célula da tabela |
| 5 | Caixa fictícia 5 | 35 | linha longa o bastante para quebrar dentro da célula da tabela |
| 6 | Caixa fictícia 6 | 42 | linha longa o bastante para quebrar dentro da célula da tabela |
| 7 | Caixa fictícia 7 | 49 | linha longa o bastante para quebrar dentro da célula da tabela |
| 8 | Caixa fictícia 8 | 56 | linha longa o bastante para quebrar dentro da célula da tabela |
| 9 | Caixa fictícia 9 | 63 | linha longa o bastante para quebrar dentro da célula da tabela |
| 10 | Caixa fictícia 10 | 70 | linha longa o bastante para quebrar dentro da célula da tabela |
| 11 | Caixa fictícia 11 | 77 | linha longa o bastante para quebrar dentro da célula da tabela |
| 12 | Caixa fictícia 12 | 84 | linha longa o bastante para quebrar dentro da célula da tabela |
| 13 | Caixa fictícia 13 | 91 | linha longa o bastante para quebrar dentro da célula da tabela |
| 14 | Caixa fictícia 14 | 98 | linha longa o bastante para quebrar dentro da célula da tabela |
| 15 | Caixa fictícia 15 | 105 | linha longa o bastante para quebrar dentro da célula da tabela |
| 16 | Caixa fictícia 16 | 112 | linha longa o bastante para quebrar dentro da célula da tabela |
| 17 | Caixa fictícia 17 | 119 | linha longa o bastante para quebrar dentro da célula da tabela |
| 18 | Caixa fictícia 18 | 126 | linha longa o bastante para quebrar dentro da célula da tabela |
| 19 | Caixa fictícia 19 | 133 | linha longa o bastante para quebrar dentro da célula da tabela |
| 20 | Caixa fictícia 20 | 140 | linha longa o bastante para quebrar dentro da célula da tabela |
| 21 | Caixa fictícia 21 | 147 | linha longa o bastante para quebrar dentro da célula da tabela |
| 22 | Caixa fictícia 22 | 154 | linha longa o bastante para quebrar dentro da célula da tabela |
| 23 | Caixa fictícia 23 | 161 | linha longa o bastante para quebrar dentro da célula da tabela |
| 24 | Caixa fictícia 24 | 168 | linha longa o bastante para quebrar dentro da célula da tabela |
| 25 | Caixa fictícia 25 | 175 | linha longa o bastante para quebrar dentro da célula da tabela |
| 26 | Caixa fictícia 26 | 182 | linha longa o bastante para quebrar dentro da célula da tabela |
| 27 | Caixa fictícia 27 | 189 | linha longa o bastante para quebrar dentro da célula da tabela |
| 28 | Caixa fictícia 28 | 196 | linha longa o bastante para quebrar dentro da célula da tabela |
| 29 | Caixa fictícia 29 | 203 | linha longa o bastante para quebrar dentro da célula da tabela |
| 30 | Caixa fictícia 30 | 210 | linha longa o bastante para quebrar dentro da célula da tabela |
| 31 | Caixa fictícia 31 | 217 | linha longa o bastante para quebrar dentro da célula da tabela |
| 32 | Caixa fictícia 32 | 224 | linha longa o bastante para quebrar dentro da célula da tabela |
| 33 | Caixa fictícia 33 | 231 | linha longa o bastante para quebrar dentro da célula da tabela |
| 34 | Caixa fictícia 34 | 238 | linha longa o bastante para quebrar dentro da célula da tabela |
| 35 | Caixa fictícia 35 | 245 | linha longa o bastante para quebrar dentro da célula da tabela |
| 36 | Caixa fictícia 36 | 252 | linha longa o bastante para quebrar dentro da célula da tabela |
| 37 | Caixa fictícia 37 | 259 | linha longa o bastante para quebrar dentro da célula da tabela |
| 38 | Caixa fictícia 38 | 266 | linha longa o bastante para quebrar dentro da célula da tabela |
| 39 | Caixa fictícia 39 | 273 | linha longa o bastante para quebrar dentro da célula da tabela |
| 40 | Caixa fictícia 40 | 280 | linha longa o bastante para quebrar dentro da célula da tabela |
| 41 | Caixa fictícia 41 | 287 | linha longa o bastante para quebrar dentro da célula da tabela |
| 42 | Caixa fictícia 42 | 294 | linha longa o bastante para quebrar dentro da célula da tabela |
| 43 | Caixa fictícia 43 | 301 | linha longa o bastante para quebrar dentro da célula da tabela |
| 44 | Caixa fictícia 44 | 308 | linha longa o bastante para quebrar dentro da célula da tabela |
| 45 | Caixa fictícia 45 | 315 | linha longa o bastante para quebrar dentro da célula da tabela |
| 46 | Caixa fictícia 46 | 322 | linha longa o bastante para quebrar dentro da célula da tabela |
| 47 | Caixa fictícia 47 | 329 | linha longa o bastante para quebrar dentro da célula da tabela |
| 48 | Caixa fictícia 48 | 336 | linha longa o bastante para quebrar dentro da célula da tabela |
| 49 | Caixa fictícia 49 | 343 | linha longa o bastante para quebrar dentro da célula da tabela |
| 50 | Caixa fictícia 50 | 350 | linha longa o bastante para quebrar dentro da célula da tabela |
| 51 | Caixa fictícia 51 | 357 | linha longa o bastante para quebrar dentro da célula da tabela |
| 52 | Caixa fictícia 52 | 364 | linha longa o bastante para quebrar dentro da célula da tabela |
| 53 | Caixa fictícia 53 | 371 | linha longa o bastante para quebrar dentro da célula da tabela |
| 54 | Caixa fictícia 54 | 378 | linha longa o bastante para quebrar dentro da célula da tabela |
| 55 | Caixa fictícia 55 | 385 | linha longa o bastante para quebrar dentro da célula da tabela |
| 56 | Caixa fictícia 56 | 392 | linha longa o bastante para quebrar dentro da célula da tabela |
| 57 | Caixa fictícia 57 | 399 | linha longa o bastante para quebrar dentro da célula da tabela |
| 58 | Caixa fictícia 58 | 406 | linha longa o bastante para quebrar dentro da célula da tabela |
| 59 | Caixa fictícia 59 | 413 | linha longa o bastante para quebrar dentro da célula da tabela |
| 60 | Caixa fictícia 60 | 420 | linha longa o bastante para quebrar dentro da célula da tabela |

[^1]: Definição da nota.
[^longa]: Definição com `código` e **ênfase**.
