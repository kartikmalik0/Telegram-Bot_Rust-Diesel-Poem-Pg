use anyhow::Ok;
use teloxide::prelude::Requester;
use teloxide::respond;
use teloxide::{ types::Message, Bot };
use tokio::task;
use diesel::ExpressionMethods;
use diesel::RunQueryDsl;

use crate::models::NewUser;
use crate::{ db::PgPool };
use crate::schema::users::dsl::*;

pub async fn run_bot(pool: PgPool) -> anyhow::Result<()> {
    pretty_env_logger::init();
    let bot = Bot::from_env();

    // read-eval-print loop
    teloxide::repl(bot, move |message: Message, _bot: Bot| {
        let pool = pool.clone();

        async move {
            if let Some(from) = message.from() {
                let uid = from.id.0 as i64;
                let new_user = NewUser {
                    id: uid,
                    username: from.username.clone(),
                    first_name: Some(from.first_name.clone()),
                    last_name: from.last_name.clone(),
                    language_code: from.language_code.clone().map(|s| s.to_string()),
                };

                let _ = task::spawn_blocking(move || {
                    let mut conn = pool.get().expect("get db conn");
                    diesel
                        ::insert_into(users)
                        .values(&new_user)
                        .on_conflict(id)
                        .do_update()
                        .set((
                            username.eq(new_user.username.clone()),
                            first_name.eq(new_user.first_name.clone()),
                            last_name.eq(new_user.last_name.clone()),
                            language_code.eq(new_user.language_code.clone()),
                        ))
                        .execute(&mut conn)
                }).await;

                _bot.send_message(message.chat.id, "Thanks — I saved your info!").await?;
            }
            respond(())
        }
    }).await;
    Ok(())
}
