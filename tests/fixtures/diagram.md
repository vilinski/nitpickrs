# Diagrams

The 3 diagram types that nitpickrs renders.

## Design

```mermaid
flowchart LR
    API[API server] --> Cache[(Cache)]
    API --> DB[Database]
    API --> Cache
    Cache -->|miss| DB
```

## Review flow

```mermaid
sequenceDiagram
    participant Agent
    participant Nitpick as nitpickrs
    Agent->>Nitpick: review plan.md
    Nitpick-->>Agent: notes line
    Agent->>Nitpick: review again
```

## States

```mermaid
stateDiagram-v2
    [*] --> Waiting
    Waiting --> Open: page shown
    Open --> [*]
```
