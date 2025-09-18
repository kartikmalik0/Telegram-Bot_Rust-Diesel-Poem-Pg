use poem::{handler, Route, EndpointExt, get, Server, listener::TcpListener};
use poem::web::{Json, Data};
use tokio::task;
use crate::db::PgPool;
use crate::models::User;
use crate::schema::users::dsl::*;
use diesel::RunQueryDsl;

#[handler]
async fn list_users(Data(pool): Data<&PgPool>) -> poem::Result<Json<Vec<User>>> {
    // run sync DB load on blocking thread pool
    let pool = pool.clone();
    let users_vec = task::spawn_blocking(move || {
        let mut conn: r2d2::PooledConnection<diesel::r2d2::ConnectionManager<diesel::PgConnection>> = pool.get().unwrap();
        users.load::<User>(&mut conn).unwrap_or_default()
    })
    .await
    .unwrap();
    Ok(Json(users_vec))
}

pub async fn run_server(pool: PgPool) -> anyhow::Result<()> {
    let app = Route::new()
        .at("/users", get(list_users))
        .with(poem::middleware::AddData::new(pool)); // AddData injects pool for extractor

    Server::new(TcpListener::bind("0.0.0.0:3000"))
        .run(app)
        .await?;
    Ok(())
}