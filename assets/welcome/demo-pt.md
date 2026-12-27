# Documento de demonstração

Um exemplo de cada coisa que o editor mostra. Tudo aqui pode ser editado.

## Texto

**Negrito**, *itálico*, <u>sublinhado</u>, ~~riscado~~, ==destacado==, `código` e um [link](https://commonmark.org).

> Uma citação se separa do texto em volta.

## Listas

1. Primeiro
2. Segundo
   - Dentro do segundo

- [x] Feito
- [ ] Ainda por fazer

## Tabela

| Item | Quantidade | Preço |
| :--- | :---: | ---: |
| Caderno | 2 | 7,50 |
| Caneta | 10 | 1,20 |

## Código

```rust
/// A linha mais longa de um texto.
fn longest(text: &str) -> Option<&str> {
    text.lines().max_by_key(|line| line.len())
}
```

## Fórmula

A área de um círculo é $A = \pi r^2$. Uma fórmula maior tem o seu próprio bloco:

$$
\int_0^\infty e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}
$$

## Diagrama

```mermaid
flowchart LR
    A[Escrever] --> B{Bom?}
    B -->|Sim| C[Publicar]
    B -->|Não| A
```

## Avisos

> [!NOTE]
> Bom saber.

> [!WARNING]
> Algo que pede cuidado.
