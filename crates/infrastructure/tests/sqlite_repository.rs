//! Integration tests for the `SQLite` adapter against real migrations.

use example_api_domain::{
    DescriptionChange, ListTodosQuery, Todo, TodoChanges, TodoDescription, TodoId, TodoRepository,
    TodoTitle, WriteOutcome,
};
use example_api_infrastructure::SqliteTodoRepository;
use tempfile::TempDir;
use time::OffsetDateTime;

fn at(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(seconds).expect("timestamp is in range")
}

fn title(text: &str) -> TodoTitle {
    TodoTitle::parse(text).expect("valid title")
}

fn description(text: &str) -> TodoDescription {
    TodoDescription::parse(text).expect("valid description")
}

async fn repository() -> (SqliteTodoRepository, TempDir) {
    let dir = TempDir::new().expect("temp dir");
    let url = format!("sqlite://{}", dir.path().join("todos.db").display());
    let repository = SqliteTodoRepository::connect(&url)
        .await
        .expect("database should connect and migrate");
    (repository, dir)
}

fn todo(text: &str, created_seconds: i64) -> Todo {
    Todo::new(
        title(text),
        Some(description("details")),
        at(created_seconds),
    )
}

#[tokio::test]
async fn insert_then_find_roundtrips_every_field() {
    let (repository, _dir) = repository().await;
    let created = todo("Buy milk", 1_700_000_000);

    repository.insert(&created).await.expect("insert succeeds");
    let loaded = repository
        .find_by_id(created.id())
        .await
        .expect("find succeeds")
        .expect("todo exists");

    assert_eq!(loaded, created, "stored todo must equal the inserted todo");
}

#[tokio::test]
async fn find_missing_returns_none() {
    let (repository, _dir) = repository().await;
    let missing = repository
        .find_by_id(TodoId::new())
        .await
        .expect("find succeeds");
    assert!(missing.is_none(), "unknown id must return None");
}

#[tokio::test]
async fn update_persists_changes_and_reports_missing_rows() {
    let (repository, _dir) = repository().await;
    let mut created = todo("Original", 1_700_000_000);
    repository.insert(&created).await.expect("insert succeeds");

    let original_version = created.version();
    created.apply_changes(
        TodoChanges {
            title: Some(title("Renamed")),
            description: DescriptionChange::Clear,
            completed: Some(true),
        },
        at(1_700_000_500),
    );
    assert_eq!(
        repository
            .update(&created, original_version)
            .await
            .expect("update succeeds"),
        WriteOutcome::Applied,
        "updating an existing todo with its current version applies"
    );
    let loaded = repository
        .find_by_id(created.id())
        .await
        .expect("find succeeds")
        .expect("todo exists");
    assert_eq!(loaded, created, "update must be persisted");

    let mut missing = todo("Missing", 1_700_000_000);
    let missing_version = missing.version();
    missing.apply_changes(TodoChanges::default(), at(1_700_000_600));
    assert_eq!(
        repository
            .update(&missing, missing_version)
            .await
            .expect("update succeeds"),
        WriteOutcome::NotFound,
        "updating an unknown todo reports NotFound"
    );
}

#[tokio::test]
async fn delete_removes_row_and_reports_missing_rows() {
    let (repository, _dir) = repository().await;
    let created = todo("Temporary", 1_700_000_000);
    repository.insert(&created).await.expect("insert succeeds");

    assert_eq!(
        repository
            .delete(created.id(), created.version())
            .await
            .expect("delete succeeds"),
        WriteOutcome::Applied,
        "deleting an existing todo applies"
    );
    assert!(
        repository
            .find_by_id(created.id())
            .await
            .expect("find succeeds")
            .is_none(),
        "deleted todo must be gone"
    );
    assert_eq!(
        repository
            .delete(created.id(), created.version())
            .await
            .expect("delete succeeds"),
        WriteOutcome::NotFound,
        "deleting an unknown todo reports NotFound"
    );
}

