```mermaid
gantt
    title Release schedule
    dateFormat YYYY-MM-DD
    section Design
    Plan :done, plan, 2026-12-01, 3d
    Review :active, after plan, 1d
    section Build
    Implementation :crit, code, 2026-12-05, 8d
    Ship :milestone, after code, 0d
```
