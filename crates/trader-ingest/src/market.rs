//! Offline normalization of US equities market metadata, not an order-hours policy.

use jiff::{
    Timestamp,
    civil::{Date, Time, Weekday, time},
    tz::TimeZone,
};
use trader_pit_store::UtcTimestampNs;

const TRF_ROLLOVER: Time = time(20, 0, 0, 0);
const SIP_ROLLOVER: Time = time(21, 0, 0, 0);

/// Session windows for one trading date, provided by the venue calendar.
#[derive(Debug, Clone, Copy)]
pub struct TradingDay {
    pub pre_open: Time,
    pub regular_open: Time,
    pub regular_close: Time,
    pub post_close: Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedVenue {
    Ats,
    Nms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    OvernightAts,
    OvernightNms,
    Pre,
    Regular,
    Post,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionTag {
    pub session: Session,
    pub trf_date: Date,
    pub sip_date: Date,
}

pub struct SessionTagger {
    eastern: TimeZone,
}

impl SessionTagger {
    pub fn new() -> Result<Self, jiff::Error> {
        Ok(Self {
            eastern: TimeZone::get("America/New_York")?,
        })
    }

    /// The calendar returns no day for holidays and weekends. Dates are tagged
    /// independently of whether that venue is open at the timestamp.
    pub fn tag(
        &self,
        at: UtcTimestampNs,
        venue: FeedVenue,
        calendar: impl Fn(Date) -> Option<TradingDay>,
    ) -> Result<SessionTag, jiff::Error> {
        let eastern =
            Timestamp::from_nanosecond(i128::from(at.unix_nanos()))?.to_zoned(self.eastern.clone());
        let date = eastern.date();
        let wall = eastern.time();
        let tomorrow = date.tomorrow()?;
        let overnight = match venue {
            FeedVenue::Ats => Session::OvernightAts,
            FeedVenue::Nms => Session::OvernightNms,
        };
        let evening = matches!(
            date.weekday(),
            Weekday::Sunday
                | Weekday::Monday
                | Weekday::Tuesday
                | Weekday::Wednesday
                | Weekday::Thursday
        ) && calendar(tomorrow).is_some();
        let session = if wall >= SIP_ROLLOVER {
            if evening { overnight } else { Session::Closed }
        } else if wall >= TRF_ROLLOVER {
            if evening && date.weekday() != Weekday::Sunday && venue == FeedVenue::Ats {
                overnight
            } else {
                Session::Closed
            }
        } else if let Some(day) = calendar(date) {
            if wall < day.pre_open {
                overnight
            } else if wall < day.regular_open {
                Session::Pre
            } else if wall < day.regular_close {
                Session::Regular
            } else if wall < day.post_close {
                Session::Post
            } else {
                Session::Closed
            }
        } else {
            Session::Closed
        };
        Ok(SessionTag {
            session,
            trf_date: if evening && wall >= TRF_ROLLOVER {
                tomorrow
            } else {
                date
            },
            sip_date: if evening && wall >= SIP_ROLLOVER {
                tomorrow
            } else {
                date
            },
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaleCondition {
    RegularEligible,
    FormT,
    FormU,
    OtherIneligible,
}

impl SaleCondition {
    pub fn updates_regular_ohlc(self, session: Session) -> bool {
        session == Session::Regular && self == Self::RegularEligible
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halt {
    Clear,
    Regulatory,
    CorporateAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceBand {
    Normal,
    GStatic,
    HZeroed,
}

/// Per-instrument state from ordered feed updates. Absence of an update leaves
/// the last known value intact; an explicit clear update resets it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MarketState {
    pub halt: Option<Halt>,
    pub ssr: Option<bool>,
    pub price_band: Option<PriceBand>,
}

impl MarketState {
    pub fn apply(&mut self, update: Self) {
        self.halt = update.halt.or(self.halt);
        self.ssr = update.ssr.or(self.ssr);
        self.price_band = update.price_band.or(self.price_band);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn tag(utc: &str, venue: FeedVenue) -> SessionTag {
        let ns = utc.parse::<Timestamp>().unwrap().as_nanosecond();
        SessionTagger::new()
            .unwrap()
            .tag(
                UtcTimestampNs::from_unix_nanos(ns.try_into().unwrap()),
                venue,
                |day| {
                    (!matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday)
                        && day != date(2026, 12, 25))
                    .then_some(TradingDay {
                        pre_open: time(4, 0, 0, 0),
                        regular_open: time(9, 30, 0, 0),
                        regular_close: time(
                            if day == date(2026, 12, 24) { 13 } else { 16 },
                            0,
                            0,
                            0,
                        ),
                        post_close: time(20, 0, 0, 0),
                    })
                },
            )
            .unwrap()
    }

    #[test]
    fn rolls_trf_and_sip_dates_at_distinct_eastern_boundaries() {
        use FeedVenue::{Ats, Nms};
        let day = date(2026, 12, 21);
        let next = date(2026, 12, 22);
        for (utc, venue, session, trf_date, sip_date) in [
            (
                "2026-12-22T00:59:59.999999999Z",
                Nms,
                Session::Post,
                day,
                day,
            ),
            ("2026-12-22T01:00:00Z", Nms, Session::Closed, next, day),
            (
                "2026-12-22T01:00:00Z",
                Ats,
                Session::OvernightAts,
                next,
                day,
            ),
            (
                "2026-12-22T01:59:59.999999999Z",
                Nms,
                Session::Closed,
                next,
                day,
            ),
            (
                "2026-12-22T02:00:00Z",
                Nms,
                Session::OvernightNms,
                next,
                next,
            ),
        ] {
            assert_eq!(
                tag(utc, venue),
                SessionTag {
                    session,
                    trf_date,
                    sip_date
                }
            );
        }
    }

    #[test]
    fn honors_calendar_closures_and_eastern_daylight_offset() {
        assert_eq!(
            tag("2026-12-24T18:00:00Z", FeedVenue::Nms).session,
            Session::Post
        );
        assert_eq!(
            tag("2026-12-25T02:00:00Z", FeedVenue::Nms).session,
            Session::Closed
        );
        assert_eq!(
            tag("2027-07-12T13:29:59.999999999Z", FeedVenue::Nms).session,
            Session::Pre
        );
        assert_eq!(
            tag("2027-07-12T13:30:00Z", FeedVenue::Nms).session,
            Session::Regular
        );
    }

    #[test]
    fn excludes_form_t_and_u_from_regular_ohlc_even_with_regular_clock() {
        use SaleCondition::{FormT, FormU, RegularEligible};
        let prices: Vec<_> = [
            (100, RegularEligible, Session::Regular),
            (500, FormT, Session::Regular),
            (10, FormU, Session::Regular),
            (120, RegularEligible, Session::Regular),
            (300, RegularEligible, Session::Post),
        ]
        .into_iter()
        .filter_map(|(price, condition, session)| {
            condition.updates_regular_ohlc(session).then_some(price)
        })
        .collect();
        assert_eq!(prices, [100, 120]);
    }

    #[test]
    fn retains_halt_and_ssr_until_explicit_feed_updates() {
        let mut state = MarketState::default();
        state.apply(MarketState {
            halt: Some(Halt::CorporateAction),
            ssr: Some(true),
            price_band: Some(PriceBand::GStatic),
        });
        state.apply(MarketState {
            price_band: Some(PriceBand::HZeroed),
            ..MarketState::default()
        });
        assert_eq!(state.halt, Some(Halt::CorporateAction));
        assert_eq!(state.ssr, Some(true));
        assert_eq!(state.price_band, Some(PriceBand::HZeroed));
        state.apply(MarketState {
            halt: Some(Halt::Clear),
            ssr: Some(false),
            ..MarketState::default()
        });
        assert_eq!(state.halt, Some(Halt::Clear));
        assert_eq!(state.ssr, Some(false));
    }
}
