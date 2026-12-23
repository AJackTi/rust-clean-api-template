//! Todo use cases.
//!
//! [`TodoService`] implements the CRUD operations of the application by
//! coordinating the [`TodoRepository`] and [`Clock`] ports. It contains no
//! transport or persistence details.

use std::sync::Arc;

use example_api_domain::{
    Clock, DescriptionChange, DomainError, ListTodosQuery, RepositoryError, Todo, TodoChanges,
    TodoDescription, TodoId, TodoRepository, TodoTitle, WriteOutcome,
};

use crate::error::ApplicationError;

/// Default page size used when a list request omits `limit`.
pub const DEFAULT_LIMIT: u32 = 20;
/// Maximum page size accepted by list requests; larger values are clamped.
pub const MAX_LIMIT: u32 = 100;

/// Input for creating a todo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateTodo {
    /// Raw title; validated and trimmed by the domain.
    pub title: String,
    /// Optional raw description; blank strings are treated as absent.
    pub description: Option<String>,
}

/// Input for partially updating a todo.
///
/// `None` leaves a field unchanged. For `description`, `Some("")` (or a
/// whitespace-only string) clears the description, while `Some(text)` replaces
/// it with a validated value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateTodo {
    /// New raw title, when the update changes it.
    pub title: Option<String>,
    /// New raw description, when the update changes it.
    pub description: Option<String>,
    /// New completion flag, when the update changes it.
    pub completed: Option<bool>,
}

/// Input for listing todos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListTodos {
    /// Requested page size; defaults to [`DEFAULT_LIMIT`] and is clamped to
    /// `1..=MAX_LIMIT`.
    pub limit: Option<u32>,
    /// Number of items to skip; defaults to zero.
    pub offset: Option<u32>,
    /// Optional completion filter.
    pub completed: Option<bool>,
}

/// A page of todos with the pagination values that were actually applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoPageResult {
    /// Items in this page.
    pub items: Vec<Todo>,
    /// Total number of todos matching the filter.
    pub total: u64,
    /// Effective page size after applying defaults and clamping.
    pub limit: u32,
    /// Effective offset.
    pub offset: u32,
}

/// CRUD use cases for the `Todo` aggregate.
///
/// Cloneable and cheap to share: it holds only `Arc` handles to the ports.
#[derive(Clone)]
pub struct TodoService {
    repository: Arc<dyn TodoRepository>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for TodoService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TodoService")
            .field("repository", &"Arc<dyn TodoRepository>")
            .field("clock", &"Arc<dyn Clock>")
            .finish()
    }
}

