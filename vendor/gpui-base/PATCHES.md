# 这个副本改了什么

对应上游 `gpui-base` 1.2.0。

上游 `gpui-base` 把几个编辑动作的方法写成了 `pub(super) fn`，既没挂到元素的动作链上，
外面也调不到：`MoveLineUp` `MoveLineDown` `CopyLineUp` `CopyLineDown` `DeleteLine`
`ToggleComments` `SelectNextOccurrence` `SelectAllOccurrences`。cowcode 的代码页要把这些
挂成 `on_action`，只能把副本里的可见性放开。

一共 8 处，全部是 `pub(super) fn` → `pub fn`，其余一行未改：

| 文件 | 方法 |
|---|---|
| `src/input/editor/line_commands.rs` | `on_action_move_line_up` `on_action_move_line_down` `on_action_copy_line_up` `on_action_copy_line_down` `on_action_delete_line` |
| `src/input/editor/comment.rs` | `on_action_toggle_comments` |
| `src/input/editor/occurrences.rs` | `on_action_select_next_occurrence` `on_action_select_all_occurrences` |

# 上游升版怎么重放

1. 按新版本号重新 `cargo vendor` 或从 registry 复制一份到 `vendor/gpui-base`；
2. 在对应文件里把这 8 个方法按上表改回 `pub fn`；
3. `cargo build` 若报 `private method` 才算改漏，逐个补；
4. 更新本文件第一行的上游版本号（行号会随上游换行漂移，方法名才是锚）。
