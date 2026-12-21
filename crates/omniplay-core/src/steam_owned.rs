//! Steam owned-games import via the official Web API
//! (IPlayerService/GetOwnedGames) with the user's own API key and
//! SteamID64, from OMNIPLAY_STEAM_API_KEY / OMNIPLAY_STEAM_ID.
//! Local installed scan stays in steam.rs; this adds owned titles
//! and playtime. Private profiles return an empty list from Steam.

use crate::connector::{ConnectorError, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};

pub fn owned_games_url(api_key: &str, steam_id: &str) -> String {
    format!("https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={api_key}&steamid={steam_id}&include_appinfo=1&include_played_free_games=1&format=json")
}

pub fn parse_owned_games(text: &str) -> ConnectorResult<Vec<Game>> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("Steam API response: {e}")))?;
    let games = value
        .get("response")
        .and_then(|r| r.get("games"))
        .and_then(|g| g.as_array())
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for entry in games {
        let Some(appid) = entry.get("appid").and_then(|v| v.as_u64()) else {
            continue;
        };
        let name = entry
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Steam game");
        let mut game = Game::new(Store::Steam, &appid.to_string(), name);
        game.launch = LaunchKind::StoreUri {
            uri: format!("steam://rungameid/{appid}"),
        };
        game.cover = Some(format!(
            "https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg"
        ));
        game.playtime_minutes = entry.get("playtime_forever").and_then(|v| v.as_u64());
        out.push(game);
    }
    Ok(out)
}

pub fn fetch_owned_games(api_key: &str, steam_id: &str) -> ConnectorResult<Vec<Game>> {
    let mut response = ureq::get(&owned_games_url(api_key, steam_id))
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("Steam API request failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("Steam API read failed: {e}")))?;
    parse_owned_games(&text)
}

pub fn fetch_owned_from_env() -> ConnectorResult<Vec<Game>> {
    let key = std::env::var("OMNIPLAY_STEAM_API_KEY")
        .map_err(|_| ConnectorError::NotFound("OMNIPLAY_STEAM_API_KEY is not set".to_string()))?;
    let id = std::env::var("OMNIPLAY_STEAM_ID")
        .map_err(|_| ConnectorError::NotFound("OMNIPLAY_STEAM_ID is not set".to_string()))?;
    fetch_owned_games(&key, &id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_owned_games() {
        let text = r#"{"response":{"game_count":1,"games":[{"appid":570,"name":"Dota 2","playtime_forever":1234}]}}"#;
        let games = parse_owned_games(text).unwrap();
        assert_eq!(games[0].id, "steam:570");
        assert_eq!(games[0].playtime_minutes, Some(1234));
        assert!(!games[0].installed);
    }
    #[test]
    fn private_profile_is_empty_not_error() {
        assert!(parse_owned_games(r#"{"response":{}}"#).unwrap().is_empty());
    }
}
