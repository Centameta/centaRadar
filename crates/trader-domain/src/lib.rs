//! Shared wire contracts. No runtime, broker, or LLM dependencies.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PointerId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TerminalState {
    Success,
    NotYetPublished,
    NoDataAvailable,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ActionBias {
    Long,
    Short,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSettings {
    pub analyst_model: String,
    pub manager_model: String,
    pub skill_bundle_sha256: String,
    pub prompt_bundle_sha256: String,
    pub debate_rounds: u8,
    pub tool_calls_used: u32,
    pub input_tokens: u32,
    pub output_tokens: u32,
}

pub trait SignalEnvelope {
    const TYPE: &'static str;

    fn is_valid_topic(topic: &str) -> bool {
        !topic.trim().is_empty() && !topic.contains(['*', '?'])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResearchSignalV1 {
    pub schema_version: u16,
    pub run_id: String,
    pub instrument_id: String,
    pub as_of_ts_ns: u64,
    pub generated_ts_ns: u64,
    pub ttl_secs: u32,
    pub horizon: String,
    pub action_bias: ActionBias,
    pub conviction: f64,
    pub regime_tag: String,
    pub pointer_ids: Vec<PointerId>,
    pub source_classes: Vec<String>,
    pub corroboration_count: u32,
    pub thesis_summary: String,
    pub invalidation_conditions: Vec<String>,
    pub bull_case_hash: String,
    pub bear_case_hash: String,
    pub run_settings: RunSettings,
    pub hmac_sha256: String,
}

impl SignalEnvelope for ResearchSignalV1 {
    const TYPE: &'static str = "ResearchSignalV1";
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn research_signal_round_trips_blueprint_wire_shape() {
        let wire = json!({
            "schema_version": 1,
            "run_id": "test-run",
            "instrument_id": "NVDA.NASDAQ",
            "as_of_ts_ns": 1_797_878_400_000_000_000_u64,
            "generated_ts_ns": 1_797_878_418_500_000_000_u64,
            "ttl_secs": 1800,
            "horizon": "intraday_to_5d",
            "action_bias": "LONG",
            "conviction": 0.68,
            "regime_tag": "RTH_NORMAL",
            "pointer_ids": ["ptr:filing", "ptr:news"],
            "source_classes": ["SEC_EDGAR_8K", "NEWS_WIRE"],
            "corroboration_count": 2,
            "thesis_summary": "Fixture",
            "invalidation_conditions": ["Trading halt"],
            "bull_case_hash": "test-bull",
            "bear_case_hash": "test-bear",
            "run_settings": {
                "analyst_model": "test-fast",
                "manager_model": "test-strong",
                "skill_bundle_sha256": "test-skills",
                "prompt_bundle_sha256": "test-prompts",
                "debate_rounds": 1,
                "tool_calls_used": 6,
                "input_tokens": 11420,
                "output_tokens": 2380
            },
            "hmac_sha256": "test-signature"
        });
        let signal: ResearchSignalV1 = serde_json::from_value(wire.clone()).unwrap();

        assert_eq!(signal.action_bias, ActionBias::Long);
        assert_eq!(serde_json::to_value(signal).unwrap(), wire);
    }

    #[test]
    fn signal_publish_topics_disallow_wildcards_and_blanks() {
        assert!(ResearchSignalV1::is_valid_topic(
            "signals.research.NVDA.NASDAQ"
        ));
        for topic in ["signals.research.*", "NV?A.NASDAQ", "", "  "] {
            assert!(!ResearchSignalV1::is_valid_topic(topic), "{topic:?}");
        }
    }
}
