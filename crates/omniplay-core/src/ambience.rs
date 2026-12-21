//! Synchronized ambient lighting and phone second screen.
//!
//! Ambilight-style: the shell samples screen edges, this module
//! turns samples into smoothed light colors and maps them to
//! connected bulbs (Hue/WLED/Nanoleaf transports are roadmap; WLED
//! is plain HTTP/UDP, Hue needs the user's bridge pairing).
//! The phone second screen reuses the spectator/companion model:
//! map, inventory or chat on the phone while the game stays on TV.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn average(samples: &[Rgb]) -> Rgb {
        if samples.is_empty() {
            return Rgb { r: 0, g: 0, b: 0 };
        }
        let n = samples.len() as u32;
        Rgb {
            r: (samples.iter().map(|c| u32::from(c.r)).sum::<u32>() / n) as u8,
            g: (samples.iter().map(|c| u32::from(c.g)).sum::<u32>() / n) as u8,
            b: (samples.iter().map(|c| u32::from(c.b)).sum::<u32>() / n) as u8,
        }
    }

    /// Exponential smoothing so bulbs glide instead of strobing.
    pub fn smoothed_towards(self, target: Rgb, factor: f32) -> Rgb {
        let mix = |a: u8, b: u8| {
            (f32::from(a) + (f32::from(b) - f32::from(a)) * factor.clamp(0.0, 1.0)).round() as u8
        };
        Rgb {
            r: mix(self.r, target.r),
            g: mix(self.g, target.g),
            b: mix(self.b, target.b),
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BulbSystem {
    Hue,
    Wled,
    Nanoleaf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bulb {
    pub name: String,
    pub system: BulbSystem,
    /// Zone of the screen this bulb mirrors.
    pub zone: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SecondScreenView {
    Map,
    Inventory,
    Chat,
    Stats,
    RemoteControl,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecondScreen {
    pub device_name: String,
    pub game_id: String,
    pub view: SecondScreenView,
    pub connected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_and_smoothing() {
        let avg = Rgb::average(&[Rgb { r: 255, g: 0, b: 0 }, Rgb { r: 0, g: 0, b: 255 }]);
        assert_eq!(
            avg,
            Rgb {
                r: 127,
                g: 0,
                b: 127
            }
        );
        let current = Rgb { r: 0, g: 0, b: 0 };
        let next = current.smoothed_towards(
            Rgb {
                r: 100,
                g: 200,
                b: 50,
            },
            0.5,
        );
        assert_eq!(
            next,
            Rgb {
                r: 50,
                g: 100,
                b: 25
            }
        );
        assert_eq!(next.to_hex(), "#326419");
    }
}
