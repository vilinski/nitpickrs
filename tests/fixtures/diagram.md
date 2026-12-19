# Diagrams

Examples of flowchart, sequence and state diagrams.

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
