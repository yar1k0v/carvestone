//! Tasks: moving a task through its statuses, ticking its criteria and finding the next ready task.

use carvestone_engine::edit::Edit;

use crate::support::Store;

const TASK: &str = "---\ntype: task\ntitle: Ship\nstatus: todo\npriority: high\n---\n\n## Description\n\nText.\n\n## Acceptance criteria\n\n- [ ] one\n- [ ] two\n\n## Outcome\n\nIt works.\n";

fn task(status: &str, priority: &str, depends_on: &str) -> String {
    format!("---\ntype: task\ntitle: T\nstatus: {status}\npriority: {priority}\ndepends_on: [{depends_on}]\n---\n")
}

#[test]
fn a_task_moves_from_todo_to_done_and_back() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", TASK);
    let repo = store.repo();

    for status in ["in-progress", "review", "done"] {
        repo.move_task("CS-1", status, true, false).unwrap();
        let text = store.read("stone/tasks/CS-1.md");
        assert!(text.contains(&format!("\nstatus: {status}\n")), "{text}");
    }
    assert!(store.read("stone/tasks/CS-1.md").contains("\nclosed: "));

    repo.move_task("CS-1", "in-progress", true, false).unwrap();
    assert!(store.read("stone/tasks/CS-1.md").contains("\nstatus: in-progress\n"));
}

#[test]
fn ticking_a_criterion_changes_only_that_box() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", TASK);
    let repo = store.repo();

    let tick = Edit {
        check_ac: vec![2],
        ..Edit::default()
    };
    repo.edit("CS-1", &tick, false).unwrap();
    let text = store.read("stone/tasks/CS-1.md");
    assert!(text.contains("- [ ] one") && text.contains("- [x] two"), "{text}");

    // A box that does not exist is refused and the file stays.
    store.write("stone/tasks/CS-3.md", TASK);
    let missing = Edit {
        check_ac: vec![1, 3],
        ..Edit::default()
    };
    assert!(repo.edit("CS-3", &missing, false).is_err());
    assert_eq!(store.read("stone/tasks/CS-3.md"), TASK);
}

#[test]
fn next_lists_a_task_only_when_its_dependencies_are_done() {
    let store = Store::new();
    store.write("stone/tasks/CS-1.md", &TASK.replace("priority: high", "priority: low"));
    store.write("stone/tasks/CS-2.md", &task("todo", "high", "CS-1"));
    store.write("stone/tasks/CS-3.md", &task("todo", "medium", "CS-4"));
    store.write("stone/tasks/CS-4.md", &task("done", "low", ""));
    store.write("stone/tasks/CS-5.md", &task("in-progress", "high", ""));
    store.write("stone/tasks/CS-6.md", &task("todo", "high", "CS-99"));
    store.write("stone/tasks/CS-7.md", &task("todo", "high", "CS-8"));
    store.write("stone/tasks/CS-8.md", &task("review", "low", ""));
    let repo = store.repo();

    // The ready ids, sorted: the order among them is a ranking choice, not the rule.
    let ids = |limit| -> Vec<String> {
        let mut ids: Vec<String> = repo
            .next(limit)
            .unwrap()
            .into_iter()
            .map(|row| row.short.unwrap())
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(5), ["CS-1", "CS-3"]);
    assert_eq!(ids(1).len(), 1);

    repo.move_task("CS-1", "done", true, false).unwrap();
    assert_eq!(ids(5), ["CS-2", "CS-3"]);
}

#[test]
fn an_owner_check_criterion_needs_no_command_but_a_plain_one_does() {
    let store = Store::new();
    store.write(
        "stone/tasks/CS-1.md",
        "---\ntype: task\ntitle: T\nstatus: todo\n---\n\n## Description\n\nText.\n\n## Acceptance criteria\n\n- [ ] Owner check: open the page and see the list\n- [ ] the page loads\n",
    );
    let gaps = store.repo().task_check("CS-1").unwrap().gaps;
    assert!(!gaps.iter().any(|g| g.starts_with("criterion 1 ")), "{gaps:?}");
    assert!(
        gaps.iter().any(|g| g.starts_with("criterion 2 carries no command")),
        "{gaps:?}"
    );
}
