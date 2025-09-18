mod db;
mod bot;
mod web;
mod models;
mod schema;

use dotenvy::dotenv;
use std::env;
use tokio;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = db::init_pool(&database_url);

    // spawn both
    let pool_for_bot = pool.clone();
    let pool_for_server = pool.clone();

    let bot_handle = tokio::spawn(async move {
        if let Err(err) = bot::run_bot(pool_for_bot).await {
            eprintln!("bot error: {:?}", err);
        }
    });

    let server_handle = tokio::spawn(async move {
        if let Err(err) = web::run_server(pool_for_server).await {
            eprintln!("server error: {:?}", err);
        }
    });

    let _ = tokio::try_join!(bot_handle, server_handle);

    Ok(())
}
