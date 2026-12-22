//! Shared application state injected into handlers.

use std::sync::Arc;

use example_api_application::TodoService;

/// Shared application state injected into every HTTP handler.
#[derive(Debug, Clone)]
pub struct AppState {
    todo_service: Arc<TodoService>,
}

impl AppState {
    /// Builds the state from a configured [`TodoService`].
    #[must_use]
    pub fn new(todo_service: TodoService) -> Self {
        Self {
            todo_service: Arc::new(todo_service),
        }
    }

    /// Returns a reference to the todo use-case service.
    #[must_use]
    pub fn todo_service(&self) -> &TodoService {
        &self.todo_service
    }
}