#[tokio::test]
async fn list_orders_filters_paginates_and_counts() {
    let (repository, _dir) = repository().await;

    for index in 0..5_i64 {
        let mut item = todo(&format!("Task {index}"), 1_700_000_000 + index);
        if index % 2 == 0 {
            item.apply_changes(
                TodoChanges {
                    title: None,
                    description: DescriptionChange::Keep,
                    completed: Some(true),
                },
                at(1_700_000_100 + index),
            );
        }
        repository.insert(&item).await.expect("insert succeeds");
    }

    let all = repository
        .list(ListTodosQuery {
            limit: 10,
            offset: 0,
            completed: None,
        })
        .await
        .expect("list succeeds");
    assert_eq!(all.total, 5);
    let titles: Vec<&str> = all.items.iter().map(|t| t.title().as_str()).collect();
    assert_eq!(
        titles,
        vec!["Task 4", "Task 3", "Task 2", "Task 1", "Task 0"],
        "todos must be ordered newest first"
    );

    let completed = repository
        .list(ListTodosQuery {
            limit: 10,
            offset: 0,
            completed: Some(true),
        })
        .await
        .expect("list succeeds");
    assert_eq!(completed.total, 3);
    assert!(completed.items.iter().all(Todo::is_completed));

    let page = repository
        .list(ListTodosQuery {
            limit: 2,
            offset: 1,
            completed: None,
        })
        .await
        .expect("list succeeds");
    assert_eq!(page.total, 5, "total ignores pagination");
    let titles: Vec<&str> = page.items.iter().map(|t| t.title().as_str()).collect();
    assert_eq!(titles, vec!["Task 3", "Task 2"]);
}

#[tokio::test]
async fn ping_reports_health_and_closed_pool_fails() {
    let (repository, _dir) = repository().await;
    repository.ping().await.expect("open pool must be healthy");

    repository.pool().close().await;
    assert!(
        repository.ping().await.is_err(),
        "closed pool must fail the readiness check"
    );
}

#[tokio::test]
async fn file_databases_use_wal_and_normal_synchronous() {
    let (repository, _dir) = repository().await;

    let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(repository.pool())
        .await
        .expect("journal_mode pragma is readable");
    assert_eq!(
        journal_mode.to_ascii_lowercase(),
        "wal",
        "file-backed databases must use WAL journaling"
    );

    let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
        .fetch_one(repository.pool())
        .await
        .expect("synchronous pragma is readable");
    assert_eq!(synchronous, 1, "synchronous must be NORMAL (1) in WAL mode");
}

#[tokio::test]
async fn in_memory_database_roundtrips_todos() {
    let repository = SqliteTodoRepository::connect("sqlite::memory:")
        .await
        .expect("in-memory database should connect and migrate");
    let created = todo("In memory", 1_700_000_000);

    repository.insert(&created).await.expect("insert succeeds");
    let loaded = repository
        .find_by_id(created.id())
        .await
        .expect("find succeeds")
        .expect("todo exists");

    assert_eq!(loaded, created, "in-memory database must round-trip todos");
}

#[tokio::test]
async fn stale_versions_are_rejected_without_overwriting() {
    let (repository, _dir) = repository().await;
    let created = todo("Original", 1_700_000_000);
    repository.insert(&created).await.expect("insert succeeds");
    let original_version = created.version();

    let mut first_writer = created.clone();
    first_writer.apply_changes(
        TodoChanges {
            title: Some(title("First writer")),
            description: DescriptionChange::Keep,
            completed: Some(true),
        },
        at(1_700_000_100),
    );
    assert_eq!(
        repository
            .update(&first_writer, original_version)
            .await
            .expect("first update succeeds"),
        WriteOutcome::Applied
    );

    let mut stale_writer = created.clone();
    stale_writer.apply_changes(
        TodoChanges {
            title: Some(title("Stale writer")),
            description: DescriptionChange::Keep,
            completed: Some(false),
        },
        at(1_700_000_200),
    );
    assert_eq!(
        repository
            .update(&stale_writer, original_version)
            .await
            .expect("stale update returns an outcome"),
        WriteOutcome::VersionConflict,
        "a stale expected version must not overwrite the row"
    );
    let loaded = repository
        .find_by_id(created.id())
        .await
        .expect("find succeeds")
        .expect("todo exists");
    assert_eq!(
        loaded, first_writer,
        "the first writer's state must remain stored"
    );

    assert_eq!(
        repository
            .delete(created.id(), original_version)
            .await
            .expect("stale delete returns an outcome"),
        WriteOutcome::VersionConflict,
        "a stale expected version must not delete the row"
    );
    assert!(
        repository
            .find_by_id(created.id())
            .await
            .expect("find succeeds")
            .is_some(),
        "the row must survive a rejected delete"
    );
    assert_eq!(
        repository
            .delete(created.id(), first_writer.version())
            .await
            .expect("current delete succeeds"),
        WriteOutcome::Applied
    );
}
