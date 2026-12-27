use super::*;
use serde_json::json;

#[test]
fn missing_fields_use_defaults() {
    let prefs: Preferences = serde_json::from_value(json!({"enabled": false})).unwrap();
    assert_eq!(
        serde_value(prefs),
        json!({
            "enabled": false, "position": "top", "durationMs": 1000
        })
    );
}

#[test]
fn only_supported_durations_survive_normalization() {
    for duration_ms in [0, 649, 650, 1000, 1600, u16::MAX] {
        let prefs = Preferences {
            duration_ms,
            ..Preferences::default()
        }
        .normalize();
        let expected = match duration_ms {
            650 | 1600 => duration_ms,
            _ => 1000,
        };
        assert_eq!(prefs.duration_ms, expected);
    }
}

#[test]
fn hud_event_contains_only_display_metadata() {
    let toast = Toast {
        id: 17,
        position: Position::Bottom,
        duration_ms: 650,
    };
    assert_eq!(
        serde_json::to_value(toast).unwrap(),
        json!({
            "id": 17, "position": "bottom", "durationMs": 650
        })
    );
}
