# Plan

## Flow

```mermaid
flowchart LR
  A{Decide} --> B((Round))
```

## Schedule

```mermaid
timeline
    title Road to 0.3.0
    section Design
        Week 1 : Collect feedback : Choose scope
        Week 2 : Review plan
    section Build
        Week 3 : Add diagrams
        Week 4 : Test notes
    section Release
        Week 5 : Check themes
        Week 6 : Ship 0.3.0
```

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
