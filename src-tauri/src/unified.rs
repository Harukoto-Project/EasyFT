use crate::settings::Calibration;
use rosc::{OscMessage, OscType};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ARKIT_NAMES: [&str; 52] = [
    "eyeBlinkLeft",
    "eyeLookDownLeft",
    "eyeLookInLeft",
    "eyeLookOutLeft",
    "eyeLookUpLeft",
    "eyeSquintLeft",
    "eyeWideLeft",
    "eyeBlinkRight",
    "eyeLookDownRight",
    "eyeLookInRight",
    "eyeLookOutRight",
    "eyeLookUpRight",
    "eyeSquintRight",
    "eyeWideRight",
    "jawForward",
    "jawRight",
    "jawLeft",
    "jawOpen",
    "mouthClose",
    "mouthFunnel",
    "mouthPucker",
    "mouthRight",
    "mouthLeft",
    "mouthSmileLeft",
    "mouthSmileRight",
    "mouthFrownLeft",
    "mouthFrownRight",
    "mouthDimpleLeft",
    "mouthDimpleRight",
    "mouthStretchLeft",
    "mouthStretchRight",
    "mouthRollLower",
    "mouthRollUpper",
    "mouthShrugLower",
    "mouthShrugUpper",
    "mouthPressLeft",
    "mouthPressRight",
    "mouthLowerDownLeft",
    "mouthLowerDownRight",
    "mouthUpperUpLeft",
    "mouthUpperUpRight",
    "browDownLeft",
    "browDownRight",
    "browInnerUp",
    "browOuterUpLeft",
    "browOuterUpRight",
    "cheekPuff",
    "cheekSquintLeft",
    "cheekSquintRight",
    "noseSneerLeft",
    "noseSneerRight",
    "tongueOut",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AvatarParameterSet {
    pub parameters: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default)]
pub struct ExpressionProcessor {
    pub smoothing: f32,
    pub gains: BTreeMap<String, f32>,
    pub calibration: BTreeMap<String, Calibration>,
    pub previous: BTreeMap<String, f32>,
}

impl ExpressionProcessor {
    pub fn process(&mut self, input: &[f32]) -> BTreeMap<String, f32> {
        let mut out = BTreeMap::new();
        for (index, name) in ARKIT_NAMES.iter().enumerate() {
            let raw = input.get(index).copied().unwrap_or(0.0);
            let calibrated = self
                .calibration
                .get(*name)
                .map(|c| {
                    if raw >= c.neutral {
                        (raw - c.neutral) / (c.max - c.neutral).max(0.0001)
                    } else {
                        (raw - c.neutral) / (c.neutral - c.min).max(0.0001)
                    }
                })
                .unwrap_or(raw);
            let value =
                (calibrated * self.gains.get(*name).copied().unwrap_or(1.0)).clamp(-1.0, 1.0);
            let old = self.previous.get(*name).copied().unwrap_or(value);
            let smooth = old * self.smoothing.clamp(0.0, 0.95)
                + value * (1.0 - self.smoothing.clamp(0.0, 0.95));
            self.previous.insert((*name).into(), smooth);
            out.insert((*name).into(), smooth);
        }
        for (name, index) in [
            ("HeadYaw", 52),
            ("HeadPitch", 53),
            ("HeadRoll", 54),
            ("EyeLeftX", 55),
            ("EyeLeftY", 56),
            ("EyeRightX", 57),
            ("EyeRightY", 58),
            ("EyeLeftZ", 59),
            ("EyeRightZ", 60),
        ] {
            out.insert(name.into(), input.get(index).copied().unwrap_or(0.0));
        }
        out
    }
    pub fn calibrate_neutral(&mut self, values: &BTreeMap<String, f32>) {
        for (name, value) in values {
            self.calibration.insert(
                name.clone(),
                Calibration {
                    neutral: *value,
                    min: 0.0,
                    max: 1.0,
                },
            );
        }
    }
    pub fn calibrate_reset(&mut self) {
        self.calibration.clear();
        self.previous.clear();
    }
}

pub fn binary_parameter_values(
    name: &str,
    value: f32,
    bit_indices: &[u32],
    has_negative: bool,
) -> Vec<(String, OscType)> {
    let mut result = Vec::new();
    if has_negative {
        result.push((format!("{name}Negative"), OscType::Bool(value < 0.0)));
    }
    let magnitude = value.abs().clamp(0.0, 1.0);
    let max = (1u64
        .checked_shl(bit_indices.len().min(31) as u32)
        .unwrap_or(1))
    .saturating_sub(1) as f32;
    let encoded = (magnitude * max).floor() as u64;
    for (index, bit) in bit_indices.iter().enumerate() {
        result.push((
            format!("{name}{bit}"),
            OscType::Bool((encoded & (1u64 << index)) != 0),
        ));
    }
    result
}

