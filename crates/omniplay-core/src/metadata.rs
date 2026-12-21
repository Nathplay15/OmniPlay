//! Cover art (SteamGridDB, IGDB) and ProtonDB ratings.
//! All three need either the user's own API key (SteamGridDB,
//! IGDB via Twitch client credentials) or no key at all
//! (ProtonDB public summary API). Parsers are fixture-tested;
//! no key is ever shipped with OmniPlay.

use crate::connector::{ConnectorError, ConnectorResult};

#[derive(Debug, Clone, PartialEq)]
pub struct CoverCandidate {
    pub url: String,
    pub width: u64,
    pub height: u64,
}

pub fn parse_steamgriddb_grids(text: &str) -> ConnectorResult<Vec<CoverCandidate>> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("SteamGridDB response: {e}")))?;
    let mut out = Vec::new();
    if let Some(data) = value.get("data").and_then(|d| d.as_array()) {
        for entry in data {
            if let Some(url) = entry.get("url").and_then(|v| v.as_str()) {
                out.push(CoverCandidate {
                    url: url.to_string(),
                    width: entry.get("width").and_then(|v| v.as_u64()).unwrap_or(0),
                    height: entry.get("height").and_then(|v| v.as_u64()).unwrap_or(0),
                });
            }
        }
    }
    // Portrait grids first: they fit the Big Screen cards.
    out.sort_by_key(|c| if c.height > c.width { 0 } else { 1 });
    Ok(out)
}

pub fn fetch_steamgriddb_cover(api_key: &str, title: &str) -> ConnectorResult<Option<String>> {
    let query = title.replace(' ', "%20");
    let url = format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{query}");
    let mut response = ureq::get(&url)
        .header("Authorization", &format!("Bearer {api_key}"))
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("SteamGridDB search failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("SteamGridDB read failed: {e}")))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| ConnectorError::Parse(format!("SteamGridDB response: {e}")))?;
    let Some(game_id) = value
        .get("data")
        .and_then(|d| d.as_array())
        .and_then(|a| a.first())
        .and_then(|g| g.get("id"))
        .and_then(|v| v.as_u64())
    else {
        return Ok(None);
    };
    let url = format!("https://www.steamgriddb.com/api/v2/grids/game/{game_id}?dimensions=600x900");
    let mut response = ureq::get(&url)
        .header("Authorization", &format!("Bearer {api_key}"))
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("SteamGridDB grids failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("SteamGridDB read failed: {e}")))?;
    Ok(parse_steamgriddb_grids(&text)?
        .into_iter()
        .next()
        .map(|c| c.url))
}

/// IGDB cover URL from a games query response (cover.image_id).
pub fn parse_igdb_cover(text: &str) -> ConnectorResult<Option<String>> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("IGDB response: {e}")))?;
    let image_id = value
        .as_array()
        .and_then(|a| a.first())
        .and_then(|g| g.get("cover"))
        .and_then(|c| c.get("image_id"))
        .and_then(|v| v.as_str());
    Ok(
        image_id
            .map(|id| format!("https://images.igdb.com/igdb/image/upload/t_cover_big/{id}.jpg")),
    )
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ProtonDbRating {
    /// platinum | gold | silver | bronze | borked | pending
    pub tier: String,
    pub total_reports: u64,
}

pub fn protondb_url(appid: u64) -> String {
    format!("https://www.protondb.com/api/v1/reports/summaries/{appid}.json")
}

pub fn parse_protondb(text: &str) -> ConnectorResult<ProtonDbRating> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("ProtonDB response: {e}")))?;
    Ok(ProtonDbRating {
        tier: value
            .get("tier")
            .and_then(|v| v.as_str())
            .unwrap_or("pending")
            .to_string(),
        total_reports: value.get("total").and_then(|v| v.as_u64()).unwrap_or(0),
    })
}

pub fn fetch_protondb(appid: u64) -> ConnectorResult<ProtonDbRating> {
    let mut response = ureq::get(&protondb_url(appid))
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("ProtonDB request failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("ProtonDB read failed: {e}")))?;
    parse_protondb(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steamgriddb_portrait_first() {
        let text = r#"{"success":true,"data":[{"url":"https://x/wide.jpg","width":920,"height":430},{"url":"https://x/portrait.jpg","width":600,"height":900}]}"#;
        let covers = parse_steamgriddb_grids(text).unwrap();
        assert_eq!(covers[0].url, "https://x/portrait.jpg");
    }
    #[test]
    fn igdb_cover_url() {
        let text = r#"[{"name":"Hades","cover":{"image_id":"co2c5f"}}]"#;
        assert_eq!(
            parse_igdb_cover(text).unwrap().unwrap(),
            "https://images.igdb.com/igdb/image/upload/t_cover_big/co2c5f.jpg"
        );
    }
    #[test]
    fn protondb_tier() {
        let rating = parse_protondb(r#"{"tier":"platinum","total":1234}"#).unwrap();
        assert_eq!(rating.tier, "platinum");
        assert_eq!(rating.total_reports, 1234);
    }
}
