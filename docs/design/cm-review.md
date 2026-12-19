# Checks for the December CM requests

## Countdown and draft recovery

The page keeps the clock.
The program waits for the page to send an answer or a timeout, so a pause needs no message to the program.
At timeout, a draft starts `agtermctl ask open` or `ngtermctl ask open`.
If the user chooses Yes, the program puts the draft and the saved notes in the escaped `data-kept` attribute of the new page.
Cancel restores the original note or drops a new draft.
Only the final answer goes to stdout.

The captures show the pause at 2:00 and the restart at 2:02.
The owner can compare the appearance with prototype B.

| State | Light | Dark |
|---|---|---|
| Pause | ![Paused clock](timer/pause-light.png) | ![Paused clock](timer/pause-dark.png) |
| Restart | ![Restart after typing](timer/restart-light.png) | ![Restart after typing](timer/restart-dark.png) |

## Task lists

The picture test supplies the page.
Each capture shows the empty and checked states.

![Light task list](taskbox/tasks-light.png)
![Dark task list](taskbox/tasks-dark.png)

## Timeline and Gantt

The sample layout keeps the task order and puts the labels to the left of the bars.
The renderer uses the source index to match each bar with its label even if the order changes.
The dot marks Week 1.
All text boxes fit inside the SVG in both themes.

![Light schedules](schedule/schedule-light.png)
![Dark schedules](schedule/schedule-dark.png)

## Plan check notes

- The eight schedule tests fit in the diagram test file and run with the filters from CM.
- The tests for file writes moved to `tests/diagram/files.rs` to keep each file under 500 lines.
- The macOS test below checks clicks, quotes and dots on a period and a task in agterm.

## Mac lid and live tests

The lid parser returned `Lid::Open` for this Mac.
The closed case uses sample input and a fake terminal command.

```text
      "AppleClamshellCausesSleep" = No
      "AppleClamshellState" = No
```

Formatting, Clippy with warnings as errors and the locked test suite passed.
The following log shows the live tests with an open lid.

```text
running 27 tests
test ask_escape_dismisses_the_page ... ok
test ask_panel_fits_and_send_answers ... ok
test review::review_fits_and_collects_a_click_and_a_selection ... ok
test ask_panel_fits_with_a_second_page_of_the_same_title ... ok
test review::review_keeps_the_bottom_bar_visible_in_a_long_document ... ok
test review::review_shows_the_count_the_time_the_section_button_and_the_line ... ok
test ask_times_out_and_closes_the_page ... ok
test review_diagram::a_click_on_each_schedule_adds_a_dot_and_sends_the_quote ... ok
test review_diagram::review_diagram_node_colors_match_the_design ... ok
test review_diagram::review_diagram_notes_on_nodes_and_edges_have_the_label_as_quote_and_a_dot ... ok
test review::review_escape_closes_the_card_then_asks_then_dismisses ... ok
test review_diagram::review_diagram_whole_diagram_quotes_the_start_of_the_source ... ok
test review_notes::review_blocks_have_a_card_a_marker_and_a_removable_note ... ok
test review_notes::review_edits_a_queued_note_once_and_keeps_its_place ... ok
test review_notes::review_picks_a_diagram_node_only_on_its_shape ... ok
test status_is_blocked_while_a_page_is_open_and_restored_after_it ... ok
test theme::ask_theme_menu_changes_the_colors_without_a_reload ... ok
test review::review_ends_after_the_idle_time_with_and_without_notes ... ok
test timer::zero_timeout_returns_immediately ... ok
test review::review_shows_earlier_notes_and_sends_only_new_ones ... ok
test theme::review_theme_menu_changes_the_colors_and_the_diagram_without_a_reload ... ok
test timer::time_up_with_text_asks_again_in_the_terminal ... ok
test review::review_stays_open_while_typing_and_ends_after_the_idle_time ... ok
test timer::review_pauses_and_continues_on_a_click_on_the_time ... ok
test timer::ask_pauses_and_continues_on_a_click_on_the_time ... ok
test timer::the_pictures_of_pause_and_restart_in_both_themes ... ok
test review::review_sends_the_started_note_at_the_deadline ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 35.60s

```