impl TodoService {
    /// Creates a service from its outbound ports.
    #[must_use]
    pub fn new(repository: Arc<dyn TodoRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repository, clock }
    }

    /// Creates a new todo.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::Validation`] for an invalid title or
    /// description, or [`ApplicationError::Repository`] when persistence fails.
    pub async fn create(&self, input: CreateTodo) -> Result<Todo, ApplicationError> {
        let title = TodoTitle::parse(&input.title)?;
        let description = parse_optional_description(input.description.as_deref())?;
        let todo = Todo::new(title, description, self.clock.now());
        self.repository.insert(&todo).await?;
        Ok(todo)
    }

    /// Returns a single todo by id.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::NotFound`] when the todo does not exist, or
    /// [`ApplicationError::Repository`] when persistence fails.
    pub async fn get(&self, id: TodoId) -> Result<Todo, ApplicationError> {
        self.repository
            .find_by_id(id)
            .await?
            .ok_or(ApplicationError::NotFound)
    }

    /// Lists todos using the requested pagination and completion filter.
    ///
    /// A `limit` of zero becomes `1`; values above [`MAX_LIMIT`] are clamped.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::Repository`] when persistence fails.
    pub async fn list(&self, input: ListTodos) -> Result<TodoPageResult, ApplicationError> {
        let limit = input.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let offset = input.offset.unwrap_or(0);
        let page = self
            .repository
            .list(ListTodosQuery {
                limit,
                offset,
                completed: input.completed,
            })
            .await?;
        Ok(TodoPageResult {
            items: page.items,
            total: page.total,
            limit,
            offset,
        })
    }

    /// Applies a partial update to an existing todo.
    ///
    /// All supplied fields are validated before the todo is loaded, so an
    /// invalid payload fails fast without touching the repository.
    ///
    /// `expected_version` is the version the client based the update on
    /// (`If-Match`). `None` accepts any current version (`If-Match: *`) but still
    /// writes against the loaded version, so a concurrent change surfaces as
    /// [`ApplicationError::VersionConflict`].
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::Validation`] for invalid input,
    /// [`ApplicationError::NotFound`] when the todo does not exist,
    /// [`ApplicationError::VersionConflict`] when the version no longer matches,
    /// or [`ApplicationError::Repository`] when persistence fails.
    pub async fn update(
        &self,
        id: TodoId,
        input: UpdateTodo,
        expected_version: Option<u64>,
    ) -> Result<Todo, ApplicationError> {
        let changes = Self::validate_changes(&input)?;
        let mut todo = self
            .repository
            .find_by_id(id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        if expected_version.is_some_and(|expected| expected != todo.version()) {
            return Err(ApplicationError::VersionConflict);
        }
        let base_version = todo.version();
        todo.apply_changes(changes, self.clock.now());
        match self.repository.update(&todo, base_version).await? {
            WriteOutcome::Applied => Ok(todo),
            WriteOutcome::NotFound => Err(ApplicationError::NotFound),
            WriteOutcome::VersionConflict => Err(ApplicationError::VersionConflict),
            other => Err(ApplicationError::Repository(RepositoryError::Unexpected(
                format!("unsupported write outcome: {other:?}"),
            ))),
        }
    }

    /// Deletes a todo by id.
    ///
    /// `expected_version` has the same semantics as in [`Self::update`].
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::NotFound`] when the todo does not exist,
    /// [`ApplicationError::VersionConflict`] when the version no longer matches,
    /// or [`ApplicationError::Repository`] when persistence fails.
    pub async fn delete(
        &self,
        id: TodoId,
        expected_version: Option<u64>,
    ) -> Result<(), ApplicationError> {
        let todo = self
            .repository
            .find_by_id(id)
            .await?
            .ok_or(ApplicationError::NotFound)?;
        if expected_version.is_some_and(|expected| expected != todo.version()) {
            return Err(ApplicationError::VersionConflict);
        }
        match self.repository.delete(id, todo.version()).await? {
            WriteOutcome::Applied => Ok(()),
            WriteOutcome::NotFound => Err(ApplicationError::NotFound),
            WriteOutcome::VersionConflict => Err(ApplicationError::VersionConflict),
            other => Err(ApplicationError::Repository(RepositoryError::Unexpected(
                format!("unsupported write outcome: {other:?}"),
            ))),
        }
    }

    /// Checks that the persistence port is reachable.
    ///
    /// # Errors
    ///
    /// Returns [`ApplicationError::Repository`] when the datastore cannot be
    /// reached.
    pub async fn check_readiness(&self) -> Result<(), ApplicationError> {
        self.repository.ping().await.map_err(ApplicationError::from)
    }

    fn validate_changes(input: &UpdateTodo) -> Result<TodoChanges, DomainError> {
        let title = input.title.as_deref().map(TodoTitle::parse).transpose()?;
        let description = match input.description.as_deref() {
            None => DescriptionChange::Keep,
            Some(raw) if raw.trim().is_empty() => DescriptionChange::Clear,
            Some(raw) => DescriptionChange::Set(TodoDescription::parse(raw)?),
        };
        Ok(TodoChanges {
            title,
            description,
            completed: input.completed,
        })
    }
}

