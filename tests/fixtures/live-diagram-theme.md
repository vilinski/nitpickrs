# Plan

## Flow

```mermaid
flowchart TD
    Draft[Write plan] --> Review[Review plan]
    Review -->|notes| Fix[Fix plan]
    Fix --> Review
    Fix --> Store[(Notes store)]
    Store --> Owner[Owner]:::hot
    classDef hot fill:#ffd166,stroke:#b5651d,color:#1d1d1f
```

The agent writes the plan, and a person reviews it.
The store keeps the notes, and the owner reads them.
