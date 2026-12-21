//! Local streaming PC -> handheld, and generic remote co-op.
//!
//! OmniPlay does not reinvent the streaming protocol: Sunshine
//! (host) and Moonlight (client) are the free, proven stack, run as
//! external programs like the store backends. This module generates
//! their configuration, recommends bitrate, builds Wake-on-LAN
//! packets, and models a Remote-Play-Together-style session where a
//! guest's controller input is forwarded to the host game.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamQuality {
    /// 720p, for weak Wi-Fi or battery saving.
    Saver,
    /// 1080p60, the Ally sweet spot.
    Balanced,
    /// 1440p/4K for a wired host and strong Wi-Fi.
    Max,
}

pub fn recommended_bitrate_mbps(quality: StreamQuality, wifi_mbps_measured: u32) -> u32 {
    let target = match quality {
        StreamQuality::Saver => 10,
        StreamQuality::Balanced => 25,
        StreamQuality::Max => 60,
    };
    // Never ask for more than ~70% of measured Wi-Fi throughput.
    target.min((wifi_mbps_measured * 7 / 10).max(5))
}

/// Sunshine host configuration snippet for one game.
pub fn sunshine_app_config(game_title: &str, executable: &str) -> String {
    format!("[[apps]]\nname = \"{game_title}\"\ncmd = \"{executable}\"\nauto-detach = \"true\"\n")
}

/// Wake-on-LAN magic packet for a MAC address ("aa:bb:cc:dd:ee:ff").
pub fn wake_on_lan_packet(mac: &str) -> Option<Vec<u8>> {
    let parts: Vec<&str> = mac.split([':', '-']).collect();
    if parts.len() != 6 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for (i, part) in parts.iter().enumerate() {
        bytes[i] = u8::from_str_radix(part, 16).ok()?;
    }
    let mut packet = vec![0xFF; 6];
    for _ in 0..16 {
        packet.extend_from_slice(&bytes);
    }
    Some(packet)
}

/// A generic remote co-op session: the host runs the game, guests
/// watch the stream and their controllers appear as local pads.
/// Transport (WebRTC/Moonlight) is roadmap; the session rules and
/// input-slot assignment live here and are tested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoopSession {
    pub game_id: String,
    pub host: String,
    /// Guest names in controller-slot order (slot 2, 3, 4...).
    pub guests: Vec<String>,
    pub max_players: usize,
}

impl CoopSession {
    pub fn join(&mut self, guest: &str) -> Result<usize, String> {
        if self.guests.iter().any(|g| g == guest) {
            return Err("already in session".to_string());
        }
        if 1 + self.guests.len() >= self.max_players {
            return Err("session full".to_string());
        }
        self.guests.push(guest.to_string());
        Ok(self.guests.len() + 1) // controller slot number
    }

    pub fn leave(&mut self, guest: &str) {
        self.guests.retain(|g| g != guest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitrate_respects_wifi() {
        assert_eq!(recommended_bitrate_mbps(StreamQuality::Balanced, 200), 25);
        assert_eq!(recommended_bitrate_mbps(StreamQuality::Max, 50), 35);
        assert_eq!(recommended_bitrate_mbps(StreamQuality::Saver, 4), 5);
    }

    #[test]
    fn wol_packet_shape() {
        let packet = wake_on_lan_packet("aa:bb:cc:dd:ee:ff").unwrap();
        assert_eq!(packet.len(), 102);
        assert!(packet[..6].iter().all(|b| *b == 0xFF));
        assert_eq!(&packet[6..12], &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        assert!(wake_on_lan_packet("not-a-mac").is_none());
    }

    #[test]
    fn coop_slots() {
        let mut session = CoopSession {
            game_id: "steam:1".into(),
            host: "Alex".into(),
            guests: vec![],
            max_players: 3,
        };
        assert_eq!(session.join("Sam").unwrap(), 2);
        assert_eq!(session.join("Jo").unwrap(), 3);
        assert!(session.join("Kim").is_err());
        session.leave("Sam");
        assert_eq!(session.join("Kim").unwrap(), 3);
    }
}
