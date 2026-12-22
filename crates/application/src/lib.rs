//! Application layer: use cases orchestrating domain objects and ports.
//!
//! This crate depends only on [`example_api_domain`]; it never imports an HTTP framework,
//! a database driver or any other adapter. Inputs and outputs are plain Rust
//! structs, which makes the use cases easy to unit-test with in-memory fakes.
//!
//! * [`TodoService`] — CRUD use cases for the `Todo` aggregate.
//! * [`ApplicationError`] — errors returned by use cases.

#![forbid(unsafe_code)]

pub mod error;
pub mod todo;

pub use error::ApplicationError;
pub use todo::{
    CreateTodo, DEFAULT_LIMIT, ListTodos, MAX_LIMIT, TodoPageResult, TodoService, UpdateTodo,
};
