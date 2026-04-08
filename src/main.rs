use poise::{CreateReply, serenity_prelude as serenity};
use std::env;
use tokio::sync::Mutex;

pub mod commands;
pub mod database;

use database::PersistentData;

type Error = Box<dyn std::error::Error + Send + Sync>;

async fn on_error(error: poise::FrameworkError<'_, Mutex<PersistentData>, Error>) {
    match error {
        poise::FrameworkError::Setup { error, .. } => panic!("Failed to start bot: {:?}", error),
        poise::FrameworkError::Command { error, ctx, .. } => {
            println!("Error in command `{}`: {:?}", ctx.command().name, error,);
        }
        error => {
            if let Err(e) = poise::builtins::on_error(error).await {
                println!("Error while handling error: {}", e)
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    dotenv::dotenv().ok();

    let discord_token =
        env::var("DISCORD_TOKEN").expect("DISCORD_TOKEN environment variable not found");

    let data_file = env::var("DATA_FILE").unwrap_or_else(|_| "game_data.json".to_string());

    // Load persistent data from file
    let persistent_data = PersistentData::load(&data_file).await?;

    let options = poise::FrameworkOptions {
        commands: vec![
            commands::register(),
            commands::add_game(),
            commands::standings(),
        ],

        on_error: |error| Box::pin(on_error(error)),
        command_check: Some(|ctx| {
            Box::pin(async move {
                // Block DM commands - only allow guild commands
                if ctx.guild_id().is_none() {
                    let _ = ctx
                        .send(
                            CreateReply::default()
                                .content("This bot only works on a server, for now"),
                        )
                        .await;
                    return Ok(false);
                }
                Ok(true)
            })
        }),
        pre_command: |ctx| {
            Box::pin(async move {
                println!(
                    "{} Executed command {}...",
                    ctx.author().name,
                    ctx.command().qualified_name
                );
            })
        },
        post_command: |ctx| {
            Box::pin(async move {
                println!("Executed command {}!", ctx.command().qualified_name);
            })
        },
        ..Default::default()
    };

    let framework = poise::Framework::builder()
        .setup(move |ctx, _ready, framework| {
            Box::pin(async move {
                println!("Logged in as {}", _ready.user.name);
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;

                Ok(Mutex::new(persistent_data))
            })
        })
        .options(options)
        .build();

    let intents = serenity::GatewayIntents::non_privileged();

    let mut client = serenity::ClientBuilder::new(discord_token, intents)
        .framework(framework)
        .await
        .expect("Error creating client");

    client.start().await?;
    Ok(())
}
