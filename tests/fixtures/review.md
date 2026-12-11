---
title: Plan
owner: team
---

Intro before the first heading.

# Plan

Overview of the plan, with `inline code`, **strong** and *emphasis*.

## Rollout

First step: switch DNS.
Second line of the same paragraph.

- Prepare
  - Check the TTL
  - Lower the TTL

    ```sh
    dig example.com
    ```
- Switch
- [ ] open task
- [x] done task

1. First
2. Second

| Name | Count | Note |
|:-----|:-----:|-----:|
| a    | 1     | x    |
| b    | 2     | y    |

> Quoted text
>
> - item in a quote
> - second item

```mermaid
graph TD
  A --> B
```

    indented code

<div>raw block</div>

## Rollout

Same heading again.

## Rollout

Third time.

## Rollout#2

Literal number in the text.

## Rollout

Fourth time.

## Ревью плана

Это очень длинный абзац на русском языке, который нужно обрезать ровно на восьмидесяти символах, а не байтах.

### Safety

Plain [link](https://example.com/a?b=1&c=2) and [bad](javascript:alert(1)).
