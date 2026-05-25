use axum_test::{TestServer, http::StatusCode};
use rufus::{create_app, db};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::OnceLock;
use tokio::sync::{Mutex, MutexGuard};

fn test_db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

async fn setup() -> (TestServer, PgPool, MutexGuard<'static, ()>) {
    let guard = test_db_lock().lock().await;
    dotenvy::dotenv().ok();
    let database_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");

    let pool = db::connect(&database_url).await.expect("failed to connect");
    db::migrate(&pool).await.expect("failed to migrate");
    reset_db(&pool).await;

    let server = TestServer::new(create_app(pool.clone())).expect("failed to create test server");
    (server, pool, guard)
}

async fn reset_db(pool: &PgPool) {
    sqlx::query("TRUNCATE tasks, columns, boards RESTART IDENTITY")
        .execute(pool)
        .await
        .expect("failed to reset database");
}

async fn error_body(response: &axum_test::TestResponse) -> Value {
    response.json()
}

#[tokio::test]
async fn board_lifecycle() {
    let (server, pool, _guard) = setup().await;

    let response = server
        .post("/api/v1/boards")
        .json(&json!({ "name": "Sprint Board" }))
        .await;
    response.assert_status(StatusCode::CREATED);
    let board: Value = response.json();
    assert_eq!(board["name"], "Sprint Board");
    let board_id = board["id"].as_i64().unwrap();

    let response = server.get("/api/v1/boards").await;
    response.assert_status_ok();
    let boards: Vec<Value> = response.json();
    assert_eq!(boards.len(), 1);

    let response = server.get(&format!("/api/v1/boards/{board_id}")).await;
    response.assert_status_ok();

    let response = server
        .patch(&format!("/api/v1/boards/{board_id}"))
        .json(&json!({ "name": "Renamed Board" }))
        .await;
    response.assert_status_ok();
    let updated: Value = response.json();
    assert_eq!(updated["name"], "Renamed Board");

    let response = server.delete(&format!("/api/v1/boards/{board_id}")).await;
    response.assert_status(StatusCode::NO_CONTENT);

    let response = server.get(&format!("/api/v1/boards/{board_id}")).await;
    response.assert_status_not_found();
    let body = error_body(&response).await;
    assert_eq!(body["error"], "not found");

    reset_db(&pool).await;
}

#[tokio::test]
async fn board_validation() {
    let (server, _pool, _guard) = setup().await;

    let response = server
        .post("/api/v1/boards")
        .json(&json!({ "name": "" }))
        .await;
    response.assert_status_bad_request();
    let body = error_body(&response).await;
    assert_eq!(body["error"], "bad request");

    let response = server.get("/api/v1/boards/not-an-id").await;
    response.assert_status_bad_request();

    let response = server.get("/api/v1/boards/0").await;
    response.assert_status_bad_request();

    let response = server
        .post("/api/v1/boards")
        .json(&json!({ "name": "Patch Test" }))
        .await;
    let board: Value = response.json();
    let board_id = board["id"].as_i64().unwrap();

    let response = server
        .patch(&format!("/api/v1/boards/{board_id}"))
        .json(&json!({}))
        .await;
    response.assert_status_bad_request();
}

#[tokio::test]
async fn columns_on_board() {
    let (server, _pool, _guard) = setup().await;

    let response = server
        .post("/api/v1/boards/999/columns")
        .json(&json!({ "name": "Todo", "position": 0 }))
        .await;
    response.assert_status_not_found();

    let response = server
        .post("/api/v1/boards")
        .json(&json!({ "name": "Board" }))
        .await;
    let board: Value = response.json();
    let board_id = board["id"].as_i64().unwrap();

    let response = server
        .post(&format!("/api/v1/boards/{board_id}/columns"))
        .json(&json!({ "name": "Done", "position": 2 }))
        .await;
    response.assert_status(StatusCode::CREATED);

    let response = server
        .post(&format!("/api/v1/boards/{board_id}/columns"))
        .json(&json!({ "name": "Todo", "position": 0 }))
        .await;
    response.assert_status(StatusCode::CREATED);

    let response = server
        .get(&format!("/api/v1/boards/{board_id}/columns"))
        .await;
    response.assert_status_ok();
    let columns: Vec<Value> = response.json();
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[0]["name"], "Todo");
    assert_eq!(columns[1]["name"], "Done");
}

#[tokio::test]
async fn board_delete_removes_columns_and_tasks() {
    let (server, _pool, _guard) = setup().await;

    let response = server
        .post("/api/v1/boards")
        .json(&json!({ "name": "Board" }))
        .await;
    let board: Value = response.json();
    let board_id = board["id"].as_i64().unwrap();

    let response = server
        .post(&format!("/api/v1/boards/{board_id}/columns"))
        .json(&json!({ "name": "Todo" }))
        .await;
    let column: Value = response.json();
    let column_id = column["id"].as_i64().unwrap();

    let response = server
        .post(&format!("/api/v1/columns/{column_id}/tasks"))
        .json(&json!({ "title": "Task 1" }))
        .await;
    response.assert_status(StatusCode::CREATED);
    let task: Value = response.json();
    let task_id = task["id"].as_i64().unwrap();

    let response = server.delete(&format!("/api/v1/boards/{board_id}")).await;
    response.assert_status(StatusCode::NO_CONTENT);

    let response = server.get(&format!("/api/v1/columns/{column_id}")).await;
    response.assert_status_not_found();

    let response = server.get(&format!("/api/v1/tasks/{task_id}")).await;
    response.assert_status_not_found();
}

#[tokio::test]
async fn task_create_move_and_delete() {
    let (server, _pool, _guard) = setup().await;

    let response = server
        .post("/api/v1/boards")
        .json(&json!({ "name": "Board" }))
        .await;
    let board: Value = response.json();
    let board_id = board["id"].as_i64().unwrap();

    let response = server
        .post(&format!("/api/v1/boards/{board_id}/columns"))
        .json(&json!({ "name": "Todo", "position": 0 }))
        .await;
    let todo: Value = response.json();
    let todo_id = todo["id"].as_i64().unwrap();

    let response = server
        .post(&format!("/api/v1/boards/{board_id}/columns"))
        .json(&json!({ "name": "Done", "position": 1 }))
        .await;
    let done: Value = response.json();
    let done_id = done["id"].as_i64().unwrap();

    let response = server
        .post(&format!("/api/v1/columns/{todo_id}/tasks"))
        .json(&json!({ "title": "Fix login bug" }))
        .await;
    response.assert_status(StatusCode::CREATED);
    let task: Value = response.json();
    assert_eq!(task["description"], "");
    let task_id = task["id"].as_i64().unwrap();

    let response = server
        .patch(&format!("/api/v1/tasks/{task_id}"))
        .json(&json!({ "column_id": done_id }))
        .await;
    response.assert_status_ok();
    let moved: Value = response.json();
    assert_eq!(moved["column_id"], done_id);

    let response = server
        .patch(&format!("/api/v1/tasks/{task_id}"))
        .json(&json!({ "column_id": 9999 }))
        .await;
    response.assert_status_not_found();

    let response = server.delete(&format!("/api/v1/columns/{todo_id}")).await;
    response.assert_status(StatusCode::NO_CONTENT);

    let response = server.get(&format!("/api/v1/tasks/{task_id}")).await;
    response.assert_status_ok();
}