pub fn osc_messages(
    values: &BTreeMap<String, f32>,
    avatar: &AvatarParameterSet,
) -> Vec<OscMessage> {
    let prefixes = ["/avatar/parameters/v2/", "/avatar/parameters/FT/v2/"];
    let mut messages = Vec::new();
    for (name, value) in values {
        for prefix in prefixes {
            let address = format!("{prefix}{name}");
            if let Some(kind) = avatar.parameters.get(&address) {
                let args = match kind.to_ascii_lowercase().as_str() {
                    "float" | "f" => Some(vec![OscType::Float(*value)]),
                    "bool" | "b" | "binary" => Some(vec![OscType::Bool(*value >= 0.5)]),
                    "int" | "i" => Some(vec![OscType::Int((*value * 1000.0).round() as i32)]),
                    _ => None,
                };
                if let Some(args) = args {
                    messages.push(OscMessage {
                        addr: address,
                        args,
                    });
                }
            }
        }
    }
    messages
}

pub fn parse_oscquery_json(value: &serde_json::Value) -> AvatarParameterSet {
    fn walk(value: &serde_json::Value, path: String, out: &mut BTreeMap<String, String>) {
        if let Some(children) = value.get("CONTENTS").and_then(serde_json::Value::as_object) {
            for (name, child) in children {
                let next = format!("{path}/{name}");
                if let Some(kind) = child.get("TYPE").and_then(serde_json::Value::as_str) {
                    if ["f", "float", "i", "int", "b", "bool", "binary"]
                        .contains(&kind.to_ascii_lowercase().as_str())
                    {
                        out.insert(next.clone(), kind.to_string());
                    }
                }
                walk(child, next, out);
            }
        }
    }
    let mut parameters = BTreeMap::new();
    walk(value, "/avatar/parameters".into(), &mut parameters);
    AvatarParameterSet { parameters }
}

pub fn parameter_names(messages: &[OscMessage]) -> BTreeSet<String> {
    messages.iter().map(|m| m.addr.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_gain_calibration_smoothing() {
        let mut p = ExpressionProcessor {
            smoothing: 0.5,
            ..Default::default()
        };
        p.gains.insert("jawOpen".into(), 0.5);
        let mut input = vec![0.0; 61];
        input[17] = 0.6;
        let first = p.process(&input);
        assert!((first["jawOpen"] - 0.3).abs() < 0.0001);
        p.calibration.insert(
            "jawOpen".into(),
            Calibration {
                neutral: 0.2,
                min: 0.0,
                max: 1.0,
            },
        );
        let next = p.process(&input);
        assert!(next["jawOpen"] < 0.5);
    }
    #[test]
    fn binary_bits_and_negative() {
        let values = binary_parameter_values("Mouth", -0.5, &[1, 2, 4, 8, 16], true);
        assert_eq!(values.len(), 6);
        assert_eq!(values[0].1, OscType::Bool(true));
    }
    #[test]
    fn avatar_prefix_filtering() {
        let mut avatar = AvatarParameterSet::default();
        avatar
            .parameters
            .insert("/avatar/parameters/v2/jawOpen".into(), "Float".into());
        avatar
            .parameters
            .insert("/avatar/parameters/FT/v2/HeadYaw".into(), "Float".into());
        let mut v = BTreeMap::new();
        v.insert("jawOpen".into(), 0.7);
        v.insert("HeadYaw".into(), 0.1);
        assert_eq!(osc_messages(&v, &avatar).len(), 2);
    }

    #[test]
    fn parses_oscquery_parameter_types() {
        let value = serde_json::json!({"CONTENTS":{"v2":{"CONTENTS":{"jawOpen":{"TYPE":"f"},"blink":{"TYPE":"b"}}}}});
        let parsed = parse_oscquery_json(&value);
        assert_eq!(
            parsed.parameters.get("/avatar/parameters/v2/jawOpen"),
            Some(&"f".to_string())
        );
    }

    #[test]
    fn calibration_tracks_neutral_and_extremes() {
        let mut processor = ExpressionProcessor::default();
        processor.calibrate_neutral(&BTreeMap::from([("jawOpen".into(), 0.4)]));
        let calibration = processor.calibration.get("jawOpen");
        assert!(
            matches!(calibration, Some(value) if value.neutral == 0.4 && value.min == 0.0 && value.max == 1.0)
        );
        processor.calibrate_reset();
        assert!(processor.calibration.is_empty());
    }
}
