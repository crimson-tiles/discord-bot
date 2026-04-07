use crate::database::PersistentData;
use poise::CreateReply;
use std::env;
use tokio::sync::Mutex;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Mutex<PersistentData>, Error>;

/// Register yourself with a display name for game tracking
#[poise::command(slash_command, guild_only)]
pub async fn register(
    ctx: Context<'_>,
    #[description = "Your display name for games (max 32 characters)"] name: String,
) -> Result<(), Error> {
    let user_id = ctx.author().id;
    let guild_id = ctx.guild_id().expect("Guild ID should exist due to guild_only");

    let guild_id_str = guild_id.to_string();
    
    // Lock the data and get mutable access
    let mut data = ctx.data().lock().await;

    // Get or create server data
    if !data.servers.contains_key(&guild_id_str) {
        data.servers.insert(
            guild_id_str.clone(),
            crate::database::ServerData::default(),
        );
    }

    let server_data = data.servers.get_mut(&guild_id_str).unwrap();

    // Try to register the player
    match server_data.register_player(user_id, name.clone()) {
        Ok(()) => {
            // Save data after successful registration
            let data_file = env::var("DATA_FILE").unwrap_or_else(|_| "game_data.json".to_string());
            if let Err(e) = data.save(&data_file).await {
                eprintln!("Failed to save data: {}", e);
            }

            let reply = CreateReply::default().content(format!(
                "Registered as **{}**! Your name will be used for game tracking.",
                name.trim()
            ));
            ctx.send(reply).await?;
        }
        Err(e) => {
            let reply = CreateReply::default()
                .content(format!("Registration failed: {}", e))
                .ephemeral(true);
            ctx.send(reply).await?;
        }
    }

    Ok(())
}
