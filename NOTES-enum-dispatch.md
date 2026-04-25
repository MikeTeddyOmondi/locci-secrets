# Enum dispatch with `enum_dispatch` crate — Axum + rusqlite

Personal notes on the pattern. Full working example using the `enum_dispatch`
crate, `rusqlite` for persistence, and `axum` for HTTP.

---

## Why enum dispatch over `Arc<dyn Trait>`?

| | `Arc<dyn Trait>` | `enum RepoKind` |
|---|---|---|
| Dispatch cost | vtable indirect call | `match` arm — inlineable |
| Heap allocation | yes (`Arc`) | no |
| Open to new impls at runtime | yes | no (must edit enum) |
| Compile-time checked exhaustiveness | no | yes |
| Testing | `impl Trait` on mock | add `Mock` variant |

Use enum dispatch when you know all concrete types at compile time (which is
almost always true for repository patterns).

---

## Cargo.toml

```toml
[dependencies]
axum          = "0.8"
tokio         = { version = "1", features = ["full"] }
rusqlite      = { version = "0.32", features = ["bundled"] }
enum_dispatch = "0.3"
serde         = { version = "1", features = ["derive"] }
serde_json    = "1"
```

---

## The pattern — three moving parts

### 1. The trait — annotated with `#[enum_dispatch(EnumName)]`

```rust
use enum_dispatch::enum_dispatch;

#[enum_dispatch(UserRepo)]      // ← ties this trait to the UserRepo enum
pub trait UserRepository {
    fn find_all(&self)                        -> Vec<User>;
    fn find_by_id(&self, id: i64)             -> Option<User>;
    fn insert(&self, name: &str, email: &str) -> i64;
}
```

### 2. Concrete impls — plain, no macro needed

```rust
use std::sync::Mutex;
use rusqlite::{Connection, params};

pub struct SqliteUserRepository {
    conn: Mutex<Connection>,    // Mutex because Connection is !Sync
}

impl SqliteUserRepository {
    pub fn new(path: &str) -> Self {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users (
                id    INTEGER PRIMARY KEY AUTOINCREMENT,
                name  TEXT NOT NULL,
                email TEXT NOT NULL UNIQUE
            );"
        ).unwrap();
        Self { conn: Mutex::new(conn) }
    }
}

// Plain impl — the enum_dispatch annotation on the trait is enough
impl UserRepository for SqliteUserRepository {
    fn find_all(&self) -> Vec<User> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, email FROM users").unwrap();
        stmt.query_map([], |row| Ok(User {
            id:    row.get(0)?,
            name:  row.get(1)?,
            email: row.get(2)?,
        }))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect()
    }

    fn find_by_id(&self, id: i64) -> Option<User> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, name, email FROM users WHERE id = ?1",
            params![id],
            |row| Ok(User { id: row.get(0)?, name: row.get(1)?, email: row.get(2)? }),
        ).ok()
    }

    fn insert(&self, name: &str, email: &str) -> i64 {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO users (name, email) VALUES (?1, ?2)",
            params![name, email],
        ).unwrap();
        conn.last_insert_rowid()
    }
}

// In-memory variant for tests
pub struct InMemoryUserRepository {
    rows: Mutex<Vec<User>>,
}

impl InMemoryUserRepository {
    pub fn new() -> Self { Self { rows: Mutex::new(vec![]) } }
}

impl UserRepository for InMemoryUserRepository {
    fn find_all(&self) -> Vec<User> {
        self.rows.lock().unwrap().clone()
    }
    fn find_by_id(&self, id: i64) -> Option<User> {
        self.rows.lock().unwrap().iter().find(|u| u.id == id).cloned()
    }
    fn insert(&self, name: &str, email: &str) -> i64 {
        let mut rows = self.rows.lock().unwrap();
        let id = rows.len() as i64 + 1;
        rows.push(User { id, name: name.into(), email: email.into() });
        id
    }
}
```

### 3. The enum — `#[enum_dispatch]` generates the forwarding impl

```rust
#[enum_dispatch]                        // ← generates match-arm impl of UserRepository
pub enum UserRepo {
    Sqlite(SqliteUserRepository),
    InMemory(InMemoryUserRepository),
}
```

What the macro emits (you don't write this):

```rust
impl UserRepository for UserRepo {
    fn find_all(&self) -> Vec<User> {
        match self {
            UserRepo::Sqlite(r)    => r.find_all(),
            UserRepo::InMemory(r)  => r.find_all(),
        }
    }
    fn find_by_id(&self, id: i64) -> Option<User> {
        match self { /* same pattern */ }
    }
    fn insert(&self, name: &str, email: &str) -> i64 {
        match self { /* same pattern */ }
    }
}

// Also emits From impls:
impl From<SqliteUserRepository>   for UserRepo { ... }
impl From<InMemoryUserRepository> for UserRepo { ... }
```

---

## Axum AppState — no `Arc<dyn Trait>` needed

```rust
use std::sync::Arc;

// UserRepo is concrete — Arc is only for shared ownership across cloned states
#[derive(Clone)]
pub struct AppState {
    pub users: Arc<UserRepo>,
}

impl AppState {
    pub fn new(repo: UserRepo) -> Self {
        Self { users: Arc::new(repo) }
    }
}
```

---

## Axum handlers

```rust
use axum::{extract::{Path, State}, http::StatusCode, Json, Router, routing::{get, post}};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/users",      get(list_users).post(create_user))
        .route("/users/{id}", get(get_user))
}

async fn list_users(State(s): State<AppState>) -> Json<Vec<User>> {
    Json(s.users.find_all())
}

async fn get_user(
    State(s): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<User>, StatusCode> {
    s.users.find_by_id(id)
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn create_user(
    State(s): State<AppState>,
    Json(body): Json<CreateUser>,
) -> (StatusCode, Json<User>) {
    let id = s.users.insert(&body.name, &body.email);
    (StatusCode::CREATED, Json(User { id, name: body.name, email: body.email }))
}
```

---

## main — branch on env to pick the variant

```rust
#[tokio::main]
async fn main() {
    let repo: UserRepo = if std::env::var("USE_MEMORY").is_ok() {
        InMemoryUserRepository::new().into()    // .into() — from the generated From impl
    } else {
        SqliteUserRepository::new("users.db").into()
    };

    let state = AppState::new(repo);

    let app = Router::new()
        .merge(router())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

---

## Testing — just swap the variant

```rust
#[tokio::test]
async fn test_create_and_list() {
    let repo: UserRepo = InMemoryUserRepository::new().into();
    let state = AppState::new(repo);

    let app = Router::new().merge(router()).with_state(state);
    // use axum_test or axum::serve with a test client
    let id = state.users.insert("Alice", "alice@test.com");
    assert_eq!(state.users.find_by_id(id).unwrap().name, "Alice");
}
```

No mocking framework, no `Arc<dyn Trait>`, no lifetime wrestling.

---

## Key rules to remember

1. **`#[enum_dispatch(EnumName)]` on the trait** — names which enum to target.
2. **`#[enum_dispatch]` on the enum** — triggers code generation for the trait.
3. Both annotations are required — omit either and you get a compile error.
4. **Each enum variant must be a newtype** wrapping the concrete struct.
5. The macro also generates `From<ConcreteType> for Enum`, giving you `.into()`.
6. Wrap the enum in `Arc<EnumName>` inside `AppState` for Axum `Clone` — the
   `Arc` is for shared ownership, not dispatch.
7. Concrete impls are **plain `impl Trait`** — no extra attributes needed.
