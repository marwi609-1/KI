//! Bikewerte als Datei (`content/bikes/<id>.json`), im Entwicklermodus live änderbar.

use serde::{Deserialize, Serialize};

/// Standard-Bike, liegt als Datei im Repo und ist eingebettet.
pub const ENDURO_JSON: &str = include_str!("../../../content/bikes/enduro.json");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BikeSpec {
    pub id: String,
    pub display_name: String,
    pub body: Body,
    pub suspension: Suspension,
    pub steering: Steering,
    pub tires: Tires,
    pub drive: Drive,
    pub brake: Brake,
    pub pump: Pump,
    pub air: Air,
    pub crash: CrashLimits,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// Rad und Fahrer zusammen in kg.
    pub mass: f32,
    /// Trägheitsmoment in kg·m², für alle Achsen gleich. Das hält die Regler entkoppelt.
    pub inertia: f32,
    /// Höhe des Schwerpunkts über dem Boden im Stand in Metern.
    pub com_height: f32,
    pub wheelbase: f32,
    /// Kugel um den Schwerpunkt für Zusammenstöße mit Bäumen und Kanten.
    pub collider_radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suspension {
    /// Federweg in Metern, danach Endanschlag.
    pub travel: f32,
    /// Einfederung im Stand in Metern. Kleiner = härter.
    pub sag: f32,
    /// Wie stark die Feder zum Ende hin härter wird.
    pub progression: f32,
    /// Dämpfungsgrad beim Einfedern und Ausfedern (1 = schwingt gerade nicht).
    pub compression_damping: f32,
    pub rebound_damping: f32,
    /// Höchste Last je Rad als Vielfaches der Ruhelast.
    pub max_load_g: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steering {
    /// Größte Schräglage auf ebenem Boden. In Steilkurven kommt deren Neigung dazu.
    pub max_lean_deg: f32,
    /// Wie schnell das Bike in die Kurve kippt (Eigenfrequenz in rad/s).
    pub lean_speed: f32,
    pub lean_damping: f32,
    /// Zeit vom Tastendruck bis zum vollen Einschlag und zurück in Sekunden.
    pub rise_time: f32,
    pub return_time: f32,
    /// Anteil der Kurve, der sofort kommt, statt erst mit der Schräglage. 0 = realistisch träge.
    pub directness: f32,
    /// Engster Kurvenradius bei Schritttempo in Metern.
    pub min_radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tires {
    /// Reibwert.
    pub grip: f32,
    /// Zeit, in der seitliches Rutschen abgebaut wird, in Sekunden.
    pub slide_time: f32,
    /// Mindestlast für den Grip als Anteil des Gewichts, damit Kuppen nicht wegrutschen.
    pub load_floor: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub pedal_accel: f32,
    /// Darüber bringt Treten nichts mehr, in m/s.
    pub pedal_top_speed: f32,
    pub rolling_resistance: f32,
    /// Verzögerung durch Luft in 1/m (mal Tempo²).
    pub air_drag: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brake {
    pub decel: f32,
    /// Wie stark Bremsen und Treten das Bike nicken lassen (1 = physikalisch).
    pub pitch: f32,
    pub rise_time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pump {
    /// Wie tief man beim Halten der Taste geht, in Metern.
    pub crouch_depth: f32,
    /// Haltezeit bis zur vollen Kraft in Sekunden.
    pub charge_time: f32,
    /// Absprungtempo nach oben in m/s.
    pub jump_speed: f32,
    /// Tempogewinn beim Abdrücken auf der Rückseite einer Welle in m/s.
    pub pump_gain: f32,
    /// Tempoverlust beim Abdrücken auf der Vorderseite in m/s.
    pub pump_loss: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Air {
    pub pitch_rate_deg: f32,
    pub yaw_rate_deg: f32,
    /// Ansprechzeit der Drehung in der Luft in Sekunden.
    pub response: f32,
    /// Hilfe zur Ausrichtung an der Landung, 0 = keine, 1 = volle.
    pub landing_assist: f32,
    /// Drehtempo beim Backflip und wie schnell es erreicht ist (Sekunden).
    pub flip_rate_deg: f32,
    pub flip_response: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrashLimits {
    /// Aufprall senkrecht zum Boden in m/s.
    pub landing_speed: f32,
    /// Abweichung bei der Landung vom Boden bzw. von der Fahrtrichtung in Grad.
    pub lean_deg: f32,
    pub pitch_deg: f32,
    pub yaw_deg: f32,
    /// Plötzliche Tempoänderung durch einen Zusammenstoß in m/s.
    pub impact_speed: f32,
    /// Zeit bis zum Neustart am Checkpoint in Sekunden.
    pub duration: f32,
    /// Tempo nach dem Neustart in m/s.
    pub restart_speed: f32,
}

impl Default for BikeSpec {
    fn default() -> Self {
        Self::from_json(ENDURO_JSON).expect("content/bikes/enduro.json ist gültig")
    }
}

impl BikeSpec {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let spec: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("nur Zahlen und Texte")
    }

    /// Werte, bei denen die Rechnung instabil würde oder durch null teilt.
    pub fn validate(&self) -> Result<(), String> {
        let positive = [
            ("mass", self.body.mass),
            ("inertia", self.body.inertia),
            ("com_height", self.body.com_height),
            ("wheelbase", self.body.wheelbase),
            ("collider_radius", self.body.collider_radius),
            ("travel", self.suspension.travel),
            ("sag", self.suspension.sag),
            ("min_radius", self.steering.min_radius),
            ("slide_time", self.tires.slide_time),
            ("pedal_top_speed", self.drive.pedal_top_speed),
            ("charge_time", self.pump.charge_time),
            ("response", self.air.response),
            ("flip_rate_deg", self.air.flip_rate_deg),
            ("flip_response", self.air.flip_response),
        ];
        for (name, v) in positive {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{name} muss größer als 0 sein"));
            }
        }
        if self.suspension.sag >= self.suspension.travel {
            return Err("sag muss kleiner als travel sein".into());
        }
        if self.body.collider_radius + self.suspension.travel + self.pump.crouch_depth
            >= self.body.com_height
        {
            return Err("Die Kugel würde voll eingefedert den Boden berühren".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datei_ist_gueltig_und_bleibt_beim_speichern_gleich() {
        let spec = BikeSpec::default();
        assert_eq!(BikeSpec::from_json(&spec.to_json()), Ok(spec));
    }

    #[test]
    fn unsinnige_werte_werden_abgelehnt() {
        let mut spec = BikeSpec::default();
        spec.suspension.sag = 0.5;
        assert!(spec.validate().is_err());
        assert!(BikeSpec::from_json(&ENDURO_JSON.replace("\"grip\"", "\"gripp\"")).is_err());
    }
}
