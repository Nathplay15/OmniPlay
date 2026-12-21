//! One-click dedicated servers on the user's NAS.
//!
//! OmniPlay generates a Docker Compose file for well-known dedicated
//! servers and hands it to the NAS (SSH/Docker API transport is
//! roadmap). The server runs on the user's own hardware with the
//! user's own game files; OmniPlay hosts nothing.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServerGame {
    Minecraft,
    Valheim,
    Terraria,
    Factorio,
    Palworld,
}

impl ServerGame {
    pub fn image(self) -> &'static str {
        match self {
            ServerGame::Minecraft => "itzg/minecraft-server",
            ServerGame::Valheim => "lloesche/valheim-server",
            ServerGame::Terraria => "ryshe/terraria",
            ServerGame::Factorio => "factoriotools/factorio",
            ServerGame::Palworld => "thijsvanloef/palworld-server-docker",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            ServerGame::Minecraft => 25565,
            ServerGame::Valheim => 2456,
            ServerGame::Terraria => 7777,
            ServerGame::Factorio => 34197,
            ServerGame::Palworld => 8211,
        }
    }

    pub fn protocol(self) -> &'static str {
        match self {
            ServerGame::Minecraft | ServerGame::Terraria => "tcp",
            _ => "udp",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerConfig {
    pub game: ServerGame,
    pub name: String,
    pub port: u16,
    pub max_players: u32,
    /// World/save folder on the NAS, bind-mounted into the container.
    pub data_dir: String,
}

impl ServerConfig {
    pub fn new(game: ServerGame, name: &str, data_dir: &str) -> Self {
        ServerConfig {
            game,
            name: name.to_string(),
            port: game.default_port(),
            max_players: 10,
            data_dir: data_dir.to_string(),
        }
    }

    pub fn compose_yaml(&self) -> String {
        format!(
            "services:\n  game-server:\n    image: {image}\n    container_name: omniplay-{slug}\n    restart: unless-stopped\n    ports:\n      - \"{port}:{port}/{proto}\"\n    volumes:\n      - \"{data}:/data\"\n    environment:\n      - SERVER_NAME={name}\n      - MAX_PLAYERS={players}\n",
            image = self.game.image(),
            slug = self.name.to_lowercase().replace(' ', "-"),
            port = self.port,
            proto = self.game.protocol(),
            data = self.data_dir,
            name = self.name,
            players = self.max_players,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_file_shape() {
        let config = ServerConfig::new(ServerGame::Valheim, "Vikings", "/volume1/valheim");
        let yaml = config.compose_yaml();
        assert!(yaml.contains("lloesche/valheim-server"));
        assert!(yaml.contains("\"2456:2456/udp\""));
        assert!(yaml.contains("/volume1/valheim:/data"));
    }
}
