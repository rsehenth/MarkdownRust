# Documento de demostración

Un ejemplo de cada cosa que muestra el editor. Todo aquí se puede editar.

## Texto

**Negrita**, *cursiva*, <u>subrayado</u>, ~~tachado~~, ==resaltado==, `código` y un [enlace](https://commonmark.org).

> Una cita se separa del texto que la rodea.

## Listas

1. Primero
2. Segundo
   - Dentro del segundo

- [x] Hecho
- [ ] Aún por hacer

## Tabla

| Artículo | Cantidad | Precio |
| :--- | :---: | ---: |
| Cuaderno | 2 | 7,50 |
| Bolígrafo | 10 | 1,20 |

## Código

```rust
/// La línea más larga de un texto.
fn longest(text: &str) -> Option<&str> {
    text.lines().max_by_key(|line| line.len())
}
```

## Fórmula

El área de un círculo es $A = \pi r^2$. Una fórmula mayor tiene su propio bloque:

$$
\int_0^\infty e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}
$$

## Diagrama

```mermaid
flowchart LR
    A[Escribir] --> B{¿Bien?}
    B -->|Sí| C[Publicar]
    B -->|No| A
```

## Avisos

> [!NOTE]
> Conviene saberlo.

> [!WARNING]
> Algo que pide cuidado.