fn parse_optional_description(raw: Option<&str>) -> Result<Option<TodoDescription>, DomainError> {
    match raw {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(None),
        Some(text) => TodoDescription::parse(text).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

    use async_trait::async_trait;
    use example_api_domain::{RepositoryError, TodoPage};
    use time::OffsetDateTime;

    use super::*;

    #[derive(Default)]
    struct FakeTodoRepository {
        todos: Mutex<BTreeMap<TodoId, Todo>>,
        fail: AtomicBool,
        force_update_conflict: AtomicBool,
        force_delete_conflict: AtomicBool,
    }

    impl FakeTodoRepository {
        fn with_todos(todos: impl IntoIterator<Item = Todo>) -> Self {
            Self {
                todos: Mutex::new(todos.into_iter().map(|t| (t.id(), t)).collect()),
                fail: AtomicBool::new(false),
                force_update_conflict: AtomicBool::new(false),
                force_delete_conflict: AtomicBool::new(false),
            }
        }

        fn fail(&self) {
            self.fail.store(true, Ordering::SeqCst);
        }

        fn force_update_conflict(&self) {
            self.force_update_conflict.store(true, Ordering::SeqCst);
        }

        fn force_delete_conflict(&self) {
            self.force_delete_conflict.store(true, Ordering::SeqCst);
        }

        fn check_failure(&self) -> Result<(), RepositoryError> {
            if self.fail.load(Ordering::SeqCst) {
                Err(RepositoryError::Unexpected("simulated failure".to_owned()))
            } else {
                Ok(())
            }
        }
    }

    #[async_trait]
    impl TodoRepository for FakeTodoRepository {
        async fn insert(&self, todo: &Todo) -> Result<(), RepositoryError> {
            self.check_failure()?;
            let mut todos = self.todos.lock().expect("fake lock poisoned");
            todos.insert(todo.id(), todo.clone());
            Ok(())
        }

        async fn find_by_id(&self, id: TodoId) -> Result<Option<Todo>, RepositoryError> {
            self.check_failure()?;
            let todos = self.todos.lock().expect("fake lock poisoned");
            Ok(todos.get(&id).cloned())
        }

        async fn list(&self, query: ListTodosQuery) -> Result<TodoPage, RepositoryError> {
            self.check_failure()?;
            let todos = self.todos.lock().expect("fake lock poisoned");
            let mut matching: Vec<Todo> = todos
                .values()
                .filter(|todo| query.completed.is_none_or(|c| todo.is_completed() == c))
                .cloned()
                .collect();
            matching.sort_by(|a, b| {
                b.created_at()
                    .cmp(&a.created_at())
                    .then_with(|| a.id().cmp(&b.id()))
            });
            let total = u64::try_from(matching.len()).unwrap_or_default();
            let items = matching
                .into_iter()
                .skip(usize::try_from(query.offset).unwrap_or(0))
                .take(usize::try_from(query.limit).unwrap_or(0))
                .collect();
            Ok(TodoPage { items, total })
        }

        async fn update(
            &self,
            todo: &Todo,
            expected_version: u64,
        ) -> Result<WriteOutcome, RepositoryError> {
            self.check_failure()?;
            if self.force_update_conflict.load(Ordering::SeqCst) {
                return Ok(WriteOutcome::VersionConflict);
            }
            let mut todos = self.todos.lock().expect("fake lock poisoned");
            match todos.get(&todo.id()) {
                None => Ok(WriteOutcome::NotFound),
                Some(existing) if existing.version() != expected_version => {
                    Ok(WriteOutcome::VersionConflict)
                }
                Some(_) => {
                    todos.insert(todo.id(), todo.clone());
                    Ok(WriteOutcome::Applied)
                }
            }
        }

        async fn delete(
            &self,
            id: TodoId,
            expected_version: u64,
        ) -> Result<WriteOutcome, RepositoryError> {
            self.check_failure()?;
            if self.force_delete_conflict.load(Ordering::SeqCst) {
                return Ok(WriteOutcome::VersionConflict);
            }
            let mut todos = self.todos.lock().expect("fake lock poisoned");
            match todos.get(&id) {
                None => Ok(WriteOutcome::NotFound),
                Some(existing) if existing.version() != expected_version => {
                    Ok(WriteOutcome::VersionConflict)
                }
                Some(_) => {
                    todos.remove(&id);
                    Ok(WriteOutcome::Applied)
                }
            }
        }

        async fn ping(&self) -> Result<(), RepositoryError> {
            self.check_failure()
        }
    }

    struct FixedClock(AtomicI64);

    impl FixedClock {
        fn new(seconds: i64) -> Self {
            Self(AtomicI64::new(seconds))
        }

        fn set(&self, seconds: i64) {
            self.0.store(seconds, Ordering::SeqCst);
        }
    }

    impl Clock for FixedClock {
        fn now(&self) -> OffsetDateTime {
            OffsetDateTime::from_unix_timestamp(self.0.load(Ordering::SeqCst))
                .expect("test timestamp is in range")
        }
    }

    fn service(repo: Arc<FakeTodoRepository>, clock: Arc<FixedClock>) -> TodoService {
        TodoService::new(repo, clock)
    }

    fn create_input(title: &str, description: Option<&str>) -> CreateTodo {
        CreateTodo {
            title: title.to_owned(),
            description: description.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn create_trims_input_and_uses_clock() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1_700_000_000));
        let svc = service(Arc::clone(&repo), clock);

        let todo = svc
            .create(create_input("  Write docs  ", Some("  details  ")))
            .await
            .expect("create should succeed");

        assert_eq!(todo.title().as_str(), "Write docs");
        assert_eq!(
            todo.description().map(TodoDescription::as_str),
            Some("details")
        );
        assert!(!todo.is_completed());
        assert_eq!(todo.version(), example_api_domain::INITIAL_VERSION);
        assert_eq!(
            todo.created_at(),
            OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("valid timestamp")
        );
        assert_eq!(
            repo.find_by_id(todo.id())
                .await
                .expect("find succeeds")
                .as_ref(),
            Some(&todo),
            "created todo must be persisted"
        );
    }

    #[tokio::test]
    async fn create_treats_blank_description_as_absent() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let todo = svc
            .create(create_input("Task", Some("   ")))
            .await
            .expect("blank description is allowed");
        assert!(todo.description().is_none());
    }

    #[tokio::test]
    async fn create_rejects_invalid_title() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let error = svc
            .create(create_input("   ", None))
            .await
            .expect_err("blank title must fail");
        assert!(
            matches!(error, ApplicationError::Validation(DomainError::EmptyTitle)),
            "unexpected error: {error:?}"
        );
    }

    #[tokio::test]
    async fn get_returns_not_found_for_unknown_id() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let error = svc.get(TodoId::new()).await.expect_err("unknown id");
        assert!(
            matches!(error, ApplicationError::NotFound),
            "unexpected error: {error:?}"
        );
    }

    #[tokio::test]
    async fn update_changes_fields_and_bumps_timestamp() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1_700_000_000));
        let svc = service(repo, Arc::clone(&clock));

        let created = svc
            .create(create_input("Original", Some("keep")))
            .await
            .expect("create succeeds");
        clock.set(1_700_000_500);

        let updated = svc
            .update(
                created.id(),
                UpdateTodo {
                    title: Some("Renamed".to_owned()),
                    description: Some(String::new()),
                    completed: Some(true),
                },
                Some(created.version()),
            )
            .await
            .expect("update succeeds");

        assert_eq!(updated.title().as_str(), "Renamed");
        assert!(
            updated.description().is_none(),
            "empty input clears description"
        );
        assert!(updated.is_completed());
        assert_eq!(updated.version(), created.version() + 1);
        assert_eq!(updated.created_at(), created.created_at());
        assert_eq!(
            updated.updated_at(),
            OffsetDateTime::from_unix_timestamp(1_700_000_500).expect("valid timestamp")
        );
    }

    #[tokio::test]
    async fn update_leaves_omitted_fields_unchanged() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(10));
        let svc = service(repo, clock);

        let created = svc
            .create(create_input("Title", Some("Description")))
            .await
            .expect("create succeeds");
        let updated = svc
            .update(
                created.id(),
                UpdateTodo {
                    completed: Some(true),
                    ..UpdateTodo::default()
                },
                Some(created.version()),
            )
            .await
            .expect("update succeeds");

        assert_eq!(updated.title(), created.title());
        assert_eq!(updated.description(), created.description());
        assert!(updated.is_completed());
    }

    #[tokio::test]
    async fn update_rejects_invalid_input_before_loading() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let error = svc
            .update(
                TodoId::new(),
                UpdateTodo {
                    title: Some(" ".to_owned()),
                    ..UpdateTodo::default()
                },
                Some(1),
            )
            .await
            .expect_err("invalid title must fail");
        assert!(
            matches!(error, ApplicationError::Validation(DomainError::EmptyTitle)),
            "validation must run before the not-found lookup: {error:?}"
        );
    }

    #[tokio::test]
    async fn update_and_delete_return_not_found_for_unknown_id() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let update_error = svc
            .update(
                TodoId::new(),
                UpdateTodo {
                    completed: Some(true),
                    ..UpdateTodo::default()
                },
                Some(1),
            )
            .await
            .expect_err("unknown id");
        assert!(matches!(update_error, ApplicationError::NotFound));

        let delete_error = svc
            .delete(TodoId::new(), Some(1))
            .await
            .expect_err("unknown id");
        assert!(matches!(delete_error, ApplicationError::NotFound));
    }

    #[tokio::test]
    async fn delete_removes_existing_todo() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(Arc::clone(&repo), clock);

        let todo = svc
            .create(create_input("Temporary", None))
            .await
            .expect("create succeeds");
        svc.delete(todo.id(), Some(todo.version()))
            .await
            .expect("delete succeeds");
        assert!(
            repo.find_by_id(todo.id())
                .await
                .expect("find succeeds")
                .is_none(),
            "deleted todo must no longer exist"
        );
    }

    #[tokio::test]
    async fn list_returns_newest_first() {
        let older = Todo::new(
            TodoTitle::parse("Older").expect("valid title"),
            None,
            OffsetDateTime::from_unix_timestamp(10).expect("valid timestamp"),
        );
        let newer = Todo::new(
            TodoTitle::parse("Newer").expect("valid title"),
            None,
            OffsetDateTime::from_unix_timestamp(20).expect("valid timestamp"),
        );
        let repo = Arc::new(FakeTodoRepository::with_todos([
            older.clone(),
            newer.clone(),
        ]));
        let svc = service(repo, Arc::new(FixedClock::new(1)));

        let page = svc.list(ListTodos::default()).await.expect("list succeeds");
        assert_eq!(
            page.items,
            vec![newer, older],
            "newest todo must come first"
        );
    }

    #[tokio::test]
    async fn list_applies_defaults_clamping_and_filters() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(100));
        let svc = service(repo, Arc::clone(&clock));

        for index in 0..5 {
            clock.set(100 + index);
            let todo = svc
                .create(create_input(&format!("Task {index}"), None))
                .await
                .expect("create succeeds");
            if index % 2 == 0 {
                svc.update(
                    todo.id(),
                    UpdateTodo {
                        completed: Some(true),
                        ..UpdateTodo::default()
                    },
                    Some(todo.version()),
                )
                .await
                .expect("update succeeds");
            }
        }

        let page = svc.list(ListTodos::default()).await.expect("list succeeds");
        assert_eq!(page.total, 5);
        assert_eq!(page.limit, DEFAULT_LIMIT);
        assert_eq!(page.offset, 0);
        assert_eq!(page.items.len(), 5);

        let completed = svc
            .list(ListTodos {
                completed: Some(true),
                ..ListTodos::default()
            })
            .await
            .expect("filtered list succeeds");
        assert_eq!(completed.total, 3, "tasks 0, 2 and 4 are completed");
        assert!(completed.items.iter().all(Todo::is_completed));

        let clamped = svc
            .list(ListTodos {
                limit: Some(1_000),
                offset: Some(2),
                completed: None,
            })
            .await
            .expect("paged list succeeds");
        assert_eq!(clamped.limit, MAX_LIMIT, "limit is clamped to MAX_LIMIT");
        assert_eq!(clamped.offset, 2);
        assert_eq!(clamped.items.len(), 3, "five tasks minus offset two");

        let zero_limit = svc
            .list(ListTodos {
                limit: Some(0),
                ..ListTodos::default()
            })
            .await
            .expect("zero limit is clamped to one");
        assert_eq!(zero_limit.limit, 1);
        assert_eq!(zero_limit.items.len(), 1);
    }

    #[tokio::test]
    async fn repository_failures_propagate() {
        let repo = Arc::new(FakeTodoRepository::default());
        repo.fail();
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let error = svc
            .create(create_input("Task", None))
            .await
            .expect_err("repository failure");
        assert!(
            matches!(error, ApplicationError::Repository(_)),
            "unexpected error: {error:?}"
        );
        assert!(
            svc.check_readiness().await.is_err(),
            "readiness must fail when ping fails"
        );
    }

    #[tokio::test]
    async fn check_readiness_succeeds_for_healthy_repository() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);
        svc.check_readiness()
            .await
            .expect("healthy repository must pass readiness");
    }

    #[tokio::test]
    async fn update_rejects_stale_version_without_persisting() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(Arc::clone(&repo), clock);

        let created = svc
            .create(create_input("Stable", None))
            .await
            .expect("create succeeds");
        let error = svc
            .update(
                created.id(),
                UpdateTodo {
                    completed: Some(true),
                    ..UpdateTodo::default()
                },
                Some(created.version() + 1),
            )
            .await
            .expect_err("stale version must be rejected");
        assert!(
            matches!(error, ApplicationError::VersionConflict),
            "unexpected error: {error:?}"
        );
        assert_eq!(
            repo.find_by_id(created.id())
                .await
                .expect("find succeeds")
                .as_ref(),
            Some(&created),
            "a rejected update must leave the stored todo unchanged"
        );
    }

    #[tokio::test]
    async fn update_without_expected_version_uses_loaded_version() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(repo, clock);

        let created = svc
            .create(create_input("Any version", None))
            .await
            .expect("create succeeds");
        let updated = svc
            .update(
                created.id(),
                UpdateTodo {
                    completed: Some(true),
                    ..UpdateTodo::default()
                },
                None,
            )
            .await
            .expect("wildcard update succeeds");
        assert!(updated.is_completed());
        assert_eq!(updated.version(), created.version() + 1);
    }

    #[tokio::test]
    async fn delete_rejects_stale_version() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(Arc::clone(&repo), clock);

        let created = svc
            .create(create_input("Keep me", None))
            .await
            .expect("create succeeds");
        let error = svc
            .delete(created.id(), Some(created.version() + 1))
            .await
            .expect_err("stale version must be rejected");
        assert!(
            matches!(error, ApplicationError::VersionConflict),
            "unexpected error: {error:?}"
        );
        assert!(
            repo.find_by_id(created.id())
                .await
                .expect("find succeeds")
                .is_some(),
            "a rejected delete must keep the todo"
        );

        svc.delete(created.id(), Some(created.version()))
            .await
            .expect("current version must delete");
    }

    #[tokio::test]
    async fn repository_version_conflicts_map_to_version_conflict() {
        let repo = Arc::new(FakeTodoRepository::default());
        let clock = Arc::new(FixedClock::new(1));
        let svc = service(Arc::clone(&repo), clock);

        let created = svc
            .create(create_input("Raced", None))
            .await
            .expect("create succeeds");
        repo.force_update_conflict();
        let update_error = svc
            .update(
                created.id(),
                UpdateTodo {
                    completed: Some(true),
                    ..UpdateTodo::default()
                },
                Some(created.version()),
            )
            .await
            .expect_err("repository conflict must surface");
        assert!(
            matches!(update_error, ApplicationError::VersionConflict),
            "unexpected error: {update_error:?}"
        );

        repo.force_delete_conflict();
        let delete_error = svc
            .delete(created.id(), Some(created.version()))
            .await
            .expect_err("repository conflict must surface");
        assert!(
            matches!(delete_error, ApplicationError::VersionConflict),
            "unexpected error: {delete_error:?}"
        );
    }
}
