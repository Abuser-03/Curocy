//! Чистые функции: сравнение коэффициентов и PDF-отчёт. Без I/O.

pub mod pdf;

use crate::models::*;
use std::collections::HashMap;


#[allow(clippy::too_many_arguments)]
pub fn build_comparison(
    event: Event,
    bookmakers: Vec<BookmakerRef>,
    markets: Vec<Market>,
    outcomes: Vec<Outcome>,
    latest_odds: Vec<Odds>,
    sources: Vec<EventSource>,
    max_age_seconds: i64,
    now: chrono::DateTime<chrono::Utc>,
) -> EventComparison {
    let mut market_comparisons = Vec::new();

    for market in markets {
        let market_outcomes: Vec<&Outcome> = outcomes
            .iter()
            .filter(|o| o.market_id == market.id)
            .collect();
        let mut outcome_comparisons = Vec::new();

        for outcome in market_outcomes {
            let outcome_odds: Vec<&Odds> = latest_odds
                .iter()
                .filter(|o| o.outcome_id == outcome.id)
                .collect();
            let mut prices = HashMap::new();
            let mut best: Option<BestPrice> = None;

            for odds in outcome_odds {
                let age = (now - odds.collected_at).num_seconds();
                let source = sources.iter().find(|s| s.bookmaker_id == odds.bookmaker_id);
                let event_url = source.map(|s| s.external_url.clone());

                prices.insert(
                    odds.bookmaker_id,
                    BookmakerPrice {
                        value: odds.value,
                        collected_at: odds.collected_at,
                        age_seconds: age,
                        is_available: odds.is_available,
                        event_url,
                    },
                );

                // Лучший коэффициент: только доступный и не старше max_age
                if odds.is_available && age <= max_age_seconds {
                    let is_better = best.as_ref().is_none_or(|b| odds.value > b.value);
                    if is_better {
                        best = Some(BestPrice {
                            bookmaker_id: odds.bookmaker_id,
                            value: odds.value,
                        });
                    }
                }
            }

            outcome_comparisons.push(OutcomeComparison {
                outcome_id: outcome.id,
                code: outcome.code.clone(),
                prices,
                best,
            });
        }

        market_comparisons.push(MarketComparison {
            market_id: market.id,
            market_type: market.market_type.clone(),
            period: market.period.clone(),
            line: market.line,
            outcomes: outcome_comparisons,
        });
    }

    EventComparison {
        event,
        generated_at: now,
        bookmakers,
        markets: market_comparisons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use uuid::Uuid;

    fn sample_event(now: chrono::DateTime<chrono::Utc>) -> Event {
        Event {
            id: Uuid::new_v4(),
            created_at: now,
            sport_id: 1,
            tournament_name: "РПЛ".into(),
            home_team_name: "Спартак".into(),
            away_team_name: "Зенит".into(),
            tournament_id: 1,
            home_team_id: 1,
            away_team_id: 2,
            start_time: now + Duration::hours(1),
            status: "scheduled".into(),
            sources: vec![],
        }
    }

    #[test]
    fn outcomes_are_grouped_by_their_market() {
        let now = chrono::Utc::now();
        let event = sample_event(now);
        let market_a = Market {
            id: Uuid::new_v4(),
            event_id: event.id,
            market_type: "1x2".into(),
            period: "regular".into(),
            line: None,
            outcomes: vec![],
        };
        let market_b = Market {
            id: Uuid::new_v4(),
            event_id: event.id,
            market_type: "total".into(),
            period: "regular".into(),
            line: Some(2.5),
            outcomes: vec![],
        };
        let outcome_a = Outcome {
            id: Uuid::new_v4(),
            market_id: market_a.id,
            code: "1".into(),
        };
        let outcome_b = Outcome {
            id: Uuid::new_v4(),
            market_id: market_b.id,
            code: "over".into(),
        };

        let result = build_comparison(
            event,
            vec![],
            vec![market_a, market_b],
            vec![outcome_a.clone(), outcome_b.clone()],
            vec![],
            vec![],
            300,
            now,
        );

        assert_eq!(result.markets.len(), 2);
        assert_eq!(result.markets[0].outcomes.len(), 1);
        assert_eq!(result.markets[0].outcomes[0].outcome_id, outcome_a.id);
        assert_eq!(result.markets[1].outcomes.len(), 1);
        assert_eq!(result.markets[1].outcomes[0].outcome_id, outcome_b.id);
    }

    #[test]
    fn best_price_ignores_stale_and_unavailable_odds() {
        let now = chrono::Utc::now();
        let event = sample_event(now);
        let market = Market {
            id: Uuid::new_v4(),
            event_id: event.id,
            market_type: "1x2".into(),
            period: "regular".into(),
            line: None,
            outcomes: vec![],
        };
        let outcome = Outcome {
            id: Uuid::new_v4(),
            market_id: market.id,
            code: "1".into(),
        };
        let fresh_bookie = Uuid::new_v4();
        let stale_bookie = Uuid::new_v4();
        let unavailable_bookie = Uuid::new_v4();

        let odds = vec![
            Odds {
                id: 1,
                outcome_id: outcome.id,
                bookmaker_id: fresh_bookie,
                value: 1.85,
                collected_at: now - Duration::seconds(10),
                is_available: true,
            },
            Odds {
                id: 2,
                outcome_id: outcome.id,
                bookmaker_id: stale_bookie,
                value: 9.99,
                collected_at: now - Duration::seconds(600),
                is_available: true,
            },
            Odds {
                id: 3,
                outcome_id: outcome.id,
                bookmaker_id: unavailable_bookie,
                value: 8.0,
                collected_at: now - Duration::seconds(5),
                is_available: false,
            },
        ];
        let sources = vec![EventSource {
            bookmaker_id: fresh_bookie,
            external_name: "Спартак — Зенит".into(),
            external_url: "https://example.test/event".into(),
            last_seen_at: now,
        }];
        let bookmakers = vec![BookmakerRef {
            id: fresh_bookie,
            name: "FreshBK".into(),
        }];

        let result = build_comparison(
            event,
            bookmakers,
            vec![market],
            vec![outcome.clone()],
            odds,
            sources,
            300,
            now,
        );

        let outcome_result = &result.markets[0].outcomes[0];
        assert_eq!(outcome_result.prices.len(), 3);
        let best = outcome_result
            .best
            .as_ref()
            .expect("лучший коэффициент есть");
        assert_eq!(best.bookmaker_id, fresh_bookie);
        assert_eq!(best.value, 1.85);
        assert_eq!(
            outcome_result.prices[&fresh_bookie].event_url.as_deref(),
            Some("https://example.test/event")
        );
        assert_eq!(outcome_result.prices[&fresh_bookie].age_seconds, 10);
    }
}
