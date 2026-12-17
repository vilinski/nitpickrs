```toml
key = "logic-diagram-part-notes"
kind = "logic"
state = "active"
version = "v-5ebcf2c96376639c"
seq = 2
author = "worker:fix"
human = false
adr = false
title = "Notes on diagram parts: the dot, hover and the open card"
short = "The page finds a node or edge with closest('[data-at]') and colors g.node / g.edge by class"
at = 2026-12-17T08:49:05Z
```

The page script finds a diagram part with closest('[data-at]'), puts the classes hov and card-here on all parts with the same address (twins), and CSS colors the shape children of g.node and the edgePath of g.edge. It does not use the class node-hit. Since mermaid#06 the renderer wraps the shape and the label of each node in <g class="node" data-at data-q>, and the diagram block has data-q with the start of its source; the live tests in tests/live/review_diagram.rs depend on both. The dot sits on the top right corner of the getBBox of the node, or at the middle of the edgePath. In the HTML attribute data-at, the edge arrow -> is escaped as -&gt;. The fake DOM of tests/review_harness.js maps the attribute class to className, as a browser does. The scenario mode diagramNotes uses tests/fixtures/live-diagram-notes.md; the mode diagram and live-diagram.md belong to the hit test of mermaid#06.
