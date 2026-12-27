# Stage 4 Showcase

Safe HTML: Press <kbd>Ctrl+Shift+P</kbd> for palette, H<sub>2</sub>O, E = mc<sup>2</sup>, <b>bold</b>, <i>italic</i>, <mark>mark</mark>, and <del>old</del>.

Inline sup/sub: x^2^ + y~0~

| Feature | Details |
| --- | --- |
| Table break | Line 1<br/>Line 2 |
| Status | **Active** |

- [x] Done task
- [ ] Open task

## Flowchart (flowchart.js)

```flow
st=>start: Start
op=>operation: Process
cond=>condition: Valid?
e=>end: Done
st->op->cond
cond(yes)->e
cond(no)->op
```

## Sequence (js-sequence)

```sequence
Title: Sync Flow
Client->Server: GET /doc
Note right of Server: Validate
Server-->>Client: 200 OK
```

## Chart (Vega-Lite)

```vega-lite
{"title":"Quarterly Build Speed (ms)","width":500,"height":240,"data":{"values":[{"q":"Stage 1","ms":783},{"q":"Stage 2","ms":764},{"q":"Stage 3","ms":722},{"q":"Stage 4","ms":695}]},"mark":"bar","encoding":{"x":{"field":"q"},"y":{"field":"ms"}}}
```
