# Diagrams of the Request diagramcolor#01

The Request had pictures only. These sources draw the same diagrams.

## Flowchart

```mermaid
flowchart LR
    User([User]) --> API[API server]
    API --> Cached{Cached?}
    Cached -->|yes| Cache[(Cache)]
    Cached -->|no| DB[(Database)]
    DB --> Worker[Worker]
    Worker --> Cache
```

## State

```mermaid
stateDiagram-v2
    [*] --> Waiting
    Waiting --> Open: page shown
    Open --> Timeout: no action
    Open --> Reviewed: notes sent
    Reviewed --> [*]
```

## Sequence

```mermaid
sequenceDiagram
    participant Agent
    participant CLI as nitpickrs
    participant Term as Terminal
    participant Page
    participant Human
    Agent->>CLI: review plan.md
    CLI->>Term: open overlay
    Term->>Page: show page
    Human->>Page: write notes
    Page-->>CLI: notes
    CLI-->>Agent: 1 line of JSON
```
