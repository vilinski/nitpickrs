# Hostile diagrams

Each diagram tries to put active content or an external resource into the page.

## Flow

```mermaid
%%{init: {"theme": "base", "themeCSS": ".node rect { fill: url(https://evil.example/a.png); }", "fontFamily": "x; background: url(https://evil.example/font)", "themeVariables": {"fontFamily": "url(https://evil.example/v)"}, "flowchart": {"htmlLabels": true}}}%%
flowchart TD
    A["<script>alert(1)</script>"] --> B["<img src=x onerror=alert(2)>"]
    B -->|"<b onmouseover=alert(3)>hover</b>"| C[Safe & sound]
    C --> D["<a href='javascript:alert(4)'>link</a>"]
    click A "javascript:alert(5)"
    click B "https://evil.example/b" _blank
    style A fill:url(https://evil.example/s),stroke:#f00
    classDef bad fill:url(https://evil.example/c)
    class B bad
    linkStyle 0 stroke:url(https://evil.example/l)
```

## Talk

```mermaid
%%{init: {"themeCSS": "@import url(https://evil.example/i.css);", "sequence": {"htmlLabels": true}}}%%
sequenceDiagram
    participant X as <script>alert(7)</script>
    participant Y as <img src=x onerror=alert(8)>
    X->>Y: <svg onload=alert(9)>
    Y-->>X: </text><script>alert(10)</script>
```

## Life

```mermaid
stateDiagram-v2
    [*] --> S1: <style>body{background:url(https://evil.example/st)}</style>
    S1 --> S2: <foreignObject><div onclick=alert(11)>x</div></foreignObject>
    S2 --> [*]
```

## Colors

Each style of the first row fails the color check. The second row holds valid author colors.

```mermaid
flowchart LR
    U[Url] --> R[Semicolon] --> Q[Quote] --> V[Variable] --> J[Script] --> W[Word] --> L[Long]
    H[Hex] --> G[Rgb] --> S[Hsl] --> N[Name]
    style U fill:url(http://x/y)
    style R fill:red;x
    style Q fill:"><script>
    style V fill:var(--dg-ln)
    style J fill:javascript:x
    style W fill:notacolor
    style L fill:rgb(1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 )
    style H fill:#12ab34
    style G fill:rgb(10, 20, 30)
    style S fill:hsl(200, 50%, 40%)
    style N fill:teal
```

```mermaid
%%{init: {"themeCSS":"a{fill:url(https://evil.example/x)}"}}%%
timeline
    Now : <script>alert(13)</script> : <a href='bad'>link</a> : <img onerror='bad'> : A long label that must stay inside the card even when the text contains many words
```

```mermaid
%%{init: {"themeCSS":"a{fill:url(https://evil.example/x)}"}}%%
gantt
    <script>alert(14)</script> :safe, 2026-01-01, 2d
    <style>body{display:none}</style> :after safe, 1d
```
