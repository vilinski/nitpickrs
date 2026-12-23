---
ask: How does the user move between the pages of the settings?
---
The settings have **4 pages** today, and 2 more come with the next release.
The [guideline](https://example.com/navigation) allows both forms.

| Page | Opened each week |
|---|---:|
| General | 1200 |
| Colors | 310 |

```toml
[settings]
pages = ["general", "colors", "keys", "account"]
```

```mermaid
flowchart LR
  Menu[Menu] --> Settings[Settings]
  Settings -->|remembers| Page[Last page]
```

- *Sidebar | the list stays visible
  + room for more pages
  - takes 120 points of width
  ![The settings with a sidebar on the left](pictures/sidebar.png)
- Tabs | one line above the page
  + the full width stays free
  - 6 names do not fit in a small window
  ![The settings with tabs](pictures/tabs.jpg)
  ![The settings with a search field](pictures/search.webp)
---
ask: When does a change of a setting become active?
multi: true
---
A change can fail, for example when 2 windows write the same key.

- *At once | no button
  + the user sees the effect directly
  ```mermaid
  flowchart LR
    Change[Change] --> Save[Save] --> Active[Active]
  ```
- After Apply | a button in each page
  + several changes together
  - the user can forget the button
  ```mermaid
  flowchart LR
    Change[Change] --> Wait[Wait]
    Wait -->|Apply| Active[Active]
  ```
- *Undo for 10 seconds
