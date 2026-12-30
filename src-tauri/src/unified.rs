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
    "jawLeft",
    "jawRight",
    "jawOpen",
    "mouthClose",
    "mouthFunnel",
    "mouthPucker",
    "mouthLeft",
    "mouthRight",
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

pub const HEAD_EYE_NAMES: [&str; 9] = [
    "HeadYaw",
    "HeadPitch",
    "HeadRoll",
    "EyeLeftX",
    "EyeLeftY",
    "EyeLeftZ",
    "EyeRightX",
    "EyeRightY",
    "EyeRightZ",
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
        let mut raw_values: BTreeMap<String, f32> = BTreeMap::new();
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
            raw_values.insert((*name).into(), smooth);
        }
        let v = |name: &str| raw_values.get(name).copied().unwrap_or(0.0);
        let mut out = BTreeMap::new();
        for (name, value) in [
            ("EyeSquintLeft", v("eyeSquintLeft")),
            ("EyeSquintRight", v("eyeSquintRight")),
            ("EyeWideLeft", v("eyeWideLeft")),
            ("EyeWideRight", v("eyeWideRight")),
            ("BrowPinchLeft", v("browDownLeft")),
            ("BrowPinchRight", v("browDownRight")),
            ("BrowLowererLeft", v("browDownLeft")),
            ("BrowLowererRight", v("browDownRight")),
            ("BrowInnerUpLeft", v("browInnerUp")),
            ("BrowInnerUpRight", v("browInnerUp")),
            ("BrowOuterUpLeft", v("browOuterUpLeft")),
            ("BrowOuterUpRight", v("browOuterUpRight")),
            ("CheekSquintLeft", v("cheekSquintLeft")),
            ("CheekSquintRight", v("cheekSquintRight")),
            ("CheekPuffLeft", v("cheekPuff")),
            ("CheekPuffRight", v("cheekPuff")),
            ("JawOpen", v("jawOpen")),
            ("JawRight", v("jawRight")),
            ("JawLeft", v("jawLeft")),
            ("JawForward", v("jawForward")),
            ("MouthClosed", v("mouthClose")),
            ("LipFunnelUpperLeft", v("mouthFunnel")),
            ("LipFunnelUpperRight", v("mouthFunnel")),
            ("LipFunnelLowerLeft", v("mouthFunnel")),
            ("LipFunnelLowerRight", v("mouthFunnel")),
            ("LipPuckerUpperLeft", v("mouthPucker")),
            ("LipPuckerUpperRight", v("mouthPucker")),
            ("LipPuckerLowerLeft", v("mouthPucker")),
            ("LipPuckerLowerRight", v("mouthPucker")),
            ("MouthUpperUpLeft", v("mouthUpperUpLeft")),
            ("MouthUpperUpRight", v("mouthUpperUpRight")),
            ("NoseSneerLeft", v("noseSneerLeft")),
            ("NoseSneerRight", v("noseSneerRight")),
            ("MouthLowerDownLeft", v("mouthLowerDownLeft")),
            ("MouthLowerDownRight", v("mouthLowerDownRight")),
            ("MouthUpperRight", v("mouthRight")),
            ("MouthUpperLeft", v("mouthLeft")),
            ("MouthLowerRight", v("mouthRight")),
            ("MouthLowerLeft", v("mouthLeft")),
            ("MouthCornerPullLeft", v("mouthSmileLeft")),
            ("MouthCornerPullRight", v("mouthSmileRight")),
            ("MouthCornerSlantLeft", v("mouthSmileLeft")),
            ("MouthCornerSlantRight", v("mouthSmileRight")),
            ("MouthFrownLeft", v("mouthFrownLeft")),
            ("MouthFrownRight", v("mouthFrownRight")),
            ("MouthStretchLeft", v("mouthStretchLeft")),
            ("MouthStretchRight", v("mouthStretchRight")),
            ("MouthDimpleLeft", v("mouthDimpleLeft")),
            ("MouthDimpleRight", v("mouthDimpleRight")),
            ("MouthPressLeft", v("mouthPressLeft")),
            ("MouthPressRight", v("mouthPressRight")),
            ("MouthTightenerLeft", v("mouthClose")),
            ("MouthTightenerRight", v("mouthClose")),
            ("LipSuckLowerLeft", v("mouthRollLower")),
            ("LipSuckLowerRight", v("mouthRollLower")),
            ("LipSuckUpperLeft", v("mouthRollUpper")),
            ("LipSuckUpperRight", v("mouthRollUpper")),
            ("MouthRaiserLower", v("mouthShrugLower")),
            ("MouthRaiserUpper", v("mouthShrugUpper")),
            ("TongueOut", v("tongueOut")),
        ] {
            out.insert(name.into(), value.clamp(0.0, 1.0));
        }
        for (name, value) in [
            ("EyeOpenLeft", 1.0 - v("eyeBlinkLeft")),
            ("EyeOpenRight", 1.0 - v("eyeBlinkRight")),
            (
                "EyeOpen",
                1.0 - (v("eyeBlinkLeft") + v("eyeBlinkRight")) * 0.5,
            ),
            ("EyeClosedLeft", v("eyeBlinkLeft")),
            ("EyeClosedRight", v("eyeBlinkRight")),
            ("EyeClosed", (v("eyeBlinkLeft") + v("eyeBlinkRight")) * 0.5),
            (
                "EyeLidLeft",
                ((1.0 - v("eyeBlinkLeft")) * 0.75 + v("eyeWideLeft") * 0.25).clamp(0.0, 1.0),
            ),
            (
                "EyeLidRight",
                ((1.0 - v("eyeBlinkRight")) * 0.75 + v("eyeWideRight") * 0.25).clamp(0.0, 1.0),
            ),
            (
                "EyeLid",
                (1.5 - v("eyeBlinkLeft") * 0.75 - v("eyeBlinkRight") * 0.75).clamp(0.0, 1.0) * 0.5,
            ),
            ("EyeSquintLeft", v("eyeSquintLeft")),
            ("EyeSquintRight", v("eyeSquintRight")),
            ("EyeSquint", v("eyeSquintLeft").max(v("eyeSquintRight"))),
            ("EyeWideLeft", v("eyeWideLeft")),
            ("EyeWideRight", v("eyeWideRight")),
            ("EyeWide", v("eyeWideLeft").max(v("eyeWideRight"))),
            ("BrowDown", v("browDownLeft").max(v("browDownRight"))),
            ("BrowInnerUp", v("browInnerUp")),
            (
                "BrowOuterUp",
                v("browOuterUpLeft").max(v("browOuterUpRight")),
            ),
            ("CheekPuffSuckLeft", v("cheekPuff")),
            ("CheekPuffSuckRight", v("cheekPuff")),
            ("CheekPuffSuck", v("cheekPuff")),
            (
                "CheekSquint",
                v("cheekSquintLeft").max(v("cheekSquintRight")),
            ),
            ("JawOpen", v("jawOpen")),
            ("JawX", (v("jawRight") - v("jawLeft")).clamp(-1.0, 1.0)),
            ("JawZ", v("jawForward")),
            (
                "MouthOpen",
                (v("mouthUpperUpLeft")
                    + v("mouthUpperUpRight")
                    + v("mouthLowerDownLeft")
                    + v("mouthLowerDownRight"))
                    * 0.25,
            ),
            (
                "MouthSmile",
                (((v("mouthSmileLeft") * 0.8 + v("mouthSmileLeft") * 0.2)
                    + (v("mouthSmileRight") * 0.8 + v("mouthSmileRight") * 0.2))
                    * 0.5)
                    .clamp(0.0, 1.0),
            ),
            ("MouthSmileLeft", v("mouthSmileLeft")),
            ("MouthSmileRight", v("mouthSmileRight")),
            (
                "MouthX",
                (v("mouthRight") - v("mouthLeft")).clamp(-1.0, 1.0),
            ),
            (
                "MouthCornerYLeft",
                (v("mouthSmileLeft") - v("mouthFrownLeft")).clamp(-1.0, 1.0),
            ),
            (
                "MouthCornerYRight",
                (v("mouthSmileRight") - v("mouthFrownRight")).clamp(-1.0, 1.0),
            ),
            (
                "MouthCornerY",
                ((v("mouthSmileLeft") + v("mouthSmileRight")
                    - v("mouthFrownLeft")
                    - v("mouthFrownRight"))
                    * 0.5)
                    .clamp(-1.0, 1.0),
            ),
            (
                "SmileFrownLeft",
                (v("mouthSmileLeft") - v("mouthFrownLeft")).clamp(-1.0, 1.0),
            ),
            (
                "SmileFrownRight",
                (v("mouthSmileRight") - v("mouthFrownRight")).clamp(-1.0, 1.0),
            ),
            (
                "SmileFrown",
                ((v("mouthSmileLeft") + v("mouthSmileRight")) * 0.5
                    - (v("mouthFrownLeft") + v("mouthFrownRight")) * 0.5)
                    .clamp(-1.0, 1.0),
            ),
            (
                "MouthDimple",
                v("mouthDimpleLeft").max(v("mouthDimpleRight")),
            ),
            (
                "MouthStretch",
                v("mouthStretchLeft").max(v("mouthStretchRight")),
            ),
            ("MouthPress", v("mouthPressLeft").max(v("mouthPressRight"))),
            (
                "MouthLowerDown",
                v("mouthLowerDownLeft").max(v("mouthLowerDownRight")),
            ),
            (
                "MouthUpperUp",
                v("mouthUpperUpLeft").max(v("mouthUpperUpRight")),
            ),
            ("LipFunnel", v("mouthFunnel")),
            ("LipPucker", v("mouthPucker")),
            ("MouthTightener", v("mouthClose")),
            ("NoseSneer", v("noseSneerLeft").max(v("noseSneerRight"))),
            ("TongueOut", v("tongueOut")),
        ] {
            out.insert(name.into(), value.clamp(-1.0, 1.0));
        }
        for (name, index) in [("HeadYaw", 52), ("HeadPitch", 53), ("HeadRoll", 54)] {
            let raw = input.get(index).copied().unwrap_or(0.0);
            let value = self.calibrated(name, raw);
            out.insert(name.into(), value);
        }
        out.insert(
            "Head/Yaw".into(),
            out.get("HeadYaw").copied().unwrap_or(0.0),
        );
        out.insert(
            "Head/Pitch".into(),
            out.get("HeadPitch").copied().unwrap_or(0.0),
        );
        out.insert(
            "Head/Roll".into(),
            out.get("HeadRoll").copied().unwrap_or(0.0),
        );
        for (name, index) in [
            ("EyeLeftX", 55),
            ("EyeLeftY", 56),
            ("EyeLeftZ", 57),
            ("EyeRightX", 58),
            ("EyeRightY", 59),
            ("EyeRightZ", 60),
        ] {
            let value = input.get(index).copied().unwrap_or(0.0);
            let value = self.calibrated(name, value);
            out.insert(
                name.into(),
                (if name.ends_with('Y') { -value } else { value }).clamp(-1.0, 1.0),
            );
        }
        out
    }
    pub fn calibrate_neutral(&mut self, values: &BTreeMap<String, f32>) {
        for (name, value) in values {
            let (min, max) = if HEAD_EYE_NAMES.contains(&name.as_str()) {
                (-1.0, 1.0)
            } else {
                (0.0, 1.0)
            };
            self.calibration.insert(
                name.clone(),
                Calibration {
                    neutral: *value,
                    min,
                    max,
                },
            );
        }
    }

    fn calibrated(&self, name: &str, raw: f32) -> f32 {
        let value = self
            .calibration
            .get(name)
            .map(|calibration| {
                if raw >= calibration.neutral {
                    (raw - calibration.neutral)
                        / (calibration.max - calibration.neutral).max(0.0001)
                } else {
                    (raw - calibration.neutral)
                        / (calibration.neutral - calibration.min).max(0.0001)
                }
            })
            .unwrap_or(raw);
        value.clamp(-1.0, 1.0)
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
    let max = 1u64
        .checked_shl(bit_indices.len().min(31) as u32)
        .unwrap_or(1) as f32;
    let encoded = if magnitude > 0.99999 {
        max as u64 - 1
    } else {
        (magnitude * max) as u64
    };
    for (index, bit) in bit_indices.iter().enumerate() {
        result.push((
            format!("{name}{bit}"),
            OscType::Bool((value >= 0.0 || has_negative) && (encoded & (1u64 << index)) != 0),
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
                let args = if matches!(kind.as_str(), "T" | "F") {
                    Some(vec![OscType::Bool(*value >= 0.5)])
                } else {
                    match kind.to_ascii_lowercase().as_str() {
                        "float" | "f" => Some(vec![OscType::Float((*value).clamp(-1.0, 1.0))]),
                        "bool" | "b" | "binary" => Some(vec![OscType::Bool(*value >= 0.5)]),
                        "int" | "i" => None,
                        _ => None,
                    }
                };
                if let Some(args) = args {
                    messages.push(OscMessage {
                        addr: address.clone(),
                        args,
                    });
                }
            }
            let negative_address = format!("{address}Negative");
            let is_boolean = |kind: &str| {
                matches!(kind, "T" | "F")
                    || matches!(
                        kind.to_ascii_lowercase().as_str(),
                        "b" | "bool" | "binary" | "true" | "false"
                    )
            };
            let has_negative = avatar
                .parameters
                .get(&negative_address)
                .is_some_and(|kind| is_boolean(kind));
            if has_negative {
                messages.push(OscMessage {
                    addr: negative_address.clone(),
                    args: vec![OscType::Bool(*value < 0.0)],
                });
            }
            let mut bits = avatar
                .parameters
                .iter()
                .filter_map(|(candidate, kind)| {
                    let suffix = candidate.strip_prefix(&address)?;
                    let bit = suffix.parse::<u32>().ok()?;
                    if bit == 0 || !bit.is_power_of_two() || !is_boolean(kind) {
                        return None;
                    }
                    Some((candidate, bit))
                })
                .collect::<Vec<_>>();
            bits.sort_by_key(|(_, bit)| *bit);
            let max = 1u64.checked_shl(bits.len().min(31) as u32).unwrap_or(1);
            let magnitude = value.abs().clamp(0.0, 1.0);
            let encoded = if magnitude > 0.99999 {
                max.saturating_sub(1)
            } else {
                (magnitude * max as f32) as u64
            };
            for (candidate, bit) in bits.iter() {
                messages.push(OscMessage {
                    addr: (*candidate).clone(),
                    args: vec![OscType::Bool(
                        (*value >= 0.0 || has_negative) && encoded & u64::from(*bit) != 0,
                    )],
                });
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
                    if [
                        "f", "float", "i", "int", "b", "bool", "binary", "t", "true", "false",
                    ]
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
        assert!((first["JawOpen"] - 0.3).abs() < 0.0001);
        p.calibration.insert(
            "jawOpen".into(),
            Calibration {
                neutral: 0.2,
                min: 0.0,
                max: 1.0,
            },
        );
        let next = p.process(&input);
        assert!(next["JawOpen"] < 0.5);
    }

    #[test]
    fn maps_standard_unified_names_and_eye_axes() {
        let mut input = vec![0.0; 61];
        input[15] = 0.2;
        input[16] = 0.8;
        input[21] = 0.2;
        input[22] = 0.7;
        input[55] = 0.1;
        input[56] = 0.2;
        input[58] = 0.3;
        input[59] = 0.4;
        let values = ExpressionProcessor::default().process(&input);
        assert!((values["JawX"] - 0.6).abs() < 0.001);
        assert!((values["MouthX"] - 0.5).abs() < 0.001);
        assert!((values["EyeLeftX"] - 0.1).abs() < 0.001);
        assert!((values["EyeLeftY"] + 0.2).abs() < 0.001);
        assert!((values["EyeRightX"] - 0.3).abs() < 0.001);
        assert!((values["EyeRightY"] + 0.4).abs() < 0.001);
        assert!(values.contains_key("MouthSmile"));
        assert_eq!(values["Head/Yaw"], values["HeadYaw"]);
    }

    #[test]
    fn eye_rotations_are_not_added_to_eye_blendshapes_twice() {
        let mut input = vec![0.0; 61];
        input[2] = 1.0;
        input[55] = 0.2;
        let values = ExpressionProcessor::default().process(&input);
        assert!((values["EyeLeftX"] - 0.2).abs() < 0.001);
    }

    #[test]
    fn every_livelink_value_contributes_to_unified_output() {
        let baseline = ExpressionProcessor::default().process(&[0.0; 61]);
        for index in 0..61 {
            if (1..=4).contains(&index) || (8..=11).contains(&index) {
                continue;
            }
            let mut input = [0.0; 61];
            input[index] = 0.5;
            let values = ExpressionProcessor::default().process(&input);
            assert!(
                values.iter().any(|(name, value)| {
                    baseline
                        .get(name)
                        .is_some_and(|before| (value - before).abs() > 0.001)
                }),
                "Live Link index {index} was not mapped"
            );
        }
    }
    #[test]
    fn binary_bits_and_negative() {
        let values = binary_parameter_values("Mouth", -0.5, &[1, 2, 4, 8, 16], true);
        assert_eq!(values.len(), 6);
        assert_eq!(values[0].1, OscType::Bool(true));
    }

    #[test]
    fn sends_t_f_and_unified_binary_parameters() {
        let avatar = AvatarParameterSet {
            parameters: BTreeMap::from([
                ("/avatar/parameters/v2/EyeClosedLeft".into(), "T".into()),
                ("/avatar/parameters/v2/JawOpen1".into(), "T".into()),
                ("/avatar/parameters/v2/JawOpen2".into(), "F".into()),
                ("/avatar/parameters/v2/JawOpenNegative".into(), "T".into()),
            ]),
        };
        let values = BTreeMap::from([("EyeClosedLeft".into(), 0.8), ("JawOpen".into(), -0.5)]);
        let messages = osc_messages(&values, &avatar);
        assert!(messages.iter().any(|message| {
            message.addr.ends_with("EyeClosedLeft") && message.args == vec![OscType::Bool(true)]
        }));
        assert!(messages.iter().any(|message| {
            message.addr.ends_with("JawOpenNegative") && message.args == vec![OscType::Bool(true)]
        }));
        assert!(messages
            .iter()
            .any(|message| message.addr.ends_with("JawOpen1")));
    }
    #[test]
    fn avatar_prefix_filtering() {
        let mut avatar = AvatarParameterSet::default();
        avatar
            .parameters
            .insert("/avatar/parameters/v2/JawOpen".into(), "Float".into());
        avatar
            .parameters
            .insert("/avatar/parameters/FT/v2/HeadYaw".into(), "Float".into());
        let mut v = BTreeMap::new();
        v.insert("JawOpen".into(), 0.7);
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
