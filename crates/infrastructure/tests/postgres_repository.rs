//! PostgreSQL integration tests for the optional `postgres` adapter.
//!
//! These tests are ignored by default because they need a disposable database:
//!
//! ```bash
//! TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/clean_api_test \
//!   cargo test -p example-api-infrastructure --features postgres \
//!   --test postgres_repository -- --ignored
//! ```

#![cfg(feature = "postgres")]

use example_api_domain::{
    DescriptionChange, ListTodosQuery, RepositoryError, Todo, TodoChanges, TodoDescription, TodoId,
    TodoRepository, TodoTitle, WriteOutcome,
};
use example_api_infrastructure::PostgresTodoRepository;
use time::OffsetDateTime;
use uuid::Uuid;

fn at(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(seconds).expect("timestamp is in range")
}

fn title(text: &str) -> TodoTitle {
    TodoTitle::parse(text).expect("valid title")
}

fn description(text: &str) -> TodoDescription {
    TodoDescription::parse(text).expect("valid description")
}

fn database_url() -> String {
    std::env::var("TEST_DATABASE_URL")
        .expect("TEST_DATABASE_URL must be set to run the ignored PostgreSQL tests")
}

async fn repository() -> PostgresTodoRepository {
    let repository = PostgresTodoRepository::connect(&database_url())
        .await
        .expect("PostgreSQL should connect and migrate");
    sqlx::query("TRUNCATE todos")
        .execute(repository.pool())
        .await
        .expect("todos should truncate");
    repository
}

fn todo(text: &str, created_seconds: i64) -> Todo {
    Todo::new(
        title(text),
        Some(description("details")),
        at(created_seconds),
    )
}

#[tokio::test]
#[ignore = "requires TEST_DATABASE_URL pointing at a disposable PostgreSQL database"]
#[expect(
    clippy::too_many_lines,
    reason = "one serial scenario covers CRUD, versions, listing and corrupt rows without parallel database races"
)]
async fn postgres_repository_crud_and_version_conflicts() {
    let repository = repository().await;
    repository.ping().await.expect("ping succeeds");

    let created = todo("Buy milk", 1_700_000_000);
    repository.insert(&created).await.expect("insert succeeds");
    let loaded = repository
        .find_by_id(created.id())
        .await
        .expect("find succeeds")
        .expect("todo exists");
    assert_eq!(loaded, created, "insert must round-trip every field");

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
            .update(&first_writer, created.version())
            .await
            .expect("update returns an outcome"),
        WriteOutcome::Applied,
        "current expected version updates the row"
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
            .update(&stale_writer, created.version())
            .await
            .expect("update returns an outcome"),
        WriteOutcome::VersionConflict,
        "stale expected version must not overwrite"
    );
    let loaded = repository
        .find_by_id(created.id())
        .await
        .expect("find succeeds")
        .expect("todo exists");
    assert_eq!(loaded, first_writer, "first writer's state stays stored");

    let mut missing = todo("Missing", 1_700_000_000);
    let missing_version = missing.version();
    missing.apply_changes(TodoChanges::default(), at(1_700_000_300));
    assert_eq!(
        repository
            .update(&missing, missing_version)
            .await
            .expect("update returns an outcome"),
        WriteOutcome::NotFound,
        "updating an unknown todo reports NotFound"
    );

    assert_eq!(
        repository
            .delete(created.id(), created.version())
            .await
            .expect("delete returns an outcome"),
        WriteOutcome::VersionConflict,
        "stale expected version must not delete"
    );
    assert_eq!(
        repository
            .delete(created.id(), first_writer.version())
            .await
            .expect("delete returns an outcome"),
        WriteOutcome::Applied,
        "current expected version deletes"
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
            .delete(created.id(), first_writer.version())
            .await
            .expect("delete returns an outcome"),
        WriteOutcome::NotFound,
        "deleting an unknown todo reports NotFound"
    );

    sqlx::query("TRUNCATE todos")
        .execute(repository.pool())
        .await
        .expect("todos should truncate");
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

    let bad_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO todos (id, title, description, completed, version, created_at, updated_at) \
         VALUES ($1, '   ', NULL, FALSE, 1, NOW(), NOW())",
    )
    .bind(bad_id)
    .execute(repository.pool())
    .await
    .expect("corrupt row inserts");
    let error = repository
        .find_by_id(TodoId::from_uuid(bad_id))
        .await
        .expect_err("a corrupt row must surface as RepositoryError");
    assert!(
        matches!(error, RepositoryError::Unexpected(_)),
        "unexpected error: {error:?}"
    );
}
