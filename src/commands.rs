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
    let guild_id = ctx
        .guild_id()
        .expect("Guild ID should exist due to guild_only");

    // Lock the data and get mutable access
    let mut data = ctx.data().lock().await;

    // Get or create server data
    if !data.servers.contains_key(&guild_id) {
        data.servers
            .insert(guild_id.clone(), crate::database::ServerData::default());
    }
    let server_data = data.servers.get_mut(&guild_id).unwrap();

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

/// Add a new game result to the database
#[poise::command(slash_command, guild_only)]
pub async fn add_game(
    ctx: Context<'_>,
    #[description = "1st place player"] p1: serenity::all::User,
    #[description = "1st place raw score"] raw_s1: i32,
    #[description = "2nd place player"] p2: serenity::all::User,
    #[description = "2nd place raw score"] raw_s2: i32,
    #[description = "3rd place player"] p3: serenity::all::User,
    #[description = "3rd place raw score"] raw_s3: i32,
    #[description = "4th place player"] p4: serenity::all::User,
    #[description = "4th place raw score"] raw_s4: i32,
    #[description = "Game type"] game_type: Option<crate::database::RiichiType>,
) -> Result<(), Error> {
    let guild_id = ctx
        .guild_id()
        .expect("Guild ID should exist due to guild_only");

    let riichi_type = game_type.unwrap_or(crate::database::RiichiType::Hanchan);

    let mut data = ctx.data().lock().await;
    let server_data = data
        .servers
        .entry(guild_id.clone())
        .or_insert_with(crate::database::ServerData::default);

    if raw_s4 > raw_s3 || raw_s3 > raw_s2 || raw_s2 > raw_s1 {
        ctx.send(CreateReply::default().content(
            "Score order is invalid. Make sure to list players in descending order of score.",
        ))
        .await?;
        return Ok(());
    }

    let players = [(&p1, raw_s1), (&p2, raw_s2), (&p3, raw_s3), (&p4, raw_s4)];
    let mut unregistered_users = Vec::new();
    let mut player_names = Vec::new();

    for (user, _) in players {
        if !server_data.is_registered(user.id) {
            unregistered_users.push(user.id);
        }
        player_names.push(
            server_data
                .get_player_name(user.id)
                .unwrap_or(&user.name)
                .to_string(),
        );
    }

    let p1_name = player_names[0].clone();
    let p2_name = player_names[1].clone();
    let p3_name = player_names[2].clone();
    let p4_name = player_names[3].clone();

    let config = server_data.default_config.clone();
    let uma = config.uma();

    // Construct PlayerResults
    let results = [
        crate::database::PlayerResult::new(
            p1.id,
            p1_name.clone(),
            1,
            raw_s1,
            uma[0],
            server_data.get_player_elo(p1.id).unwrap_or(1500.0),
        )?,
        crate::database::PlayerResult::new(
            p2.id,
            p2_name.clone(),
            2,
            raw_s2,
            uma[1],
            server_data.get_player_elo(p2.id).unwrap_or(1500.0),
        )?,
        crate::database::PlayerResult::new(
            p3.id,
            p3_name.clone(),
            3,
            raw_s3,
            uma[2],
            server_data.get_player_elo(p3.id).unwrap_or(1500.0),
        )?,
        crate::database::PlayerResult::new(
            p4.id,
            p4_name.clone(),
            4,
            raw_s4,
            uma[3],
            server_data.get_player_elo(p4.id).unwrap_or(1500.0),
        )?,
    ];

    let riichi_results = match crate::database::RiichiResults::new(results) {
        Ok(r) => r,
        Err(e) => {
            ctx.send(
                CreateReply::default()
                    .content(format!("Invalid game results: {}", e))
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }
    };

    // Validate against config
    if let Err(e) = riichi_results.validate_with_config(&config) {
        ctx.send(
            CreateReply::default()
                .content(format!("Validation failed: {}", e))
                .ephemeral(true),
        )
        .await?;
        return Ok(());
    }

    let end_1 = riichi_results.players()[0].end_score(&config);
    let end_2 = riichi_results.players()[1].end_score(&config);
    let end_3 = riichi_results.players()[2].end_score(&config);
    let end_4 = riichi_results.players()[3].end_score(&config);

    let time_now = chrono::Utc::now();

    // Create log entry and update stats
    let entry =
        crate::database::GameLogEntry::new(time_now, riichi_type, config.clone(), riichi_results)?;

    let elo_changes = server_data.add_game(entry);

    // Save data
    let data_file = env::var("DATA_FILE").unwrap_or_else(|_| "game_data.json".to_string());
    if let Err(e) = data.save(&data_file).await {
        eprintln!("Failed to save data: {}", e);
    }

    let elo_1 = elo_changes.get(&p1.id).copied().unwrap_or(0.0);
    let elo_2 = elo_changes.get(&p2.id).copied().unwrap_or(0.0);
    let elo_3 = elo_changes.get(&p3.id).copied().unwrap_or(0.0);
    let elo_4 = elo_changes.get(&p4.id).copied().unwrap_or(0.0);

    let description = format!(
        "```\n\
        Pl | Player          | Raw   | End   | Elo \n\
        ---|-----------------|-------|-------|-----\n\
        1st| {:<15.15} | {:>5} | {:>5.1} | {:>4.1}\n\
        2nd| {:<15.15} | {:>5} | {:>5.1} | {:>4.1}\n\
        3rd| {:<15.15} | {:>5} | {:>5.1} | {:>4.1}\n\
        4th| {:<15.15} | {:>5} | {:>5.1} | {:>4.1}\n\
        ```",
        p1_name,
        raw_s1,
        end_1,
        elo_1,
        p2_name,
        raw_s2,
        end_2,
        elo_2,
        p3_name,
        raw_s3,
        end_3,
        elo_3,
        p4_name,
        raw_s4,
        end_4,
        elo_4
    );

    let embed = serenity::all::CreateEmbed::new()
        .title(format!("Game at {}", time_now.format("%Y-%m-%d %H:%M")))
        .description(description)
        .color(0x2ecc71);

    let mut reply = CreateReply::default().embed(embed);

    if !unregistered_users.is_empty() {
        let pings: Vec<String> = unregistered_users
            .iter()
            .map(|id| format!("<@{}>", id))
            .collect();
        reply = reply.content(format!(
            "Notice: {} were not found and automatically registered. Use `/register` to set your preferred display name.",
            pings.join(", ")
        ));
    }

    ctx.send(reply).await?;

    Ok(())
}

/// List all players and their current Elo ratings.
#[poise::command(slash_command, guild_only)]
pub async fn standings(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx
        .guild_id()
        .expect("Guild ID should exist due to guild_only");

    let data = ctx.data().lock().await;
    let mut players: Vec<(String, f64)> = Vec::new();

    if let Some(sd) = data.servers.get(&guild_id) {
        for (id, player) in &sd.player_registry {
            let elo = sd.player_registry.get(id).map_or(1500.0, |stats| stats.elo);
            players.push((player.player_name.clone(), elo));
        }
    }

    // Sort players by Elo descending
    players.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut description = String::from(
        "```\n\
        Player                         | Elo\n\
        -------------------------------|-----------\n",
    );

    if players.is_empty() {
        description.push_str("No players registered yet.\n");
    } else {
        for (name, elo) in players {
            description.push_str(&format!("{:<30} | {:>10.1}\n", name, elo));
        }
    }
    description.push_str("```");

    let embed = serenity::all::CreateEmbed::new()
        .title("Current Standings")
        .description(description)
        .color(0x3498db);

    ctx.send(CreateReply::default().embed(embed)).await?;

    Ok(())
}
