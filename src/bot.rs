use anyhow::Result;
use teloxide::dispatching::dialogue::GetChatId;
use teloxide::payloads::{AnswerCallbackQuerySetters, SendMessageSetters, EditMessageTextSetters};
use teloxide::prelude::*;
use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup, MessageId};
use teloxide::Bot;
use tokio::task;
use diesel::{ExpressionMethods, RunQueryDsl};

use crate::models::NewUser;
use crate::db::PgPool;
use crate::schema::users::dsl::*;

/// Main function to start and run the Telegram bot
pub async fn run_bot(pool: PgPool) -> Result<()> {
    // Initialize logging to see what's happening
    pretty_env_logger::init();
    println!("🤖 Starting Telegram bot...");
    
    // Create bot instance from environment variable TELOXIDE_TOKEN
    let bot = Bot::from_env();
    println!("✅ Bot token loaded successfully");

    // Create the handler tree - this decides what happens for different types of updates
    let handler = dptree::entry()
        // Branch 1: Handle regular messages (when users type something)
        .branch(
            Update::filter_message().endpoint({
                let pool: r2d2::Pool<diesel::r2d2::ConnectionManager<diesel::PgConnection>> = pool.clone(); // Clone pool for this branch
                move |bot: Bot, msg: Message| {
                    let pool = pool.clone(); // Clone again for the async move
                    async move { 
                        println!("📨 Received message from user");
                        handle_message(bot, msg, pool).await 
                    }
                }
            })
        )
        // Branch 2: Handle callback queries (when users click inline buttons)
        .branch(
            Update::filter_callback_query().endpoint({
                let pool = pool.clone(); // Clone pool for this branch
                move |bot: Bot, q: CallbackQuery| {
                    let pool = pool.clone(); // Clone again for the async move
                    async move { 
                        println!("🔘 Received button click");
                        handle_callback_query(bot, q, pool).await 
                    }
                }
            })
        );

    println!("🚀 Bot is running! Press Ctrl+C to stop...");
    
    // Start the bot dispatcher
    Dispatcher::builder(bot, handler)
        .enable_ctrlc_handler() // Allow stopping with Ctrl+C
        .build()
        .dispatch()
        .await;

    Ok(())
}

/// Handle regular text messages from users
async fn handle_message(bot: Bot, msg: Message, pool: PgPool) -> ResponseResult<()> {
    println!("🔍 Processing message...");
    
    // Only respond to text messages (ignore photos, stickers, etc.)
    if let Some(text) = msg.text() {
        println!("📝 Message text: {}", text);
        
        // Check if we have user information
        if let Some(from) = &msg.from {
            println!("👤 User ID: {}", from.id.0);
            
            // Prepare user data for database
            let uid = from.id.0 as i64;
            let new_user = NewUser {
                id: uid,
                username: from.username.clone(),
                first_name: Some(from.first_name.clone()),
                last_name: from.last_name.clone(),
                language_code: from.language_code.clone(),
            };

            // Save user to database (run on separate thread to avoid blocking)
            println!("💾 Saving user to database...");
            let pool_clone = pool.clone();
            let db_result = task::spawn_blocking(move || {
                // Try to get database connection
                if let Ok(mut conn) = pool_clone.get() {
                    // Insert or update user in database
                    diesel::insert_into(users)
                        .values(&new_user)
                        .on_conflict(id) // If user exists, update their info
                        .do_update()
                        .set((
                            username.eq(new_user.username.clone()),
                            first_name.eq(new_user.first_name.clone()),
                            last_name.eq(new_user.last_name.clone()),
                            language_code.eq(new_user.language_code.clone()),
                        ))
                        .execute(&mut conn)
                } else {
                    Err(diesel::result::Error::DatabaseError(
                        diesel::result::DatabaseErrorKind::UnableToSendCommand,
                        Box::new("Failed to get database connection".to_string())
                    ))
                }
            }).await;

            // Check if database operation was successful
            match db_result {
                Ok(Ok(_)) => {
                    println!("✅ User {} saved successfully", uid);
                    log::info!("User {} saved/updated successfully", uid);
                },
                Ok(Err(e)) => {
                    println!("❌ Database error for user {}: {:?}", uid, e);
                    log::error!("Database error for user {}: {:?}", uid, e);
                },
                Err(e) => {
                    println!("❌ Task error: {:?}", e);
                    log::error!("Task join error: {:?}", e);
                },
            }

            // Create inline keyboard with buttons
            let keyboard = InlineKeyboardMarkup::new(vec![
                vec![
                    InlineKeyboardButton::callback("👍 Up Vote", "up"),
                    InlineKeyboardButton::callback("👎 Down Vote", "down"),
                ],
                vec![
                    InlineKeyboardButton::callback("❤️ Love It", "love"),
                    InlineKeyboardButton::callback("🔥 Fire", "fire"),
                ]
            ]);

            // Send message with buttons to user
            println!("📤 Sending message with buttons...");
            bot.send_message(msg.chat.id, "🎯 Choose your reaction:")
                .reply_markup(keyboard)
                .await?;
            
            println!("✅ Message sent successfully");
        }
    } else {
        // If it's not a text message, send a simple response
        println!("📷 Non-text message received, sending simple response");
        bot.send_message(msg.chat.id, "👋 Hi! Please send me a text message to get started!")
            .await?;
    }

    Ok(())
}

