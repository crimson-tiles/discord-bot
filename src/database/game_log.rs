use crate::database::riichi_config::RiichiConfig;
use crate::database::riichi_results::{ResultError, RiichiResults};
use chrono::{DateTime, Utc};
use omage::colors::*;
use omage::{Components, Config, Image};
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, poise::ChoiceParameter,
)]
pub enum RiichiType {
    Hanchan,
    #[name = "East Only"]
    EastOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameLogEntry {
    date: DateTime<Utc>,
    game_type: RiichiType,
    id: u32,
    config: RiichiConfig,
    results: RiichiResults,
}

impl GameLogEntry {
    pub fn new(
        date: DateTime<Utc>,
        game_type: RiichiType,
        id: u32,
        config: RiichiConfig,
        results: RiichiResults,
    ) -> Result<Self, GameLogError> {
        if let Err(e) = results.validate_with_config(&config) {
            return Err(GameLogError::InvalidResults(e));
        }
        Ok(Self {
            date,
            game_type,
            id,
            config,
            results,
        })
    }

    pub fn date(&self) -> DateTime<Utc> {
        self.date
    }

    pub fn game_type(&self) -> RiichiType {
        self.game_type
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn config(&self) -> &RiichiConfig {
        &self.config
    }

    pub fn results(&self) -> &RiichiResults {
        &self.results
    }

    /// Generates a report image for this game and returns the path to the image.
    pub fn generate_report(
        &self,
        guild_id: serenity::model::id::GuildId,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let dir_path = format!("images/{}", guild_id);
        std::fs::create_dir_all(&dir_path)?;
        let path = format!("{}/game_{}.png", dir_path, self.id);
        let config = Config::new(
            800,
            600,
            WHITE,
            Some(BLACK),
            Box::leak(path.clone().into_boxed_str()),
            Some("Reforma2018-Gris.ttf"),
        );

        let mut image = Image::new();
        image.config(config).init()?;

        let mut comps = Vec::new();

        let title_text = format!("Game #{}", self.id);
        let title = Components::Text(
            50,
            50,
            40,
            Box::leak(title_text.into_boxed_str()),
            BLACK,
            None,
        );
        comps.push(&title);

        let date_text = format!("Date: {}", self.date.format("%Y-%m-%d %H:%M"));
        let date = Components::Text(
            50,
            100,
            20,
            Box::leak(date_text.into_boxed_str()),
            BLACK,
            None,
        );
        comps.push(&date);

        let mut y = 180;
        let header = Components::Text(50, y, 20, "Player", BLACK, None);
        let header2 = Components::Text(250, y, 20, "Score", BLACK, None);
        let header3 = Components::Text(350, y, 20, "End", BLACK, None);
        let header4 = Components::Text(450, y, 20, "Elo", BLACK, None);
        comps.push(&header);
        comps.push(&header2);
        comps.push(&header3);
        comps.push(&header4);

        y += 40;
        let mut row_comps = Vec::new();

        let elo_change = self.results.calculate_elo_deltas(self.config());

        for player in self.results.players_by_placement() {
            let p_name = Components::Text(
                50,
                y,
                20,
                Box::leak(player.player_name().to_string().into_boxed_str()),
                BLACK,
                None,
            );
            let p_score = Components::Text(
                250,
                y,
                20,
                Box::leak(format!("{}", player.raw_score()).into_boxed_str()),
                BLACK,
                None,
            );
            let p_end = Components::Text(
                350,
                y,
                20,
                Box::leak(format!("{:.1}", player.end_score(&self.config)).into_boxed_str()),
                BLACK,
                None,
            );
            let p_elo = Components::Text(
                450,
                y,
                20,
                Box::leak(
                    format!("{:.1}", elo_change.get(&player.player_id()).unwrap_or(&0.0))
                        .into_boxed_str(),
                ),
                BLACK,
                None,
            );

            row_comps.push(p_name);
            row_comps.push(p_score);
            row_comps.push(p_end);
            row_comps.push(p_elo);

            y += 40;
        }

        for comp in &row_comps {
            comps.push(comp);
        }

        image.add_components(comps).draw()?;

        Ok(path)
    }
}

#[derive(Debug)]
pub enum GameLogError {
    InvalidResults(ResultError),
}

impl std::fmt::Display for GameLogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameLogError::InvalidResults(e) => write!(f, "Invalid results: {}", e),
        }
    }
}

impl std::error::Error for GameLogError {}
