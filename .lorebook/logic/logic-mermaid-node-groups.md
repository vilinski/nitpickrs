```toml
key = "logic-mermaid-node-groups"
kind = "logic"
state = "active"
version = "v-d8672a68093803bf"
seq = 2
author = "worker:work"
human = false
adr = false
title = "Mermaid node groups come from node boxes in draw order"
short = "The renderer writes no node id; the cleaner groups the last top-level elements by box containment"
at = 2026-12-16T21:15:52Z
```

mermaid-rs-renderer 0.3.1 writes no id on a node. It draws all nodes last: layout.nodes in BTreeMap order (skipping hidden nodes and subgraph anchors), then the sequence footboxes. src/diagram/shape.rs walks the top-level SVG elements backward and gives each element to the current or the next node whose box contains it (1px tolerance). An element with a transform or a data-edge-id, or one outside both boxes, ends the walk. This replaced the node-hit rectangle, so a click outside the shape picks the whole diagram. A renderer update that changes the draw order breaks this; tests in src/diagram.rs check a diamond, a circle, a state diagram and sequence participants.
