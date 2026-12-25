use std::io::{Error, ErrorKind};

use html5ever::{Attribute, parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{NodeData, RcDom};

use crate::{FeedNormalizer, NormalizedFeedRecord, RawFeedRecord};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewsSource {
    Finnhub,
    Tiingo,
}

pub struct NewsNormalizer(pub NewsSource);

impl FeedNormalizer<()> for NewsNormalizer {
    type Output = (NewsSource, String);
    type Error = Error;

    fn normalize<'a>(
        &self,
        raw: RawFeedRecord<'a>,
        (): (),
    ) -> Result<NormalizedFeedRecord<'a, Self::Output>, Error> {
        let html =
            std::str::from_utf8(raw.bytes).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
        let parsed = parse_document(RcDom::default(), Default::default()).one(html);
        let mut pending = vec![(parsed.document.clone(), false)];
        let mut fallback = String::new();
        let mut article = String::new();
        let mut found_article = false;
        while let Some((node, mut in_article)) = pending.pop() {
            match &node.data {
                NodeData::Element { name, attrs, .. } => {
                    let attrs = attrs.borrow();
                    if excluded(&name.local, &attrs) {
                        continue;
                    }
                    if !found_article
                        && (matches!(name.local.as_ref(), "article" | "main")
                            || attr(&attrs, "role") == Some("main"))
                    {
                        found_article = true;
                        in_article = true;
                    }
                }
                NodeData::Text { contents } if in_article => {
                    article.push_str(&contents.borrow());
                    article.push(' ');
                }
                NodeData::Text { contents } if !found_article => {
                    fallback.push_str(&contents.borrow());
                    fallback.push(' ');
                }
                _ => {}
            }
            pending.extend(
                node.children
                    .borrow()
                    .iter()
                    .rev()
                    .map(|child| (child.clone(), in_article)),
            );
        }
        let extract = if found_article { article } else { fallback };
        let extract = extract
            .replace(
                ['\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}'],
                "",
            )
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if extract.is_empty() {
            return Err(Error::new(ErrorKind::InvalidData, "no visible news text"));
        }
        Ok(NormalizedFeedRecord {
            raw,
            data: (self.0, extract),
        })
    }
}

fn attr<'a>(attrs: &'a [Attribute], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|attribute| &*attribute.name.local == name)
        .map(|attribute| attribute.value.as_ref())
}

fn excluded(name: &str, attrs: &[Attribute]) -> bool {
    matches!(
        name,
        "head"
            | "script"
            | "style"
            | "template"
            | "noscript"
            | "nav"
            | "footer"
            | "aside"
            | "iframe"
            | "svg"
            | "form"
    ) || ["hidden", "inert"]
        .iter()
        .any(|name| attr(attrs, name).is_some())
        || attr(attrs, "aria-hidden").is_some_and(|v| v.eq_ignore_ascii_case("true"))
        || attr(attrs, "class").is_some_and(|classes| {
            classes.split_ascii_whitespace().any(|class| {
                matches!(
                    class.to_ascii_lowercase().as_str(),
                    "ad" | "ads"
                        | "advertisement"
                        | "paywall"
                        | "sponsored"
                        | "sr-only"
                        | "visually-hidden"
                )
            })
        })
        || attr(attrs, "style").is_some_and(|style| {
            style.split(';').any(|declaration| {
                let normalized: String = declaration
                    .chars()
                    .filter(|c| !c.is_ascii_whitespace())
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                matches!(
                    normalized.strip_suffix("!important").unwrap_or(&normalized),
                    "display:none"
                        | "visibility:hidden"
                        | "visibility:collapse"
                        | "content-visibility:hidden"
                        | "opacity:0"
                )
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use trader_pit_store::{DocumentTimestamps, UtcTimestampNs};

    fn raw(bytes: &[u8]) -> RawFeedRecord<'_> {
        let epoch = UtcTimestampNs::from_unix_nanos(0);
        RawFeedRecord {
            bytes,
            timestamps: DocumentTimestamps {
                event_period_end: epoch,
                published_or_accepted_at: epoch,
                ingested_at: epoch,
            },
        }
    }

    #[test]
    fn extracts_visible_article_text_without_changing_original_bytes() {
        let input = br#"<article hidden>Wrong story</article><article><h1>Net sales</h1>
           <p>Rose&nbsp;10% &amp; held</p><p>Ce&#x200B;nta</p>
           <script>scriptText</script><div class="ad">adText</div>
           <div style="DISPLAY: none !important">hiddenText</div>
           <span aria-hidden="true">ariaText</span><aside>sidebar</aside></article>"#;
        let normalized = NewsNormalizer(NewsSource::Finnhub)
            .normalize(raw(input), ())
            .unwrap();
        assert_eq!(normalized.raw.bytes, input);
        assert_eq!(
            normalized.data,
            (
                NewsSource::Finnhub,
                "Net sales Rose 10% & held Centa".into()
            )
        );
    }

    #[test]
    fn rejects_missing_visible_text_and_invalid_utf8() {
        let normalizer = NewsNormalizer(NewsSource::Tiingo);
        assert!(normalizer.normalize(raw(b"<p hidden>no</p>"), ()).is_err());
        assert!(normalizer.normalize(raw(&[0xff]), ()).is_err());
    }
}
