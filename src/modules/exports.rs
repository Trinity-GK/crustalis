//! Lists a module offers as downloads: the exports module writes them as CSV or Excel, behind each
//! list's own permission, and records each export in the audit log. A module returns its lists from
//! [`Module::exports`](super::Module::exports):
//!
//! ```ignore
//! const EXPORTS: &[Export] = &[Export {
//!     key: "reviews",
//!     label: "Reviews",
//!     permission: MANAGE,
//!     table: |request, _user| Box::pin(reviews_table(request)),
//! }];
//!
//! async fn reviews_table(request: &Request) -> laravel::Result<Table> {
//!     let filters: ReviewFilters = request.query().await?; // the list's own filters
//!     let mut table = Table::new(&["Name", "Rating", "Received"]);
//!     for review in filtered(&filters).get().await? {
//!         table.push(vec![review.name.into(), Cell::Integer(review.rating), review.created_at.into()]);
//!     }
//!     Ok(table)
//! }
//! ```

use std::future::Future;
use std::pin::Pin;

use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Permission, User};

pub type TableFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<Table>> + Send + 'a>>;

/// A list staff can download, such as a form's submissions.
pub struct Export {
    /// In the download's address (`/admin/exports/<key>`): lowercase letters, digits, `-` and `.`.
    pub key: &'static str,
    /// The list's name, in English (translated like the module's other strings), also the file's.
    pub label: &'static str,
    /// What the list itself needs; the download needs it too.
    pub permission: Permission,
    /// The rows, filtered by the request's query string as the list filters them. Check anything
    /// finer than `permission` here.
    pub table: for<'a> fn(&'a Request, &'a User) -> TableFuture<'a>,
}

/// Columns, in English (the export translates them), and the rows.
#[derive(Debug, Default)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

impl Table {
    pub fn new(columns: &[&str]) -> Self {
        Self {
            columns: columns.iter().map(|column| (*column).to_owned()).collect(),
            rows: Vec::new(),
        }
    }

    pub fn push(&mut self, row: Vec<Cell>) {
        self.rows.push(row);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Integer(i64),
    Number(f64),
    Bool(bool),
    Time(Timestamp),
    Empty,
}

impl From<String> for Cell {
    fn from(text: String) -> Self {
        Cell::Text(text)
    }
}

impl From<&str> for Cell {
    fn from(text: &str) -> Self {
        Cell::Text(text.to_owned())
    }
}

impl From<Timestamp> for Cell {
    fn from(time: Timestamp) -> Self {
        Cell::Time(time)
    }
}

impl<T: Into<Cell>> From<Option<T>> for Cell {
    fn from(value: Option<T>) -> Self {
        value.map_or(Cell::Empty, Into::into)
    }
}

/// The switched-on modules' lists, with the module each belongs to.
pub fn all() -> Vec<(&'static str, &'static Export)> {
    super::enabled(&laravel::config())
        .into_iter()
        .flat_map(|module| module.exports().iter().map(move |export| (module.name(), export)))
        .collect()
}
