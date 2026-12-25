use std::convert::Infallible;

use crate::{FeedNormalizer, NormalizedFeedRecord, RawFeedRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XbrlConcept {
    Revenue,
    NetIncome,
    Unmapped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilingContext {
    pub form: String,
    pub fp: String,
    pub filed: String,
    pub frame: Option<String>,
    pub accn: String,
    pub fiscal_year: Option<u16>,
    pub start: Option<String>,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XbrlFact {
    pub taxonomy: String,
    pub tag: String,
    pub unit: String,
    pub value: String,
    pub context: FilingContext,
}

pub struct XbrlNormalizer;

impl FeedNormalizer<Vec<XbrlFact>> for XbrlNormalizer {
    type Output = Vec<(XbrlConcept, XbrlFact)>;
    type Error = Infallible;

    fn normalize<'a>(
        &self,
        raw: RawFeedRecord<'a>,
        facts: Vec<XbrlFact>,
    ) -> Result<NormalizedFeedRecord<'a, Self::Output>, Infallible> {
        let data = facts
            .into_iter()
            .map(|fact| {
                let concept = match (fact.taxonomy.as_str(), fact.tag.as_str()) {
                    (
                        "us-gaap",
                        "Revenues"
                        | "SalesRevenueNet"
                        | "RevenueFromContractWithCustomerExcludingAssessedTax",
                    )
                    | ("ifrs-full", "Revenue" | "RevenueFromContractsWithCustomers") => {
                        XbrlConcept::Revenue
                    }
                    ("us-gaap", "ProfitLoss") | ("ifrs-full", "ProfitLoss") => {
                        XbrlConcept::NetIncome
                    }
                    _ => XbrlConcept::Unmapped,
                };
                (concept, fact)
            })
            .collect();
        Ok(NormalizedFeedRecord { raw, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trader_pit_store::{DocumentTimestamps, UtcTimestampNs};

    #[test]
    fn matches_aliases_without_combining_quarters_amendments_or_extension_tags() {
        let context = FilingContext {
            form: "10-Q".into(),
            fp: "Q2".into(),
            filed: "2024-07-29".into(),
            frame: Some("CY2024Q2".into()),
            accn: "0000000000-24-000001".into(),
            fiscal_year: Some(2024),
            start: Some("2024-04-01".into()),
            end: "2024-06-30".into(),
        };
        let gaap = XbrlFact {
            taxonomy: "us-gaap".into(),
            tag: "RevenueFromContractWithCustomerExcludingAssessedTax".into(),
            unit: "USD".into(),
            value: "10.75".into(),
            context,
        };
        let ifrs = XbrlFact {
            taxonomy: "ifrs-full".into(),
            tag: "Revenue".into(),
            context: FilingContext {
                form: "10-Q/A".into(),
                accn: "0000000000-24-000002".into(),
                ..gaap.context.clone()
            },
            ..gaap.clone()
        };
        let extension = XbrlFact {
            taxonomy: "issuer".into(),
            ..ifrs.clone()
        };
        let raw = RawFeedRecord {
            bytes: b"original",
            timestamps: DocumentTimestamps {
                event_period_end: UtcTimestampNs::from_unix_nanos(1),
                published_or_accepted_at: UtcTimestampNs::from_unix_nanos(2),
                ingested_at: UtcTimestampNs::from_unix_nanos(3),
            },
        };
        let normalized = XbrlNormalizer
            .normalize(raw, vec![gaap.clone(), ifrs.clone(), extension.clone()])
            .unwrap();
        assert_eq!(
            normalized.data,
            [
                (XbrlConcept::Revenue, gaap),
                (XbrlConcept::Revenue, ifrs),
                (XbrlConcept::Unmapped, extension),
            ]
        );
    }
}
