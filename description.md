Ошибка вместо пропавшего варианта при незакрытой диаграмме в контексте

Failure: a code fence in the context of an `ask` file has no closing line, and a later option has its own `mermaid` fence. The closing line of the option diagram then closes the context fence. The options between them become context text, and the program gives no error. The human sees a question with a missing option.

Example file:

````
---
ask: x
---
```mermaid
a-->b

- A
  ```mermaid
  c-->d
  ```
- B
````

Now only B is an option. Wanted: an error at line 4, `the code fence is not closed`.

Places:
- `src/question.rs:199`, `context_lines`: it reports an open fence only when no option follows it (`count == body.len()`).
- `src/question/option.rs:100`, `parse_diagram`: it already refuses this mistake below an option. Use the same message.

Suggested fix: in `context_lines`, look at each fence that starts before the found end of the context. If a line inside it, after its first line, opens a `mermaid` fence with the same mark and at least the same length as the outer fence, return the error with the line number of the outer opening line. Use `fence::opening` and `is_mermaid`. Do this check before the check for a fence that is open to the end of the text. Do not check the fences after the end of the context: they belong to the options or to the next question.

Criteria:
1. The example gives the error `the code fence is not closed` at line 4.
2. The same holds when the open context fence is not `mermaid`, for example `sh`.
3. The same holds when no option follows the diagram of A (the example without `- B`).
4. A correct context stays valid: a closed `mermaid` fence before an option with a diagram, and a longer fence (4 backticks) or a `~~~` fence that shows a `mermaid` example with 3 backticks.
5. The exit codes, the field names of the output JSON and the look of the page do not change.

Test: add unit tests for criteria 1 to 4 in `src/question/tests.rs`, beside `error_open_diagram_before_another_diagram`. Narrow test: `cargo test --locked question::tests`. The file limit is 500 lines for each Rust file.

A Finding of the review after main of askrich#02.

Severity: low
Place: src/question.rs:222

A mermaid fence in the context has no closing line, and a later option has its own mermaid fence. The closing line of the option diagram then closes the context fence. The options between them become context, and the program gives no error. I ran a file with the options A and B, where A has a diagram: the parser accepts it, and by the code only B stays an option. context_lines reports an open fence only when no option follows it. parse_diagram in src/question/option.rs already refuses this mistake below an option. The input is a malformed file that I made up.