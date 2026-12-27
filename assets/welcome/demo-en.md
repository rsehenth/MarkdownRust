# Demo document

One example of each thing the editor shows. Everything here can be edited.

## Text

**Bold**, *italic*, <u>underlined</u>, ~~struck~~, ==highlighted==, `code` and a [link](https://commonmark.org).

> A quote stands apart from the text around it.

## Lists

1. First
2. Second
   - Inside the second

- [x] Done
- [ ] Still to do

## Table

| Item | Quantity | Price |
| :--- | :---: | ---: |
| Notebook | 2 | 7.50 |
| Pen | 10 | 1.20 |

## Code

```rust
/// The longest line of a text.
fn longest(text: &str) -> Option<&str> {
    text.lines().max_by_key(|line| line.len())
}
```

## Formula

The area of a circle is $A = \pi r^2$. A larger formula has its own block:

$$
\int_0^\infty e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}
$$

## Diagram

```mermaid
flowchart LR
    A[Write] --> B{Good?}
    B -->|Yes| C[Publish]
    B -->|No| A
```

## Notes

> [!NOTE]
> Useful to know.

> [!WARNING]
> Something to be careful with.