/// Handle button clicks (callback queries)
async fn handle_callback_query(bot: Bot, q: CallbackQuery, _pool: PgPool) -> ResponseResult<()> {
    println!("🔘 Processing button click...");
    
    // Get the data from the button click
    if let Some(data) = q.data.as_deref() {
        println!("📊 Button data: {}", data);
        
        // Show loading state immediately
        bot.answer_callback_query(q.id.clone())
            .text("⏳ Processing your choice...")
            .show_alert(false) // Small popup, not full screen alert
            .await?;
        
        println!("⏳ Showing loading state to user");

        // Get chat ID to send response message
        if let Some(chat_id) = q.chat_id() {
            
            // Send a "processing" message that we'll update later
            let processing_msg = bot.send_message(chat_id, "⏳ Processing your vote...")
                .await?;
            
            // Simulate some processing time (you can remove this in real app)
            // tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
            
            // Determine response based on button clicked
            let (response_text, success) = match data {
                "up" => {
                    println!("👍 User voted UP");
                    ("🎉 Thanks for the UP vote! Your vote has been recorded.", true)
                },
                "down" => {
                    println!("👎 User voted DOWN"); 
                    ("📝 Thanks for the DOWN vote! Your feedback helps us improve.", true)
                },
                "love" => {
                    println!("❤️ User clicked LOVE");
                    ("💖 Aww, thanks for the love! You're awesome!", true)
                },
                "fire" => {
                    println!("🔥 User clicked FIRE");
                    ("🔥 That's fire! Thanks for the energy!", true)
                },
                _ => {
                    println!("❓ Unknown button: {}", data);
                    ("❓ Hmm, I didn't recognize that choice. Try again!", false)
                }
            };
            
            // Update the processing message with the final result
            if success {
                println!("✅ Updating message with success response");
                bot.edit_message_text(chat_id, processing_msg.id, response_text)
                    .await?;
                    
                // Send a final confirmation
                bot.send_message(chat_id, "✨ All done! Feel free to vote again anytime.")
                    .await?;
                    
            } else {
                println!("❌ Updating message with error response");
                bot.edit_message_text(chat_id, processing_msg.id, response_text)
                    .await?;
            }
            
        } else {
            println!("⚠️ No chat ID found in callback query");
            log::warn!("No chat_id found in callback query");
            
            // Still need to answer the callback query even if we can't send a message
            bot.answer_callback_query(q.id.clone())
                .text("❌ Something went wrong, please try again")
                .show_alert(true)
                .await?;
        }
        
    } else {
        println!("⚠️ Received callback query with no data");
        log::warn!("Received callback query with no data");
        
        // Always answer callback queries, even empty ones
        bot.answer_callback_query(q.id.clone())
            .text("❌ Invalid button data")
            .show_alert(false)
            .await?;
    }

    println!("✅ Callback query handled successfully");
    Ok(())
}