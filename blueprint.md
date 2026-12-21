# **Pure-Rust Agentic Trading System Master Plan: Combining NautilusTrader v2 and TradingAgents Patterns**

You **can** build this system in **pure Rust** as of December 2026, and doing so is a sound architectural choice—provided you **do not** merge the two repositories as peers  
1  
. **NautilusTrader** has reached its Rust-native v2 generation (2.0.0rc11 released December 14, 2026, alongside standalone crates on crates.io including nautilus-trader v0.66.0, nautilus-data v0.67.0, and nautilus-indicators v0.69.0) and supports pure-Rust backtesting, sandbox simulation, and live trading without Python  
2  
. **TradingAgents**, by contrast, should **not** be ported verbatim into your execution path or treated as a trading bot: it ships with no broker integration, lacks independently replicated alpha, has a documented history of look-ahead bugs, and in **v1.0** (released November 24, 2026\) pivoted away from a simulated trading firm (v0.7.1 and earlier) toward an agentic finance research terminal—described in a late-2026 review as explicitly stating that it "researches and answers; it does not place trades"  
3  
.  
The recommended blueprint is a **two-plane pure-Rust architecture** inside a single Cargo workspace. **Plane A (Execution Plane)** uses NautilusTrader's deterministic, event-driven Rust crates (nautilus-backtest, nautilus-live, nautilus-indicators, nautilus-risk, nautilus-execution) to own market data, indicator state, strategy fusion, hard risk controls, reconciliation, and audit logging  
2  
. **Plane B (Agentic Research Plane)** runs out-of-band as an async Tokio daemon built with rig (rig-core, a typed multi-provider LLM library) and rmcp (the official Rust SDK for the Model Context Protocol)  
12  
, borrowing only TradingAgents' validated workflow patterns: parallel specialist analysts, bounded bull/bear adversarial debate, tiered model routing, Markdown research skills, citation tracking, and date-ordered outcome logging  
3  
. Plane B holds no broker credentials and never blocks Plane A; it publishes schema-validated, HMAC-signed ResearchSignalV1 events into NautilusTrader over Redis Streams  
15  
.  
Three late-2026 platform and regulatory shifts also invalidate assumptions common in older guides and both upstream repositories: **Polygon.io rebranded to Massive.com** on October 30, 2025, while **neither Alpaca nor Massive is an official NautilusTrader adapter**  
16  
; **FINRA eliminated the Pattern Day Trader (PDT) rule and \$25,000 minimum** effective June 4, 2026, replacing them with Rule 4210 Intraday Margin Standards  
19  
; and **US equities began 23/5 overnight exchange trading on December 6, 2026**, introducing split trade-date rollovers and overnight price-band states  
22  
. Because NautilusTrader's Rust crate APIs remain under active development  
2  
and TradingAgents carries no independent profitability proof  
24  
, every phase below sequences deterministic infrastructure, point-in-time hygiene, and shadow-mode verification ahead of live capital (roughly 13 weeks to canary launch and 19+ weeks through the 30-trading-day scaling gate).

## **1\. Critical Audit and Corrections: NautilusTrader and TradingAgents**

### **NautilusTrader v2 Verification and Pure-Rust Realities**

NautilusTrader's multi-year port from Cython to a Rust \+ PyO3 core passed its cutover gate in 2026\. Legacy Cython v1 ended with 1.231.0, moved to the develop\_v1 branch for roughly three months of critical security backports before freezing, while RELEASES.md removed Python 3.12 support in the October 15, 2026 release (retaining Python 3.13 and 3.14) and v2 release candidates reached 2.0.0rc11 on December 14, 2026  
1  
. According to the v2 roadmap RFC (\#4042), pure-Rust trading binaries are now a first-class workload, with early measurements showing roughly 3× higher message throughput than the legacy Cython core and native i128/u128 support removing the MSVC \_\_int128 Windows blocker  
1  
.  
A coding agent relying on older tutorials will encounter three build and runtime traps upfront. First, **crates.io versioning differs from PyPI**: the monorepo/Python line uses 2.0.0rc11, whereas standalone Rust crates publish independently at 0.x semver—nautilus-trader v0.66.0 (MSRV v1.99.0), nautilus-data v0.67.0 (Rust 2024 edition), and nautilus-indicators v0.69.0 (MSRV v1.100.0)—with MSRV generally tracking the latest stable Rust compiler  
4  
. Never request nautilus-trader \= "2.0.0" or assume every nautilus-\* crate shares an identical minor version number. Second, **default integer precision differs between languages**: official Python wheels default to 128-bit high-precision mode (documented in a third-party guide as supporting up to 16 decimal places), whereas pure-Rust crates default to 64-bit standard precision (up to 9 decimal places)  
2  
. Any crypto or fractional-asset build requiring more than 9 decimal places must enable the high-precision feature flag uniformly across every nautilus-\* crate  
2  
. Third, nautilus-backtest **replay is strictly synchronous**: its pre-commit check-tokio-usage hook rejects direct Tokio dependencies in regular dependencies (Tokio enters only indirectly via streaming or nautilus-persistence), so you must keep async HTTP and LLM calls completely out of DataActor replay paths  
28  
.  
Three additional caveats govern live deployment and venue selection. Official documentation warns that **Rust API signatures and trait bounds remain under active development** between releases, and while the Controller runtime exists in Rust, its supported registration path (importable controller configs) is Python-only—so pure-Rust dynamic orchestration should use actors and MessageBus signals directly  
2  
. In simulation, **default backtest settings are optimistic**: touched limit orders become eligible to fill with no probabilistic one-tick L1 slippage, liquidity consumption tracking is disabled by default, and static latency delays require empirical calibration  
29  
. Finally, verify **adapter coverage and 2026 venue migrations**: official adapters in ADAPTERS.md cover 19 integrations (Aperiodic, Architect AX, Betfair, Binance, Blockchain, Bybit, Coinbase, Databento, Deribit, Derive, dYdX, Hyperliquid, Interactive Brokers, Kalshi, Kraken, Lighter, OKX, Polymarket, and Tardis, with BitMEX additionally listed on PyPI)  
17  
, while **Alpaca and Massive (formerly Polygon.io) are absent** and would require custom Rust REST/WebSocket adapters  
17  
. Two crypto venue updates warrant pinning checks: Polymarket announced CTF Exchange V2 on April 6, 2026 (tracked in issue \#3844), and Kraken published a November 12, 2026 Unified WS for Futures migration (issue \#5686)  
30  
. Note that while RELEASES.md reported Python \[ib\] extras unavailable on newer Python releases due to upstream nautilus-ibapi compatibility (citing availability on Python 3.12–3.13), pure Rust bypasses Python packaging entirely via nautilus-interactive-brokers, which wraps the ibapi client  
25  
.

### **TradingAgents Audit: The v1.0 Pivot, Evidence Gaps, and Failure Modes**

TauricResearch/TradingAgents (Apache-2.0; paper arXiv:2412.20138v7, submitted December 28, 2024 and revised June 3, 2025; \~121,078 stars on November 7, 2026 and \~125.8k in a late-November video summary) popularized a LangGraph multi-agent desk with four analysts, a bull/bear debate, a trader, a risk team, and a portfolio manager  
8  
. Through 2026 it shipped rapid iterations—structured outputs and checkpoint resume (v0.2.4, April), grounded sentiment and path-traversal hardening (v0.2.5, May), parallel analysts and max\_tool\_rounds capping (v0.5.0, September 28), per-tier provider routing and HTML reports (October 3 release), ChatGPT subscription sign-in (v0.7.0, October 16), and date/settlement bug fixes (v0.7.1, October 27)—before **v1.0 on November 24, 2026** repositioned it around agentic finance research with 16 built-in Markdown research skills, plan mode, figure citations, and subsequent v1.0.x updates for Tauric API 2.x, request deduplication, and "not yet published vs. missing" error semantics  
9  
. When mining upstream designs, inspect v0.7.1 for the structured debate and settlement workflow and the v1.0.x line for Markdown skill specs, citations, deduplication, and publication-status handling  
9  
.  
Five empirical and engineering limitations argue strongly against running TradingAgents directly for real-money decisions. First, **trading edge remains unproven and historical LLM backtests suffer memorization bias**: the paper's headline backtest (January 1 to March 29, 2024\) reports AAPL returning 26.62% (Sharpe 8.21), GOOGL Sharpe 6.39, and AMZN Sharpe 5.60, yet even the authors attribute the unusually high Sharpe ratios partly to few pullbacks in that short window  
10  
. Secondary reviews note the README disclaims replicable returns and offers no independent replication  
3  
, while one engineering team's backtest (whitebirchio/trader\#106) reported that insider-buying and earnings-reaction signals failed to beat VTI on its tradable universe  
3  
. Worse, pre-training memorization of historical prices and earnings inflates retrospective LLM backtest results unless addressed by unlearning methods or strictly post-cutoff forward evaluation (arXiv:2512.06607v1)  
38  
.  
Second, **point-in-time (PIT) look-ahead leakage is a recurring bug class**: TradingAgents repeatedly patched look-ahead leaks across FRED, Alpha Vantage, social sentiment, the memory log, and SEC EDGAR—including bug \#1488 in v0.7.1, where an unpadded model-generated date like 2024-7-5 compared as later than post-run filings and leaked future SEC data  
3  
. Tauric Research's own data-foundations report describes enforcing an information cutoff via web search providers as "a surprisingly challenging problem" because search snippets surface post-cutoff events  
39  
.  
Third, **token cost and latency multiply across agent loops without published baselines**: neither the paper nor the README reports token consumption per run  
10  
. A code count cited by consultance.ai (referencing devpik.com) found at least 15 model calls per decision in v0.7.0 under default settings (13 on the quick tier)  
10  
, while GitHub issue \#291 documented 6,000–7,000 tokens consumed by just the top-5 raw news articles due to ads, disclaimers, and long boilerplate paragraphs  
40  
. Meanwhile, the v0.7.0 consumer ChatGPT plan login disables temperature and max\_tokens controls and runs into plan usage limits during automated sweeps  
10  
.  
Fourth, **several default dependencies duplicate or weaken a Rust stack**: yfinance defaults are intended for personal and research use rather than contractual SLA-backed live feeds  
10  
; Python stockstats indicators  
41  
duplicate NautilusTrader's bounded Rust circular-buffer indicators  
6  
; and legacy ChromaDB-based FinancialSituationMemory  
42  
has increasingly given way in ecosystem forks to lighter BM25 retrieval  
43  
and persistent date-ordered decision logs  
36  
.  
Fifth, **adversarial security and flash-crash robustness are absent from academic designs**: the FARSIGHT Systematization of Knowledge (arXiv:2609.19705v3, revised October 25, 2026\) assessed 15 academic financial LLM trading schemes and inspected 7 open-source codebases  
45  
. Although per-system rating rows for TradingAgents specifically were not accessible in reviewed excerpts, aggregate findings are sobering: 80% failed at least one of four robustness metrics (crash foresight, shock reaction, loss containment, and recovery) and 100% exhibited at least one security weakness, with indirect prompt injection still succeeding against GPT-5-class, Claude 4.x, and Gemini 3.x models  
48  
. Across all 15 schemes, none described a deterministic halt that skips LLM inference or combined source provenance with cross-source corroboration  
45  
. Notably, a parallel LLM grader disagreed with human experts on 53% of metric-level judgments, reinforcing that automated LLM self-evaluation cannot sign off on trading safety  
48  
.

### **Keep, Replace, or Drop Decision Matrix**

| Subsystem | Upstream Origin | Verdict | Correct Pure-Rust Implementation | Primary Rationale |
| :---- | :---- | :---- | :---- | :---- |
| Event engine, cache, backtest & live execution | NautilusTrader v2 (crates/) | **Keep** | nautilus-backtest, nautilus-live, nautilus-execution, nautilus-portfolio 5 | Single-engine research-to-live parity, nanosecond timestamps, reconciliation 28 |
| Technical indicators | TradingAgents (stockstats) vs. Nautilus | **Replace** | nautilus-indicators (Rust circular buffers) 6 | Bounded memory, zero Python drift, exact live/backtest parity 6 |
| Multi-agent orchestration graph | TradingAgents (LangGraph Python) | **Replace** | Custom typed Rust DAG runner \+ rig (rig-core) 12 | Eliminates Python runtime; lower framework overhead in developer benchmarks 52 |
| Parallel specialist analysts | TradingAgents v0.5.0\+ | **Keep (Pattern)** | Concurrent Tokio JoinSet tasks with strict JSON outputs 9 | Phase duration bounded by slowest analyst; isolates tools and prompts 9 |
| Bounded Bull/Bear debate | TradingAgents paper/v0.7.1 | **Keep (Pattern)** | 1–2 round structured debate with explicit invalidation rules 3 | Counters confirmation bias without unbounded call fan-out 3 |
| Tiered model routing & skills | TradingAgents Oct 2026 / v1.0.x | **Keep (Pattern)** | Fast/cheap tier for analysts/debaters; stronger tier for Manager; SHA-hashed Markdown skills 3 | Reduces inference cost while keeping thesis methods auditable 3 |
| LLM Risk Team / PM veto | TradingAgents paper | **Drop** | Deterministic owner-set Rust trader-risk \+ nautilus-risk \+ circuit breakers 3 | Probabilistic LLMs cannot enforce hard loss/margin invariants or flash-crash halts 3 |
| Tool & external data bridge | TradingAgents Python dataflows | **Replace** | rmcp (official Rust MCP SDK) \+ typed Rust HTTP clients with token buckets 12 | Schema safety, timeouts, async handleId, unified rate limiting 53 |
| Long-term agent memory | ChromaDB (FinancialSituationMemory) | **Replace** | PostgreSQL \+ Tantivy/FTS BM25 date-ordered decision log 36 | Drops vector-DB complexity; enforces deterministic decision\_date \<= as\_of queries 36 |
| Market data & news feeds | yfinance, StockTwits, Reddit | **Drop** | Licensed APIs (Databento, Massive, Alpaca, EDGAR, Finnhub/Benzinga) 3 | PIT timestamps, SLA reliability, reduced noise/look-ahead risk 3 |
| Broker / live order authority | TradingAgents (none) | **Keep (Nautilus)** | NautilusTrader official adapters (or custom Rust adapter if needed) 17 | LLMs remain advisory only; Rust strategy/risk owns all order creation |
| Reproducibility & citations | TradingAgents v0.5.0/v1.0.x | **Keep (Pattern)** | run\_settings, prompt hashes, pointer\_ids, deduplication in Postgres 9 | Enables post-hoc audit, cost attribution, and injection forensics |

*Benchmark caveat:* A community developer blog comparing Rust and Python agent frameworks on a parquet-parsing workload reported 4 ms initialization for AutoAgents versus 63 ms for LangGraph and 62 ms for LangChain, AutoAgents P95 latency of 9,652 ms versus 16,891 ms for LangGraph, 4.97 rps throughput versus 2.70 rps for LangGraph, and 24.3% CPU usage for Rig versus 64.0% for LangChain  
52  
. Treat those figures as indicative single-task observations rather than standardized cross-framework benchmarks; remote LLM API latency still dominates total wall-clock runtime  
52  
.

## **2\. Target Reference Architecture: Two-Plane Pure-Rust System**

Your system enforces a **hard OS-process and privilege boundary** between fast deterministic execution (**Plane A**) and slow probabilistic research (**Plane B**). Only **one** LiveNode **exists per process**  
51  
, and Plane B holds **zero exchange API keys, zero order-signing keys, and no write path** to execution state. Signals cross planes strictly through durable, bounded **Redis Streams** wired into NautilusTrader's external MessageBus, while historical market data and PIT filings reside in **Parquet (**ParquetDataCatalog **/ DataFusion)** and **PostgreSQL**  
15  
.  
To support **many kinds of feeds, signals, strategies, indicators, and news** cleanly as the system grows, define three pluggable contracts: (1) a FeedNormalizer trait in trader-ingest that converts any REST, WebSocket, or file source into immutable, three-timestamp PIT records (raw bytes, sanitized extract, UTC published\_ts\_ns, ingested\_ts\_ns); (2) a versioned signal-envelope registry (ResearchSignalV1, plus future QuantAlphaSignalV1 or MacroRegimeSignalV1 types) decoded via registered handlers on the MessageBus  
15  
; and (3) independent NautilusTrader Strategy and ExecutionAlgorithm structs in trader-strategy, each subscribing only to the instruments, nautilus-indicators pipelines, SyntheticInstrument formulas, and signal topics it needs  
2  
. Adding a new data vendor, news source, or indicator then requires one isolated module rather than rewriting strategies or risk gates.

### **End-to-End Data-to-Action Pipeline**

| Stage | Plane / Crate | Trigger & Latency Target | Core Processing & Invariants | Output Contract |
| :---- | :---- | :---- | :---- | :---- |
| 1\. Raw Feed Ingestion | Plane B / trader-ingest | Continuous WS \+ polled REST (ms–s) | Shared token-bucket limiters; mandatory SEC User-Agent; separate NMS vs. ATS feeds; venue-ID \+ sequence deduplication 53 | Immutable raw payload \+ ingested\_ts\_ns (UTC) 57 |
| 2\. PIT Archive & Hygiene | Plane B / trader-pit-store | Sync write before publish | Strips ads/HTML/disclaimers (curbing \#291 token bloat); records period\_end, published\_or\_accepted\_ts\_ns, ingested\_ts\_ns; Arrow Timestamp(Nanosecond, UTC) 40 | Content-addressed PointerId handle \+ cleaned extract 54 |
| 3\. Deterministic Features | Plane A / nautilus-indicators | Tick / bar close (µs) | Circular-buffer indicators (EMA, RSI, ATR, spread, book imbalance); tracks halt, SSR, LULD G/H, session state 6 | Feature snapshot \+ market regime flags |
| 4\. Deterministic Triage Gate | Plane B / trader-agents | Event / schedule (ms) | **Zero-LLM circuit breaker:** skips inference on halts, stale quotes, corporate-action pauses, wide spreads, spend caps, or non-material deltas 45 | SKIP(reason) or DispatchPacket with PointerIds |
| 5\. Parallel Specialist Analysts | Plane B / trader-agents | Dispatched events (s) | Concurrent Fundamentals, Macro, Catalyst/News, and Technical-Context analysts via rig (quick tier) \+ rmcp; max\_tool\_rounds cap; explicit terminal states (SUCCESS, NOT\_YET\_PUBLISHED, NO\_DATA, FAILED) 9 | 4 strict-JSON analyst memos with pointer\_ids |
| 6\. Bounded Adversarial Debate | Plane B / trader-agents | Post-analysts (s) | 1–2 rounds max (max\_debate\_rounds); Bull and Bear argue strictly from cited PointerIds; external text fenced in untrusted-data delimiters 3 | Balanced argument matrix \+ explicit kill conditions |
| 7\. Synthesis & Corroboration | Plane B / trader-agents | Post-debate (s) | Stronger-tier Manager emits directional bias, horizon, invalidations; deterministic Rust validator checks ≥2 independent source classes and valid citations 3 | HMAC-signed ResearchSignalV1 JSON envelope |
| 8\. Strategy Fusion | Plane A / trader-strategy | MessageBus ingress (µs–ms) | Nautilus Strategy combines deterministic quant alphas \+ indicators with fresh, non-expired ResearchSignalV1 (expired \= neutral) | Candidate order intent (never direct venue call) |
| 9\. Deterministic Risk & Compliance | Plane A / trader-risk | Pre-order (µs) | Hard owner-set rules: intraday margin excess, Reg T limit, 23/5 limit-only check, max notional/position/daily loss, kill switch, throttle, spread ceiling 3 | ALLOW or REJECT(code) \+ immutable audit row |
| 10\. Execution & Reconciliation | Plane A / nautilus-live | Real-time async | Adapter routing, RetainUnresolved recovery, periodic open/in-flight/position checks, EXTERNAL claim attribution 51 | Venue fills \+ reconciled cache state |
| 11\. Ledger & Post-Close Settlement | Plane B / trader-ledger | Fill events \+ final close | Wallet-by-wallet tax-lot ledger (1099-DA ready); settles ResearchSignalV1 strictly on final session close after decision\_date across holidays 36 | Brier/hit-rate scores, cost-per-decision, tax CSV |

### **Multi-Feed, Data, and News Selection Matrix (December 2026\)**

Select data vendors by asset class and PIT fidelity rather than mirroring TradingAgents' yfinance defaults  
10  
. All paid prices below are published **individual, non-professional** list prices; redistribution or commercial use requires separate enterprise licensing  
68  
.

| Provider | Role / Data Types | December 2026 Pricing & Rate Limits | Official Nautilus Adapter? | Verified Gotchas & Licensing Notes |
| :---- | :---- | :---- | :---- | :---- |
| **Databento** | US Equities, Futures (CME/ICE), OPRA; L1/L2/L3 DBN, Blue Ocean ATS overnight | \$125 free credit; historical pay-per-GB; live **subscription-only** since 2025: Standard **\$199/mo per dataset** (CME Plus \$1,750 / Unlimited \$4,500) 69 | **Yes** (data-only; native Rust DBN decoder) 17 | PIT corporate actions, ISIN/CUSIP/FIGI security master, nanosecond timestamps, 8–9 PM ET Blue Ocean coverage 23 . EQUS.MINI lacks mbo, mbp-10, statistics, status 73 |
| **Interactive Brokers (IBKR)** | Multi-asset execution \+ live/hist data (Equities, Options, Futures, FX) | Brokerage account \+ market-data subscriptions | **Yes** (nautilus-interactive-brokers wraps ibapi) 17 | Pure Rust avoids Python \[ib\] extra incompatibility with newer Python versions 25 |
| **Massive** *(formerly Polygon.io)* | US Stocks (2003+ hist, trades 2010+), Options, Futures (GA May 2026), FX, Crypto, S3 flat files, Benzinga | Stocks: Basic \$0 (5/min, EOD, 2y), Starter \$29 (15m delay, 5y), **Developer \$79** (not \$99), **Advanced \$199/mo** (real-time SIP); Options Adv \+\$199 (\$398 combo); Benzinga \+\$99/mo 55 | **No** (custom Rust REST/WS adapter required) 17 | Rebranded **Oct 30, 2025**; prefer api.massive.com (api.polygon.io still works in parallel) 16 . Annual billing saves 20% 69 . Third-party review (apitube.io) cites \~25 ms WS for Benzinga 75 |
| **Alpaca** | US Equities, Options, Crypto brokerage \+ data (incl. 23/5 overnight) | Free: IEX real-time (200/min) \+ 15m-delayed SIP; **Algo Trader Plus \$99/mo** (real-time SIP \+ OPRA); history from 2016 55 | **No** (custom Rust REST/WS adapter required) 17 | Free IEX covers one exchange and can drift from NBBO 55 . Overnight NMS and ATS feeds remain separate at Dec 6 launch 60 |
| **Crypto Venues** (Binance, Bybit, Coinbase, Kraken, OKX, Deribit, Hyperliquid, dYdX) | Spot, dated futures, perps, options, DEX books | Venue API tiers; Tardis for historical crypto data | **Yes** (official adapters) 17 | Enable high-precision 2 . Check Kraken Nov 12, 2026 Unified WS Futures (\#5686) & Polymarket CTF V2 (\#3844) 30 |
| **SEC EDGAR** | 10-K/10-Q/8-K/13F/Form 4, raw XBRL companyfacts | **\$0**, no key; **10 req/s aggregate** across data.sec.gov \+ www\.sec.gov 53 | No (ingest in trader-ingest) | Mandatory descriptive User-Agent (HTTP 403 without); sustained overrun risks 10-min IP block—pace at \~8 req/s (0.12 s gap) 53 . Key PIT on acceptanceDateTime and merge overlapping XBRL tags (e.g., Apple uses RevenueFromContractWithCustomerExcludingAssessedTax, not Revenues) 53 |
| **Finnhub** | Quotes, 50-symbol WS, 1y news, insiders, earnings calendar, alt data | Free: 60 req/min (30 req/s cap, 29/118 endpoints); Market Data \$49.99/mo (quarterly); Fundamental-1 \$50/mo/market (quarterly); All-in-One \$3,500/mo 71 | No | **No historical OHLC candles on free tier**; free financials are unstandardized "as reported" 71 |
| **FMP** | Filing-aligned statements, ratios, earnings transcripts | Free: 250 calls/day; paid **\$19–\$99/mo billed annually** (up to \$139/mo monthly; transcripts on Ultimate \$99/mo annual) 69 | No | One FMP marketing blog claims "\$19/mo flat unlimited REST/WS" 81 ; verify exact quotas against current pricing docs before subscribing 69 |
| **Tiingo / EODHD / Alpha Vantage** | Low-cost long EOD/intraday history & backup fundamentals | Tiingo: free 50/hr, 1k/day (30+ yrs, 3m news), Power \$30/mo. EODHD: free 20/day, EOD \$19.99 / Intraday \$29.99 / All-in-One \$99.99. Alpha Vantage: free 25/day, Premium \$49.99/mo (75/min) 69 | No | Tiingo is internal-use only; EODHD intraday calls count 5× toward quotas 74 |
| **NewsData.io / Benzinga** | Real-time catalyst headlines & sentiment | Benzinga via Massive \$99/mo; NewsData.io offers a free tier (paid pricing not verified in reviewed docs) 55 | No | Strip ads/boilerplate pre-LLM; retain published\_at \+ canonical URL for corroboration 40 |
| **FRED** | Macro series (rates, CPI, payrolls, yields) | *Terms and rate limits not verified in reviewed docs—confirm directly during Phase 1* | No | Enforce release/vintage PIT filtering to prevent macro revision look-ahead 3 |

For a personal starter build, start with **Databento** (pay-per-GB historical, upgrading to \$199/mo live only when ready) paired with **Interactive Brokers** (official Nautilus adapter) or **one to two crypto venues** (official adapters), supplemented by **free SEC EDGAR**, **Finnhub free** (insiders, earnings calendar, news), and **Tiingo free** (30-year daily sanity checks)  
32  
. Reserve **Benzinga via Massive (\$99/mo)** until a news-catalyst thesis earns its keep in shadow mode  
55  
.

## **3\. 2026 Market-Structure, Regulatory, and Tax Requirements**

Any personal trading system touching US equities or crypto in December 2026 must encode three updated rule regimes rather than copying pre-2026 repository assumptions.

| Domain | Rule / Change (Effective Date) | Key Operational Specifications | Required System Design Change |
| :---- | :---- | :---- | :---- |
| **US Equities Margin** | **FINRA Rule 4210 Intraday Margin** (SR-FINRA-2025-017 / Release 34-105226 approved Apr 14, 2026; Notice 26-10 Apr 20, 2026; **effective Jun 4, 2026**; phase-in ends **Oct 20, 2027**) 19 | Eliminates PDT designation, 4-in-5 trade count, **\$25,000 minimum**, and **4× day-trading buying power** 62 . Standard Reg T applies (\~2× / 50% initial), **\$2,000 minimum equity** for leveraged margin, **25% intraday maintenance margin** (includes 0DTE options). Unsatisfied deficits (15 business days to cure) can trigger a **90-day freeze** 19 . Brokers may enforce real-time blocks *or* end-of-day calculation (E\*TRADE adopted Jun 9, 2026\) 19 | Keep legacy PDT count-limiting behind a per-broker transition flag until Oct 20, 2027; build **real-time intraday margin excess (**IML**) tracking** and block IML\-reducing orders proactively 19 |
| **US Equities Hours** | **23/5 Overnight Trading** (**launched Sun Dec 6, 2026**; Nasdaq & NYSE Arca live Dec 6; 24X, Cboe EDGX, MEMX conditionally approved, with 24X Jan 24, 2027 backstop if SIPs slipped) 22 | Sun 9:00 PM – Fri 8:00 PM ET; **Mon–Thu 8:00–9:00 PM ET NMS pause** (ATSs stay open) 23 . Limit orders only 61 . **Split rollovers:** FINRA TRF & CAT roll at **8:00 PM ET**; SIP rolls at **9:00 PM ET** 23 . UTP LULD values: G (static ±20% band off official close & 7:45 PM round-lot sale) and H (zeroed) 23 . Halts/SSR carry over (republished 8:55 PM ET) 23 . Overnight prints carry **Form T / Form U** (do not update last-sale or daily high/low); official close stays 4:00 PM ET 23 . Nine corporate actions halt **8 PM prior evening – 8 AM next day** 61 | Never reset SSR/halt state at 4:00 AM or 9:30 AM ET 23 . Exclude Form T/U from last-sale OHLC 23 . Enforce limit-only \+ wider spread caps overnight (SEC staff data cited by Alpaca shows Aug 2026 overnight volume rose 359% YoY to 144.6M shares/day, \~37% foreign, yet liquidity stays thinner than RTH) 63 . Track broker NMS-vs-ATS feed separation and watch early-2027 Rule 611 repeal decision 23 |
| **US Crypto Taxation** | **IRS Form 1099-DA & Wallet-by-Wallet Basis** (wallet-by-wallet mandatory since Jan 1, 2025; **2026 sales add broker cost basis for covered assets**) 66 | "Covered" means acquired **on/after Jan 1, 2026** and held at the same broker until sold; older or transferred-in coins are noncovered (blank basis requires Form 8949 entry) 66 . 2026 statements due **Feb 16, 2027** (paper Mar 1, e-file Mar 31, 2027\) 66 . Notice 2026-20 own-books specific-ID relief **expires Dec 31, 2026** 66 . Wash-sale box on Form 1099-DA covers digital assets that are also stock/securities; direct crypto is not covered under current law, though pending H.R. 10357 would apply retroactively post-Sep 14, 2026 if enacted 66 . Note conflicting reporting-floor claims (\$600 exemption vs. no minimum in third-party guides)—verify against IRS instructions 66 | Maintain an **immutable wallet-by-wallet tax-lot ledger** from Day 1 storing UTC timestamps, wallet/exchange ID, lot method, fees in USD FMV, non-taxable internal transfer links, crypto-to-crypto/stablecoin swaps, and staking/airdrop ordinary income 66 |
| **Software & Data Licenses** | **LGPL-3.0-only, API Terms** | nautilus-trader v0.66.0, nautilus-data v0.67.0, nautilus-indicators v0.69.0 are **LGPL-3.0-only** 5 ; TradingAgents is Apache-2.0 8 . Personal internal execution carries no redistribution obligation, while distributing modified binaries requires LGPL compliance 29 | Enforce an LGPL-3.0-compatible allowlist with cargo-deny 26 ; note yfinance targets personal research only (not commercial or SLA-backed execution) 10 ; check LLM plan TOS before using consumer OAuth logins 24 |

As of December 21, 2026, only **10 calendar days** remain before IRS Notice 2026-20 own-books crypto specific-identification relief expires on December 31, 2026—configure standing lot-selection orders directly with each crypto exchange during Phase 0  
66  
.

## **4\. Coding-Agent Implementation Specification**

### **Workspace Layout and Cargo Configuration**

Organize the project as a single Cargo workspace so domain DTOs remain strongly typed across both planes while keeping Tokio and rig strictly isolated from synchronous backtest strategy code  
12  
.

| Workspace Crate | Plane | Primary Responsibility | Strict Dependency Boundary |
| :---- | :---- | :---- | :---- |
| crates/trader-domain | Shared | Wire DTOs (ResearchSignalV1, AnalystMemoV1, PointerId, MarketRegime, RiskDecision) | Zero tokio, zero rig, zero nautilus-\* runtime deps |
| crates/trader-ingest | Plane B | FeedNormalizer trait; async REST/WS collectors (EDGAR, Finnhub, Massive/Benzinga, FRED, optional Alpaca); token-bucket limiters; HTML/ad sanitizer | May use tokio; zero broker execution keys |
| crates/trader-pit-store | Plane B | Content-addressed blob store, Postgres PIT metadata, Arrow/Parquet writer compatible with ParquetDataCatalog (Timestamp(Nanosecond, UTC)) 57 | Server-side as\_of\_ts\_ns enforcement on every read |
| crates/trader-mcp | Plane B | rmcp MCP server exposing read-only PIT tools via Memory Pointers and Async handleId 12 | Read-only DB/store roles; zero order-routing access |
| crates/trader-agents | Plane B | Deterministic triage gate, rig DAG runner, model-tier router, Markdown skill loader, injection sanitizer, corroboration verifier, BM25/Postgres memory 12 | Zero exchange SDKs, zero nautilus-execution / nautilus-live |
| crates/trader-strategy | Plane A | Pure-Rust DataActor / Strategy (nautilus\_strategy\!), nautilus-indicators, ResearchSignalV1 decoder, strategy fusion 2 | **No direct** tokio, no network I/O, no LLM calls 28 |
| crates/trader-risk | Plane A | Pure deterministic pre-trade checks (Rule 4210 IML, 23/5 guards, drawdown kill switches, signal TTL & corroboration) 3 | Owner-set TOML limits only; zero LLM input into limits |
| crates/trader-ledger | Shared | Immutable execution audit log \+ wallet-by-wallet crypto tax-lot engine (FIFO / SpecID, Form 8949 / 1099-DA CSV) 66 | Append-only Postgres schema |
| crates/trader-app | Entrypoints | Binaries: agentic-backtest (sync, no rig), agentic-researchd (Plane B async), agentic-live (single LiveNode), agentic-kill (emergency CLI) 28 | Only agentic-live loads brokerage credentials |

Use the manifest template below as a starting blueprint, resolving a **mutually compatible set of crates.io versions** (individual nautilus-\* crates advance on independent semver—only the three versions marked verified below were confirmed directly from crates.io/lib.rs, so resolve matching sibling versions and commit Cargo.lock\!)  
5  
:

```
# Cargo.toml — illustrative workspace template (verify exact compatible versions on crates.io)
[workspace]
members = [
    "crates/trader-domain",
    "crates/trader-ingest",
    "crates/trader-pit-store",
    "crates/trader-mcp",
    "crates/trader-agents",
    "crates/trader-strategy",
    "crates/trader-risk",
    "crates/trader-ledger",
    "crates/trader-app",
]

[workspace.package]
edition = "2024"
rust-version = "1.100" # Matches MSRV v1.100.0 of nautilus-indicators v0.69.0

[workspace.dependencies]
# Verified crates.io anchors (do NOT use "2.0.0"):
nautilus-trader = "=0.66.0"        # Re-exports common, core, model (MSRV v1.99.0)
nautilus-data = { version = "=0.67.0", default-features = false, features = ["high-precision", "streaming"] }
nautilus-indicators = { version = "=0.69.0", default-features = false }

# Sibling crates — pin compatible crates.io releases matching Cargo.lock; apply
# `high-precision` uniformly if trading crypto or >9 decimal places:
nautilus-backtest = { version = "=0.x.y", default-features = false, features = ["high-precision"] } # enable "streaming" only in app binary
nautilus-live = { version = "=0.x.y", default-features = false, features = ["high-precision"] }
nautilus-trading = { version = "=0.x.y", default-features = false, features = ["high-precision"] }
nautilus-execution = { version = "=0.x.y", default-features = false, features = ["high-precision"] }
nautilus-risk = { version = "=0.x.y", default-features = false, features = ["high-precision"] }
nautilus-portfolio = { version = "=0.x.y", default-features = false, features = ["high-precision"] }
nautilus-infrastructure = { version = "=0.x.y", default-features = false }
# Add ONLY official venue/data adapter crates you deploy (e.g., nautilus-interactive-brokers, nautilus-databento)

# Plane B Agentic stack (NEVER depend on these from trader-strategy or backtest core)
rig-core = "0.x.y"       # pin exact crates.io release after 3-day cooldown
rmcp = "0.x.y"           # official Rust MCP SDK; pin exact version
tokio = { version = "1", features = ["rt-multi-thread", "macros", "signal", "time"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sqlx = "0.x"             # pin current verified release with postgres/chrono/uuid/rust_decimal features
rust_decimal = "1"
mimalloc = "0.1"         # matches NautilusTrader allocator choice
aws-lc-rs = "1"          # matches NautilusTrader TLS/crypto standard
tracing = "0.1"
opentelemetry = "0.x"    # pin exact compatible version
```

Mirror NautilusTrader's own supply-chain security posture  
26  
: pin exact Rust compiler versions in rust-toolchain.toml, accept Rust dependencies exclusively from crates.io (no git URLs), enforce a 3-day publication cooldown on version bumps, run tests with cargo-nextest (process-isolated execution), check LGPL-3.0 compatibility with cargo-deny, audit provenance with cargo-vet, scan secrets with gitleaks, audit CI workflows with zizmor, and run osv-scanner (documenting upstream advisories such as RUSTSEC-2026-0543, transitive chrono unmaintained via Arrow, until upstream migrates)  
18  
. If you later add a non-official venue such as Alpaca or Massive, isolate it as a standalone adapter crate implementing NautilusTrader's data/execution client contracts with sequence-gap recovery and rate-limit backoff rather than embedding HTTP calls inside strategies  
17  
.

### **Domain Contracts and Cross-Plane Message Schemas**

External producers writing directly to a Redis stream for NautilusTrader's MessageBus must include topic (a valid publish topic containing **no** \* **or** ? **wildcards**), type (entries missing type are skipped because no decoder can be selected), and payload (JSON when encoding is omitted)  
15  
. Set payload\_kind to "typed" for fixed typed payloads; otherwise the node treats the message as custom data where type must match the Redis stream type and data\_type.type\_name  
15  
. Because built-in Redis backing does **not** populate msgbus::current\_external\_source() provenance  
15  
, ResearchSignalV1 embeds self-contained provenance, timestamps, model metadata, and an HMAC signature (example values below are illustrative):

```json
{
  "topic": "signals.research.NVDA.NASDAQ",
  "type": "ResearchSignalV1",
  "payload_kind": "typed",
  "encoding": "json",
  "payload": {
    "schema_version": 1,
    "run_id": "019b4c10-9f2a-7b30-8d12-90f3c2d8a111",
    "instrument_id": "NVDA.NASDAQ",
    "as_of_ts_ns": 1797878400000000000,
    "generated_ts_ns": 1797878418500000000,
    "ttl_secs": 1800,
    "horizon": "intraday_to_5d",
    "action_bias": "LONG",
    "conviction": 0.68,
    "regime_tag": "RTH_NORMAL",
    "pointer_ids": ["ptr:edgar:illustrative-8k:item2", "ptr:news:illustrative-wire-id"],
    "source_classes": ["SEC_EDGAR_8K", "NEWS_WIRE_BENZINGA"],
    "corroboration_count": 2,
    "thesis_summary": "Guidance update corroborated by filing exhibit and curated news wire.",
    "invalidation_conditions": [
      "Close below 5-day VWAP - 1.5*ATR",
      "Regulatory halt or amended Form 8-K revising guidance"
    ],
    "bull_case_hash": "sha256:illustrative-bull",
    "bear_case_hash": "sha256:illustrative-bear",
    "run_settings": {
      "analyst_model": "tier-fast-pinned-id",
      "manager_model": "tier-strong-pinned-id",
      "skill_bundle_sha256": "sha256:illustrative-skills",
      "prompt_bundle_sha256": "sha256:illustrative-prompts",
      "debate_rounds": 1,
      "tool_calls_used": 6,
      "input_tokens": 11420,
      "output_tokens": 2380
    },
    "hmac_sha256": "hex-hmac-over-canonical-json"
  }
}
```

Pair MessageBusConfig explicitly with the concrete Rust RedisMessageBusConfig type (there is no type \= "redis" string selector) and configure both autotrim\_mins and autotrim\_maxlen (note autotrim\_maxlen uses approximate trimming) to keep streams bounded  
15  
. Plane A drops any signal failing HMAC verification, failing the time-travel check (as\_of\_ts\_ns \> clock\_now\_ns), exceeding TTL (clock\_now\_ns \> generated\_ts\_ns \+ ttl\_secs \* 1e9), carrying fewer than two independent source\_classes for catalyst-driven trades, or repeating a processed run\_id  
15  
.

### **Strategy, LiveNode, BacktestNode, and Persistence Contracts**

Author pure-Rust strategies by embedding a StrategyCore field, implementing DataActor for market and custom data callbacks, and applying nautilus\_strategy\! to wire the strategy into the runtime contract (borrowing order\_factory() directly only when native code needs the raw mutable borrow)  
2  
. Keep strategy parameters inside a serializable config struct so parameter sweeps and live runs instantiate identically  
96  
.  
At runtime, enforce **one** LiveNode **per process**  
51  
. Obtain LiveNodeHandle before calling run(), then poll LiveNodeHandle::metrics\_snapshot() from a sibling Tokio task using saturating deltas (snapshots are lock-free and may be cross-field inconsistent) to track dispatch\_busy\_ns, callback\_drains, callback\_drain\_busy\_ns, dispatch\_utilization(), and loop\_utilization()  
2  
. Account for live-vs-backtest semantics: a backtest drains every pending callback before simulated time advances, whereas LiveNode delivers up to **1,024 callbacks per loop turn** (execution events precede execution commands; data events and commands alternate; timers yield under pending data work)  
51  
. Attach CacheConfig backed by PostgresCacheConfig (for durable ACID auditability alongside Redis Streams pub/sub) or RedisCacheConfig, keep LiveExecutionEngineConfig.load\_cache \= true, **never** enable flush\_on\_start \= true in production, and set shutdown\_on\_error \= true in LiveNodeConfig because cache writes execute asynchronously without gating dispatch on durable commit  
51  
.

| Reconciliation Parameter | Recommended Setting | Operational Rationale |
| :---- | :---- | :---- |
| submission\_recovery\_policy | RetainUnresolved (default) | Tracks submission identity and preserves recovery budget until ack 64 |
| external\_order\_instrument\_ids / external\_order\_claims | Explicit strategy allowlist; fallback EXTERNAL | Prevents ADL, liquidation, or manual venue orders from corrupting strategy state 64 |
| avg\_px\_open\_reconciliation | MATCH (default) or OPENING\_ONLY per venue | Use OPENING\_ONLY for FIFO-lot venues whose open average diverges after partial closes 64 |
| avg\_px\_open\_precision | Venue-published decimal precision | Prevents false synthetic fills caused by rounding truncation 64 |
| max\_single\_order\_queries\_per\_cycle \+ single\_order\_query\_delay\_ms | e.g., 5–10 queries / 200–500 ms | Protects venue REST rate limits during outage recovery 65 |
| reconciliation\_startup\_delay\_secs | 5–10 s | Allows WebSocket snapshots to stabilize post-startup reconciliation 65 |
| position\_check\_threshold\_ms | Venue WS latency tuned (e.g., 5000 ms) | Avoids fighting transient in-flight fills with premature synthetic adjustments 64 |

In BacktestNode, enable **liquidity consumption tracking**, configure L2/L3 queue-position tracking wherever Databento mbo/mbp-10 data is available, apply a static latency model calibrated from Phase 5 shadow logs, and stress-test fills at 1×, 2×, and 4× slippage/commissions  
29  
. Because ParquetDataCatalog sorts merged DataFusion queries by ts\_init  
57  
, every historical ResearchSignalV1 written for replay must set ts\_init \= generated\_ts\_ns rather than as\_of\_ts\_ns so inference latency is modeled honestly.

### **Agentic Plane Design and Deterministic Risk Controls**

Implement trader-agents as a **deterministic finite-state DAG** in Rust—not an open-ended autonomous loop—calling rig completion clients with strict JSON-schema structured outputs  
13  
. Three reliability patterns prevent runaway loops, hangs, and context overflow  
54  
: the **Memory Pointer Pattern** keeps full 10-K sections, transcripts, and articles inside trader-pit-store and injects only compact PointerId handles plus sanitized extracts (modeled on an IBM/AWS demo that shrank 214 KB of full logs to a 52-byte pointer and directly targeting TradingAgents issue \#291)  
40  
; the **Async** handleId **Pattern** returns a job ID immediately for slow MCP calls so check\_status polling prevents agent freezes  
54  
; and **DebounceHook \+ explicit terminal states** (SUCCESS, FAILED, NOT\_YET\_PUBLISHED, NO\_DATA\_AVAILABLE) block duplicate (tool\_name, canonical\_args) calls and stop empty-but-valid JSON from triggering retry loops  
9  
. Cap runs tightly at max\_tool\_rounds \= 6 per analyst (versus TradingAgents' default 20), max\_debate\_rounds \= 1 (2 in offline research mode), max\_risk\_rounds \= 0, and enable per-run request deduplication keyed on (source, query\_hash, as\_of\_ts)  
3  
.  
Treat every external filing, headline, and transcript as untrusted, potentially adversarial input  
49  
. Strip HTML, scripts, hidden CSS, and zero-width characters in trader-ingest, fence external text inside \<untrusted\_data\> delimiters, lock trader-mcp to read-only queries filtered server-side by published\_ts\_ns \<= as\_of\_ts\_ns, and verify all cited PointerIds plus ≥2 distinct source\_classes in deterministic Rust code before signing  
36  
. Store decision logs in PostgreSQL indexed with Tantivy or Postgres FTS BM25 (no ChromaDB)  
43  
, never returning rows where settlement\_ts\_ns \> as\_of\_ts\_ns, and score outcomes strictly on the **first final session close after** decision\_date, handling multi-day market holidays cleanly (addressing TradingAgents bugs \#1539, \#1548, and \#1603)  
9  
. Support API-key LLM providers alongside local **Ollama** for zero-API-cost CI tests and offline experiments  
14  
.  
Encode all risk parameters in owner-edited TOML inside trader-risk—never in LLM prompts  
3  
:

| Risk Parameter | Illustrative Personal Default | Enforcement Rule / Purpose |
| :---- | :---- | :---- |
| max\_single\_position\_pct | 5% RTH / 2% overnight (23/5) | Caps single-name exposure; reflects thinner overnight liquidity 89 |
| max\_gross\_exposure\_pct | 100% cash / ≤150% margin | Enforces ≥25% Rule 4210 intraday maintenance margin \+ 10% safety cushion 62 |
| min\_margin\_equity\_usd | \$2,000+ (leveraged margin) | Blocks margin-increasing orders below FINRA minimum 62 |
| max\_daily\_loss\_pct / max\_drawdown\_pct | 1.5% daily / 6% peak-to-trough | Daily trips cancel \+ flatten/halt; peak-to-trough locks restart pending manual reset |
| max\_spread\_bps / max\_quote\_age\_secs | 15 bps & 2 s RTH / 40 bps & 10 s overnight | Rejects stale feeds and wide spreads during thin sessions 89 |
| overnight\_order\_policy | Limit-only; block 7:55–9:05 PM ET | Respects 23/5 limit-only rule and TRF/SIP rollover/pause window 23 |
| llm\_signal\_ttl\_secs / min\_corroboration | 1,800 s intraday (86,400 s swing) / 2 classes | Neutralizes stale or single-source catalyst signals 45 |
| daily\_llm\_spend\_cap\_usd / max\_orders\_per\_min | Owner budget / e.g., 10 orders/min | Stops runaway retry spend and order-flood bugs 56 |

### **Token Cost Dynamics, Latency Budget, and Observability**

Agent costs scale multiplicatively across chained calls, tools, memory context, and retries  
56  
:  
![][image1]  
Because TradingAgents publishes no measured token counts per run  
10  
, the comparison below applies **explicit illustrative planning assumptions** anchored to two documented facts (≥15 calls in v0.7.0 and 6–7k tokens for top-5 raw news in \#291, midpoint 6,500)  
10  
across a 100-ticker daily universe over 252 trading days:

| Architecture Profile | Tickers Analyzed / Day | Calls / Ticker | Avg. Tokens / Call (In+Out) | Retry Overhead | Tokens / Analyzed Ticker | Universe Tokens / Year | Relative Volume |
| :---- | :---- | :---- | :---- | :---- | :---- | :---- | :---- |
| **Naive TradingAgents-style** (raw news, LLM risk debate, no triage gate) | 100 (all) | 15 10 | 10,900 (10,000 in incl. \~6.5k raw news 40 \+ 900 out) | \+20% | 196,200 | \~4.94 billion | 1.0× (baseline) |
| **Hardened Rust Plane B** (triage skips 80%, pointers \+ sanitized extracts, no LLM risk debate) | 20 (gated) | 8 (4 analysts, 1 bull, 1 bear, 1 mgr, 1 fmt/retry) | 3,100 (2,500 in \+ 600 out) | \+5% | **26,040** | **\~131.2 million** | **\~37.7× fewer** (–97.3% total; –86.7%/ticker) |

*Calculation method:* Baseline \= 100 × 252 × 15 × 10,900 × 1.20 \= 4,944,240,000 tokens. Hardened \= 20 × 252 × 8 × 3,100 × 1.05 \= 131,241,600 tokens. Ratio \= 4,944,240,000 / 131,241,600 ≈ 37.7×; per-ticker reduction \= (196,200 − 26,040) / 196,200 ≈ 86.7%. Actual token usage varies with event rate, prompt lengths, and provider prompt caching.  
Instrument **OpenTelemetry traces** (trace\_id \= run\_id) across Plane B to record cost per successful decision—flagging runs that succeed only after hidden retries as operationally degraded—alongside per-tool P50/P95 latency, deduplication hit rate, and JSON-repair rate  
56  
. Pair those metrics with LiveNodeHandle::metrics\_snapshot() alerts in Plane A and mobile push notifications (e.g., Telegram, ntfy, or PagerDuty) for kill-switch trips and reconciliation mismatches  
4  
.

## **5\. Phased Master Plan: Milestones, Steps, and Checkpoints**

Timelines below are **planning estimates for one developer pairing with a coding agent**, totaling roughly **13 weeks to canary launch** and **19+ weeks through the 30-trading-day canary scaling gate**. Sequencing is intentionally risk-first: no LLM prompt enters the system until PIT hygiene, deterministic replay, risk limits, and reconciliation tests pass.

| Phase | Target Window (Est.) | Primary Deliverable | Hard Go/No-Go Checkpoint |
| :---- | :---- | :---- | :---- |
| **Phase 0** | Week 1 | Pinned Cargo workspace, supply-chain CI, Postgres/Redis infra, venue freeze | cargo nextest, cargo deny, osv-scanner green; crypto standing lot orders set (by Dec 31, 2026\) 18 |
| **Phase 1** | Weeks 2–3 | trader-ingest, trader-pit-store, ParquetDataCatalog, EDGAR/news sanitizer | Zero look-ahead leaks across 20 PIT boundary tests (unpadded dates, 8/9 PM ET rollovers) 23 |
| **Phase 2** | Weeks 4–5 | Pure-Rust Nautilus BacktestNode, nautilus-indicators, non-LLM baseline strategy | Byte-identical replay across 2 runs; calibrated slippage/latency stress passes 28 |
| **Phase 3** | Week 6 | trader-risk (Rule 4210 \+ 23/5 \+ kill CLI) \+ trader-ledger (audit \+ 1099-DA lots) | Property tests pass all margin/spread/halt/Form T/U rules; tax lots tie out 19 |
| **Phase 4** | Weeks 7–9 | trader-mcp (rmcp) \+ trader-agents (rig DAG, debate, pointers, corroboration) | Offline cassette replay green; 0 unauthorized actions across 50-case injection suite; ≤8 calls/ticker 12 |
| **Phase 5** | Weeks 10–13 (4 wks) | Redis bridge \+ 4-week **shadow/paper trading** \+ forward out-of-sample scoring | Zero unexplained reconciliation drifts over 20 trading days; LLM variant beats baseline net of fees & token cost 56 |
| **Phase 6** | Weeks 14–19+ (30 trading days) | **Canary live** (≤10% risk budget, single venue) \+ post-mortem scaling gate | 30 clean live days match paper slippage within tolerance; broker statements & tax exports reconcile |

### **Phase 0: Environment, Supply Chain, and Scope Freeze (Week 1\)**

1. Pick **one** initial asset class and execution venue—either US equities via **Interactive Brokers** \+ **Databento**, or crypto spot/perps via **Coinbase/Binance/Kraken**—deferring extra venues until Phase 6 passes  
2. 17  
3. .  
4. Set standing tax-lot identification orders (Specific ID / HIFO / FIFO) inside every crypto exchange account before December 31, 2026  
5. 66  
6. .  
7. Scaffold the 9-crate workspace with rust-toolchain.toml pinned to stable \>=1.100.0, edition \= "2024", and uniform high-precision flags across all nautilus-\* crates; resolve and commit Cargo.lock  
8. 2  
9. .  
10. Provision Docker Compose for **PostgreSQL**, **Redis** (AOF enabled), and an OpenTelemetry collector/dashboard.  
11. Configure CI gates: cargo fmt \--check, cargo clippy \--all-targets \-- \-D warnings, cargo nextest, cargo deny, cargo vet, gitleaks, zizmor, osv-scanner, and a check rejecting direct tokio in trader-strategy  
12. 18  
13. .  
14. **Checkpoint 0:** Empty workspace builds cleanly, 128-bit Nautilus value precision is verified by unit test, and Postgres/Redis health checks pass  
15. 2  
16. .

### **Phase 1: Point-in-Time Data Foundation and Ingestion (Weeks 2–3)**

1. Implement FeedNormalizer and trader-ingest with shared token buckets: SEC EDGAR capped at **8 req/s** with truthful AppName/0.1 (email) User-Agent, plus Finnhub (≤30 req/s, ≤60 req/min), Tiingo, and optional Databento or Massive/Benzinga clients  
2. 53  
3. .  
4. Normalize timestamps to UTC nanoseconds (Timestamp(Nanosecond, UTC)), persisting event\_period\_end, published\_or\_accepted\_ts\_ns (EDGAR acceptanceDateTime), and ingested\_ts\_ns on every record  
5. 53  
6. .  
7. Build an XBRL tag normalizer merging GAAP/IFRS alias sets while retaining form, fp, filed, frame, and accn so multi-year histories never misalign quarters (preventing TradingAgents \#1517/\#1589)  
8. 36  
9. .  
10. Build the HTML/boilerplate/hidden-text sanitizer saving raw immutable bytes plus cleaned extracts under content-addressed PointerId hashes  
11. 40  
12. .  
13. Load historical data via DatabentoDataLoader (or licensed Parquet/CSV) into ParquetDataCatalog  
14. 57  
15. ; tag US equity sessions (OVERNIGHT\_ATS, OVERNIGHT\_NMS, PRE, RTH, POST), **Form T/U** flags, LULD G**/**H states, and corporate-action halts  
16. 23  
17. .  
18. **Checkpoint 1:** PIT integration suite querying unpadded dates (e.g., 2024-7-5) normalized via strict ISO-8601 parsing returns zero post-cutoff filings, zero Form T/U contamination in RTH OHLC, and ≥85% token shrinkage on cleaned news versus raw HTML  
19. 23  
20. .

### **Phase 2: Deterministic Nautilus Core and Calibrated Backtest (Weeks 4–5)**

1. Author a **purely quantitative baseline strategy** (no LLM input) in trader-strategy using DataActor, StrategyCore, nautilus\_strategy\!, and nautilus-indicators  
2. 2  
3. .  
4. Wire BacktestNode inside agentic-backtest reading from ParquetDataCatalog with no Tokio in strategy code  
5. 28  
6. .  
7. Enable liquidity consumption tracking, L2/L3 queue-position tracking where supported, commissions/funding/borrow, and conservative static latency delays  
8. 29  
9. .  
10. Run walk-forward parameter sensitivity checks across Sharpe, Sortino, max drawdown, turnover, tail loss (99% CVaR), and 1×/2×/4× fee/slippage stress.  
11. **Checkpoint 2:** Repeated backtests produce byte-identical trade logs and equity hashes; the deterministic baseline establishes a reproducible benchmark before introducing any LLM signal.

### **Phase 3: Hardened Risk Engine, Compliance Rules, and Ledger (Week 6\)**

1. Implement trader-risk enforcing Rule 4210 IML excess and 25% maintenance cushion (plus a broker-transition PDT flag), \$2,000 leverage floor, 23/5 limit-only \+ 7:55–9:05 PM ET lockout, spread/staleness limits, SSR/halt carryover, notional/loss/drawdown kill switches, and order-rate throttles  
2. 19  
3. .  
4. Build the out-of-band agentic-kill CLI to disable strategy entry, cancel open orders, optionally reduce/flatten, and require manual unlock.  
5. Build trader-ledger with append-only Postgres execution records, wallet-by-wallet crypto tax lots (covered\_2026\_flag, transfer\_link\_id, lot\_method, fee USD FMV), and Form 8949 / 1099-DA CSV tie-out reports  
6. 66  
7. .  
8. Configure CacheConfig restoration (load\_cache \= true, shutdown\_on\_error \= true)  
9. 58  
10. .  
11. **Checkpoint 3:** Property-based tests (proptest) confirm zero order intents violate risk/margin/halt invariants across randomized quote bursts; tax-lot exports match hand-computed FIFO and SpecID cases including crypto-to-crypto swaps and staking rewards  
12. 67  
13. .

### **Phase 4: Rust Agentic Research Plane and Guardrails (Weeks 7–9)**

1. Build trader-mcp using rmcp exposing read-only tools (get\_filing\_index, read\_pointer\_chunk, get\_xbrl\_series, get\_news\_extracts, get\_macro\_vintage, get\_indicator\_snapshot, query\_past\_decisions, async submit\_deep\_parse/check\_status), enforcing as\_of\_ts\_ns strictly server-side  
2. 12  
3. .  
4. Implement the **Deterministic Triage Gate** skipping LLM calls during halts, stale quotes, spend-cap hits, or non-material deltas  
5. 45  
6. .  
7. Implement the rig typed DAG: 4 parallel analysts (max\_tool\_rounds \= 6, DebounceHook, explicit terminal states), 1-round Bull/Bear debate, stronger-tier Research Manager, SHA-hashed Markdown research skill files (borrowing TradingAgents v1.0.x), and deterministic post-LLM verification of cited PointerIds and ≥2 source\_classes  
8. 3  
9. .  
10. Wire provider abstraction supporting API-key providers plus local **Ollama** for zero-cost CI runs; log run\_settings, prompt/skill hashes, token totals, retries, and latency to Postgres  
11. 9  
12. .  
13. Add HMAC-SHA256 signing and Redis Streams publishing using the exact ResearchSignalV1 envelope  
14. 15  
15. .  
16. **Checkpoint 4:** Recorded-cassette replay passes offline; a 50-case indirect prompt-injection test suite (poisoned 8-Ks, headlines, transcripts) records 0 unauthorized tool calls and 0 uncorroborated signal emissions; runs average ≤8 calls and ≤30k tokens/analyzed ticker  
17. 49  
18. .

### **Phase 5: Signal Bridge, Shadow Mode, and Adversarial Evaluation (Weeks 10–13)**

1. Wire agentic-live (LiveNode) to agentic-researchd via RedisMessageBusConfig (autotrim\_mins \+ autotrim\_maxlen)  
2. 15  
3. with HMAC/TTL/corroboration/idempotency validation and an **A/B fusion harness** logging hypothetical trades for: (a) Quant-only baseline, (b) LLM-veto-only filter, and (c) Combined Quant \+ LLM tilt.  
4. Run **4 full weeks (20 trading days)** of live-data shadow/paper trading (sandbox or broker paper account on live feeds), avoiding reliance on memorized historical LLM backtests  
5. 38  
6. .  
7. Execute chaos drills: −10%/60 s flash crash, stale-feed freeze, Redis outage, dropped order ack \+ WS disconnect, external manual venue order, and 8–9 PM ET session rollover  
8. 23  
9. .  
10. Perform **human review** of ≥30 sampled ResearchSignalV1 transcripts (mitigating FARSIGHT's 53% LLM-vs-human grading disagreement) to score hallucination rate, citation accuracy, and invalidation quality  
11. 48  
12. .  
13. **Checkpoint 5 (Hard Capital Gate):** Zero unexplained reconciliation drifts across 20 trading days; healthy dispatch\_utilization() with no runaway callback backlog; **an LLM-augmented variant (Veto or Tilt) beats the Quant-only baseline out-of-sample**, net of realistic slippage/fees *and* total token spend  
14. 4  
15. . (If it fails to beat the baseline, ship Quant-only and keep Plane B strictly as an interactive research terminal  
16. 11  
17. .)

### **Phase 6: Canary Live Deployment and Scaling Gate (Weeks 14–19+)**

1. Deploy agentic-live and agentic-researchd as isolated systemd services or Docker containers with restricted OS privileges, encrypted secrets injected at runtime (never baking .env into Docker images—avoiding TradingAgents' pre-v0.7.1 defect  
2. 36  
3. ), and outbound firewall allowlists.  
4. Fund a **canary allocation** (≤10% of intended risk budget; minimal order sizing) on **one venue** in Week 14\.  
5. Run weekly startup/shutdown reconciliation checks, verify avg\_px\_open\_reconciliation matches broker reports, and feed realized execution latencies back into Phase 2's backtest latency model  
6. 29  
7. .  
8. Review daily post-close settlement Brier/hit-rate scores, cost per successful decision, and monthly tax-lot exports against broker statements / Forms 1099-B and 1099-DA  
9. 56  
10. .  
11. **Checkpoint 6:** Complete **30 clean live trading days** (\~6 weeks, through Week 19+) matching shadow slippage within tolerance before scaling incrementally (10% → 25% → 50% → 100%). Repeat Phase 5's shadow gate before adding any new venue, asset class, or custom adapter.

## **6\. Testing, Security Red-Teaming, and Coding-Agent Execution Contract**

### **Multi-Layer Verification Matrix**

Align verification with NautilusTrader's testing taxonomy (Unit, Integration, Acceptance, Property-based, Simulation, Performance) plus adversarial AI red-teaming  
100  
:

| Test Suite | Primary Tooling / Harness | Mandatory Scenarios Verified |
| :---- | :---- | :---- |
| **Deterministic & PIT** | cargo-nextest \+ ParquetDataCatalog 18 | Unpadded dates, restated XBRL filings, Form T/U prints, 8 PM TRF vs. 9 PM SIP rollover, \>7-day holiday settlements, 128-bit crypto prices 2 |
| **Reconciliation Chaos** | LiveNode::start() test harness 51 | Lost order acks, partial fills across reconnects, ADL/liquidation orders, missing avg\_px\_open, duplicate reports (RetainUnresolved \+ EXTERNAL) 64 |
| **Risk Invariants** | Property-based (proptest) | Randomized quote bursts verifying Rule 4210 IML, 23/5 limit-only lockouts, spread/staleness filters, daily/peak-to-trough kill switches 19 |
| **FARSIGHT Stress & Security** | Recorded tick replay \+ synthetic corpus 48 | Flash-crash R1–R4 behavior (deterministic halt skips LLM inference; controlled cooldown), plus indirect prompt injection inside 8-Ks, headlines, and transcripts 45 |

### **Coding-Agent Operating Rules**

Copy the nine rules below directly into your repository's AGENTS.md (or coding-agent system prompt):

1. **Keep LLMs strictly out of execution:** trader-agents and trader-mcp must not import exchange SDKs, nautilus-execution, nautilus-live, or hold broker credentials; only trader-strategy inside agentic-live emits order intents, always gated by trader-risk  
2. 3  
3. .  
4. **Ban Tokio in backtest replay paths:** Do not add tokio directly to trader-strategy or trader-domain, and never perform network I/O inside DataActor callbacks  
5. 28  
6. .  
7. **Unify precision and pin crates.io versions:** Enable identical high-precision feature flags across every nautilus-\* crate, pin verified crates.io versions (never "2.0.0"), and commit Cargo.lock  
8. 2  
9. .  
10. **Enforce PIT inside the storage layer:** Reject any data or memory query missing an explicit UTC nanosecond as\_of\_ts\_ns parameter validated in SQL/Parquet; always write historical ResearchSignalV1 with ts\_init \= generated\_ts\_ns  
11. 36  
12. .  
13. **Treat external text as adversarial and cap tools:** Sanitize and fence all retrieved text before prompting; enforce PointerId handles, Async handleId, DebounceHook, explicit terminal states, max\_tool\_rounds, and ≥2 independent source\_classes for catalyst signals  
14. 9  
15. .  
16. **Follow Redis** MessageBus **envelope contracts:** Set topic (no \*/?), type, payload\_kind: "typed", embedded provenance, TTL, and HMAC-SHA256 on every Plane B → Plane A message  
17. 15  
18. .  
19. **Encode 2026 market and margin rules:** Enforce Rule 4210 intraday margin excess, 23/5 limit-only overnight trading, 8 PM / 9 PM rollover separation, Form T/U exclusion, and carried-over halt/SSR states—never hardcode obsolete PDT rules or 9:30–4:00-only assumptions  
20. 19  
21. .  
22. **Fail closed and isolate secrets:** Default shutdown\_on\_error \= true for persistence  
23. 58  
24. , refuse startup on corrupt cache records  
25. 58  
26. , fail closed on Redis/risk errors, exclude .env from Docker images  
27. 36  
28. , and run cargo nextest, cargo deny, and osv-scanner before closing any phase  
29. 18  
30. .  
31. **Respect checkpoints and dependency hygiene:** Do not add yfinance or git-sourced Rust crates  
32. 10  
33. ; stop for explicit human sign-off at every Phase Checkpoint—especially Phase 5's out-of-sample alpha gate and Phase 6's canary live unlock.

Following this sequence avoids the three failure modes that sink personal AI trading systems—granting an LLM research scaffold direct execution authority, trusting memorized backtests without PIT enforcement, and deploying unguarded probabilistic loops against live brokerage keys—while leaving you with a modular, low-overhead pure-Rust platform whose execution engine, PIT archive, and research terminal remain independently valuable regardless of any single model's edge  
3  
.

#### **Works cited**

1. \[RFC\] Roadmap to v2.0 · Issue \#4042 \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/issues/4042](https://github.com/nautechsystems/nautilus_trader/issues/4042)  
2. Rust \- NautilusTrader, [https\://nautilustrader.io/docs/latest/concepts/rust/](https://nautilustrader.io/docs/latest/concepts/rust/)  
3. Ideas to borrow from TauricResearch/TradingAgents \#106 \- GitHub, [https\://github.com/whitebirchio/trader/issues/106](https://github.com/whitebirchio/trader/issues/106)  
4. Releases · nautechsystems/nautilus\_trader \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/releases](https://github.com/nautechsystems/nautilus_trader/releases)  
5. nautilus-trader \- crates.io: Rust Package Registry, [https\://crates.io/crates/nautilus-trader](https://crates.io/crates/nautilus-trader)  
6. nautilus-indicators \- crates.io: Rust Package Registry, [https\://crates.io/crates/nautilus-indicators](https://crates.io/crates/nautilus-indicators)  
7. nautilus-data — Rust simulation library // Lib.rs, [https\://lib.rs/crates/nautilus-data](https://lib.rs/crates/nautilus-data)  
8. TradingAgents: A Multi-Agent LLM Trading Desk \| Zentor Blog, [https\://zentor.ai/blog/what-is-tradingagents](https://zentor.ai/blog/what-is-tradingagents)  
9. Releases · TauricResearch/TradingAgents \- GitHub, [https\://github.com/TauricResearch/TradingAgents/releases](https://github.com/TauricResearch/TradingAgents/releases)  
10. TradingAgents Review in 2026 \- consultance.ai, [https\://consultance.ai/blog/tradingagents-review-2026](https://consultance.ai/blog/tradingagents-review-2026)  
11. This AI Trading Repo Has 125K Stars... and Just Quit Trading \#Shorts, [https\://www\.youtube.com/shorts/43WaKX2CKuE](https://www.youtube.com/shorts/43WaKX2CKuE)  
12. 7 Best Rust Packages for Building AI Agents in 2026 \- KDnuggets, [https\://www\.kdnuggets.com/7-best-rust-packages-for-building-ai-agents-in-2026](https://www.kdnuggets.com/7-best-rust-packages-for-building-ai-agents-in-2026)  
13. Best Rust Framework for Building AI Agents (2026) \- Encore.dev, [https\://encore.dev/articles/best-rust-framework-for-building-ai-agents](https://encore.dev/articles/best-rust-framework-for-building-ai-agents)  
14. Rig — Build AI agents in Rust, [https\://rig.rs/](https://rig.rs/)  
15. Message Bus \- NautilusTrader, [https\://nautilustrader.io/docs/latest/concepts/message\_bus/](https://nautilustrader.io/docs/latest/concepts/message_bus/)  
16. Polygon.io is Now Massive, [https\://massive.com/blog/polygon-is-now-massive](https://massive.com/blog/polygon-is-now-massive)  
17. nautilus\_trader/ADAPTERS.md at develop \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/blob/develop/ADAPTERS.md](https://github.com/nautechsystems/nautilus_trader/blob/develop/ADAPTERS.md)  
18. nautilus-trader \- PyPI, [https\://pypi.org/project/nautilus-trader/](https://pypi.org/project/nautilus-trader/)  
19. Regulatory Notice 26-10 \| FINRA.org, [https\://www\.finra.org/rules-guidance/notices/26-10](https://www.finra.org/rules-guidance/notices/26-10)  
20. FINRA Adopts New Intraday Margin Standards to Replace the Day, [https\://www\.finra.org/compliance-tools/weekly-archive/04152026](https://www.finra.org/compliance-tools/weekly-archive/04152026)  
21. Pattern Day Trader Rule Change 2026: What Replaced It, [https\://www\.trademomentum.org/blog/the-pdt-rule-is-gone-what-it-means-for-day-traders](https://www.trademomentum.org/blog/the-pdt-rule-is-gone-what-it-means-for-day-traders)  
22. NYSE Arca and Nasdaq to Launch 23-Hour Trading Sessions, [https\://www\.morganlewis.com/pubs/2026/12/nyse-arca-and-nasdaq-to-launch-23-hour-trading-sessions](https://www.morganlewis.com/pubs/2026/12/nyse-arca-and-nasdaq-to-launch-23-hour-trading-sessions)  
23. 23/5 trading in US equities: What you need to know \| Databento Blog, [https\://databento.com/blog/us-equities-overnight-trading](https://databento.com/blog/us-equities-overnight-trading)  
24. TradingAgents v0.7: 114K Stars, But Does It Work? \| explainx.ai Blog, [https\://explainx.ai/blog/tradingagents-multi-agent-llm-trading-framework-v0-7-chatgpt-plan-hn-skeptics-guide-2026](https://explainx.ai/blog/tradingagents-multi-agent-llm-trading-framework-v0-7-chatgpt-plan-hn-skeptics-guide-2026)  
25. nautilus\_trader/RELEASES.md at develop \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/blob/develop/RELEASES.md](https://github.com/nautechsystems/nautilus_trader/blob/develop/RELEASES.md)  
26. GitHub \- nautechsystems/nautilus\_trader: Production-grade Rust, [https\://github.com/nautechsystems/nautilus\_trader](https://github.com/nautechsystems/nautilus_trader)  
27. Chapter 1: Introduction to NautilusTrader \- Alpha Book, [https\://book.longcipher.com/en/nautilus\_trader/ch01-introduction/](https://book.longcipher.com/en/nautilus_trader/ch01-introduction/)  
28. nautilus\_backtest \- Rust \- Docs.rs, [https\://docs.rs/nautilus-backtest](https://docs.rs/nautilus-backtest)  
29. NautilusTrader backtesting and live trading engine \| python.financial, [https\://python.financial/tools/nautilustrader/](https://python.financial/tools/nautilustrader/)  
30. Polymarket CTF Exchange V2 migration · Issue \#3844 \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/issues/3844](https://github.com/nautechsystems/nautilus_trader/issues/3844)  
31. \[Kraken\] Futures WebSocket v1 retires on 1 March 2027 \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/issues/5686](https://github.com/nautechsystems/nautilus_trader/issues/5686)  
32. nautilus-interactive-brokers \- Lib.rs, [https\://lib.rs/crates/nautilus-interactive-brokers](https://lib.rs/crates/nautilus-interactive-brokers)  
33. TradingAgents: Multi-Agents LLM Financial Trading Framework \- arXiv, [https\://arxiv.org/pdf/2412.20138](https://arxiv.org/pdf/2412.20138)  
34. TradingAgents: Multi-Agents LLM Financial Trading Framework \- arXiv, [https\://arxiv.org/abs/2412.20138](https://arxiv.org/abs/2412.20138)  
35. TradingAgents: Multi-Agents LLM Financial Trading Framework, [https\://github.com/Skolsea/tradingagents](https://github.com/Skolsea/tradingagents)  
36. Tauric TradingAgents \- Browse /v0.7.1 at SourceForge.net, [https\://sourceforge.net/projects/tauric-tradingagents.mirror/files/v0.7.1/](https://sourceforge.net/projects/tauric-tradingagents.mirror/files/v0.7.1/)  
37. TradingAgents: Multi-Agents LLM Financial Trading Framework \- arXiv, [https\://arxiv.org/html/2412.20138v6](https://arxiv.org/html/2412.20138v6)  
38. A Fast and Effective Solution to the Problem of Look-ahead Bias in, [https\://arxiv.org/html/2512.06607v1](https://arxiv.org/html/2512.06607v1)  
39. Data foundations \| Tauric Research, [https\://tauric.ai/perspectives/data-foundations](https://tauric.ai/perspectives/data-foundations)  
40. News data is extremely large / raw \-\> causing 6–7k token usage, [https\://github.com/TauricResearch/TradingAgents/issues/291](https://github.com/TauricResearch/TradingAgents/issues/291)  
41. a-stock-data • simonlin1212 • Skills • Registry \- Tessl, [https\://tessl.io/registry/skills/github/simonlin1212/a-stock-data/a-stock-data](https://tessl.io/registry/skills/github/simonlin1212/a-stock-data/a-stock-data)  
42. 交易分析智能体架构与运行流程总结报告 \- Yingjie, [https\://yingjiexue.com/research/trading-agent-framework/](https://yingjiexue.com/research/trading-agent-framework/)  
43. mikechao/trading-agent \- GitHub, [https\://github.com/mikechao/trading-agent](https://github.com/mikechao/trading-agent)  
44. Automated\_TradingAgents/CHANGELOG.md at main \- GitHub, [https\://github.com/QuantGist-Technologies/Automated\_TradingAgents/blob/main/CHANGELOG.md](https://github.com/QuantGist-Technologies/Automated_TradingAgents/blob/main/CHANGELOG.md)  
45. Trading Agents or Market Crashers? Dissecting Robustness and, [https\://arxiv.org/html/2609.19705v3](https://arxiv.org/html/2609.19705v3)  
46. SoK: Trading Agents or Market Crashers? Dissecting Robustness, [https\://arxiv.org/html/2609.19705v2](https://arxiv.org/html/2609.19705v2)  
47. \[2609.19705\] Trading Agents or Market Crashers? Dissecting ... \- arXiv, [https\://arxiv.org/abs/2609.19705](https://arxiv.org/abs/2609.19705)  
48. (PDF) SoK: Trading Agents or Market Crashers? Dissecting, [https\://www\.researchgate.net/publication/414443797\_SoK\_Trading\_Agents\_or\_Market\_Crashers\_Dissecting\_Robustness\_and\_Security\_Failures\_in\_Academic\_Financial\_LLM\_Trading\_Schemes](https://www.researchgate.net/publication/414443797_SoK_Trading_Agents_or_Market_Crashers_Dissecting_Robustness_and_Security_Failures_in_Academic_Financial_LLM_Trading_Schemes)  
49. SoK: Trading Agents or Market Crashers? Dissecting Robustness, [https\://arxiv.org/pdf/2609.19705](https://arxiv.org/pdf/2609.19705)  
50. nautilus\_trader/docs/concepts/overview.md at develop \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/blob/develop/docs/concepts/overview.md](https://github.com/nautechsystems/nautilus_trader/blob/develop/docs/concepts/overview.md)  
51. Live Trading \- NautilusTrader, [https\://nautilustrader.io/docs/latest/concepts/live/](https://nautilustrader.io/docs/latest/concepts/live/)  
52. Benchmarking AI Agent Frameworks in 2026: AutoAgents (Rust) vs, [https\://dev.to/saivishwak/benchmarking-ai-agent-frameworks-in-2026-autoagents-rust-vs-langchain-langgraph-llamaindex-338f](https://dev.to/saivishwak/benchmarking-ai-agent-frameworks-in-2026-autoagents-rust-vs-langchain-langgraph-llamaindex-338f)  
53. EDGAR API Guide: Free SEC Filings & XBRL Data (No Key), [https\://edgarscout.com/edgar-api/](https://edgarscout.com/edgar-api/)  
54. Why AI Agents Fail: 3 Failure Modes That Cost You Tokens and Time, [https\://dev.to/aws/why-ai-agents-fail-3-failure-modes-that-cost-you-tokens-and-time-1flb](https://dev.to/aws/why-ai-agents-fail-3-failure-modes-that-cost-you-tokens-and-time-1flb)  
55. Massive vs Alpaca Market Data: API Comparison (2026), [https\://massive.com/compare/massive-vs-alpaca](https://massive.com/compare/massive-vs-alpaca)  
56. The Hidden Cost of AI Agents: Tokens, Tools, Retries, and Latency, [https\://dev.to/raju\_dandigam/the-hidden-cost-of-ai-agents-tokens-tools-retries-and-latency-aj6](https://dev.to/raju_dandigam/the-hidden-cost-of-ai-agents-tokens-tools-retries-and-latency-aj6)  
57. nautilus\_trader/docs/concepts/data/catalog.md at develop \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/blob/develop/docs/concepts/data/catalog.md](https://github.com/nautechsystems/nautilus_trader/blob/develop/docs/concepts/data/catalog.md)  
58. Cache \- NautilusTrader, [https\://nautilustrader.io/docs/latest/concepts/cache/](https://nautilustrader.io/docs/latest/concepts/cache/)  
59. Instruments \- NautilusTrader, [https\://nautilustrader.io/docs/latest/concepts/instruments/](https://nautilustrader.io/docs/latest/concepts/instruments/)  
60. NMS Exchanges 23/5 Overnight (Dec 6, 2026\) \- Alpaca Docs, [https\://docs.alpaca.markets/us/docs/nms-exchanges-235-overnight-dec-6-2026](https://docs.alpaca.markets/us/docs/nms-exchanges-235-overnight-dec-6-2026)  
61. 23/5 US Equities Trading Starts Dec 6, 2026: What to Know, [https\://www\.niceactimize.com/blog/trading-in-us-equities-from-december-6-2026-current-state-versus-future-state-overnight](https://www.niceactimize.com/blog/trading-in-us-equities-from-december-6-2026-current-state-versus-future-state-overnight)  
62. Understanding the New Intraday Margin Requirements \| FINRA.org, [https\://www\.finra.org/investors/insights/intraday-margin-requirements](https://www.finra.org/investors/insights/intraday-margin-requirements)  
63. Alpaca supports 23/5 trading as US exchanges join the overnight, [https\://alpaca.markets/blog/alpaca-enables-23-5-trading/](https://alpaca.markets/blog/alpaca-enables-23-5-trading/)  
64. Execution Reconciliation \- NautilusTrader, [https\://nautilustrader.io/docs/latest/concepts/execution/reconciliation/](https://nautilustrader.io/docs/latest/concepts/execution/reconciliation/)  
65. nautilus\_trader/docs/concepts/execution/reconciliation.md at develop, [https\://github.com/nautechsystems/nautilus\_trader/blob/develop/docs/concepts/execution/reconciliation.md](https://github.com/nautechsystems/nautilus_trader/blob/develop/docs/concepts/execution/reconciliation.md)  
66. Form 1099-DA 2026: Crypto Cost Basis Reporting Explained, [https\://bettehochberger.com/quickies/form-1099-da-2026-crypto-cost-basis-11413/](https://bettehochberger.com/quickies/form-1099-da-2026-crypto-cost-basis-11413/)  
67. How Crypto Is Taxed in 2026: Capital Gains, Income, [https\://reedcorp.tax/helpful-guides/crypto/crypto-tax-basics-2026/](https://reedcorp.tax/helpful-guides/crypto/crypto-tax-basics-2026/)  
68. Polygon.io API Review (Now Massive): Pricing, Features, Data, [https\://blog.itick.org/market-data/polygon-io-api-review-massive](https://blog.itick.org/market-data/polygon-io-api-review-massive)  
69. Databento, Massive (Polygon.io), FMP, EODHD \- Wayland Zhang, [https\://waylandz.com/quant-book-en/Data-Provider-Comparison/](https://waylandz.com/quant-book-en/Data-Provider-Comparison/)  
70. Polygon.io Pricing 2026: Plans, Limits & Alternatives \| QVeris Guides, [https\://qveris.ai/guides/polygon-pricing-optimized](https://qveris.ai/guides/polygon-pricing-optimized)  
71. Finnhub API Pricing, Free Limits and Alternatives (2026) \- Edgrapi, [https\://edgrapi.com/blog/finnhub-api](https://edgrapi.com/blog/finnhub-api)  
72. Pricing \| Databento, [https\://databento.com/pricing?ref=alpaca.markets](https://databento.com/pricing?ref=alpaca.markets)  
73. Databento \- NautilusTrader, [https\://nautilustrader.io/docs/latest/integrations/databento/](https://nautilustrader.io/docs/latest/integrations/databento/)  
74. Free Stock Market API: 7 Real Options in 2026 (Tested), [https\://dev.to/kevin\_menesesgonzlez/free-stock-market-api-7-real-options-in-2026-tested-48b7](https://dev.to/kevin_menesesgonzlez/free-stock-market-api-7-real-options-in-2026-tested-48b7)  
75. Best financial news API for trading 2026: 5 compared \| APITube.io, [https\://apitube.io/blog/post/best-financial-news-api-trading](https://apitube.io/blog/post/best-financial-news-api-trading)  
76. The Top 3 Differences between Polygon and Alpaca Data Plans, [https\://alpaca.markets/learn/the-top-3-differences-between-polygon-and-alpaca-data-plans](https://alpaca.markets/learn/the-top-3-differences-between-polygon-and-alpaca-data-plans)  
77. NMS Exchanges 23/5 Overnight (Dec 6, 2026\) \- Alpaca Docs, [https\://docs.alpaca.markets/us/docs/nms-exchanges-235-overnight-dec-6-2026-faq](https://docs.alpaca.markets/us/docs/nms-exchanges-235-overnight-dec-6-2026-faq)  
78. SEC EDGAR API: Rate Limits, Endpoints & Clean JSON (2026), [https\://edgrapi.com/blog/sec-edgar-api](https://edgrapi.com/blog/sec-edgar-api)  
79. SEC EDGAR CompanyFacts API & CIK JSON \- DealCharts, [https\://dealcharts.org/edgar-api](https://dealcharts.org/edgar-api)  
80. SEC EDGAR API in Python: Free Endpoints, Limits, Examples, [https\://dataimpulse.com/blog/sec-edgar-api/](https://dataimpulse.com/blog/sec-edgar-api/)  
81. Best Real-Time Stock Market Data APIs in 2026 \| Comparis... \| FMP, [https\://site.financialmodelingprep.com/education/other/best-realtime-stock-market-data-apis-in-](https://site.financialmodelingprep.com/education/other/best-realtime-stock-market-data-apis-in-)  
82. Market Data API Pricing Compared \- MarketParquet, [https\://marketparquet.com/guides/market-data-api-pricing](https://marketparquet.com/guides/market-data-api-pricing)  
83. The 2026 Market Data API Scorecard: Comparing 6 Leading Providers, [https\://eodhd.com/financial-academy/financial-faq/the-2026-market-data-api-scorecard-comparing-6-leading-providers](https://eodhd.com/financial-academy/financial-faq/the-2026-market-data-api-scorecard-comparing-6-leading-providers)  
84. Best Stock News API in 2026: 8 Options Compared (Pricing, Speed, [https\://newsdata.io/blog/best-stock-news-api/](https://newsdata.io/blog/best-stock-news-api/)  
85. File No. SR-FINRA-2025-017\] Self-Regulatory Organizations, [https\://www\.sec.gov/files/rules/sro/finra/2026/34-105226.pdf](https://www.sec.gov/files/rules/sro/finra/2026/34-105226.pdf)  
86. FINRA PDT Rule Removal 2026: What US Traders Need to Know, [https\://www\.quantinsti.com/articles/finra-pdt-rule-removal-2026/](https://www.quantinsti.com/articles/finra-pdt-rule-removal-2026/)  
87. Pattern Day Trader (PDT) Rule Change: What's New \| E\*TRADE, [https\://us.etrade.com/knowledge/library/margin/pattern-day-trading-rule-change](https://us.etrade.com/knowledge/library/margin/pattern-day-trading-rule-change)  
88. U.S. Stock Trading Now Runs 23 Hours a Day, Five Days a Week, [https\://www\.nasdaq.com/press-release/us-stock-trading-now-runs-23-hours-day-five-days-week-2026-12-07](https://www.nasdaq.com/press-release/us-stock-trading-now-runs-23-hours-day-five-days-week-2026-12-07)  
89. 23/5 Stock Trading Starts Dec. 6: What Changes for You, [https\://www\.apriem.com/23-5-trading-what-changes/](https://www.apriem.com/23-5-trading-what-changes/)  
90. Form 1099-DA: What Your Exchange Reports and What to Do (2026), [https\://coinledger.io/blog/form-1099-da](https://coinledger.io/blog/form-1099-da)  
91. How to Report Cryptocurrency Sales on Form 1099-DA \- BoomTax, [https\://boomtax.com/tax-forms/1099-b-cryptocurrency](https://boomtax.com/tax-forms/1099-b-cryptocurrency)  
92. f1099da.pdf \- IRS, [https\://www\.irs.gov/pub/irs-pdf/f1099da.pdf](https://www.irs.gov/pub/irs-pdf/f1099da.pdf)  
93. Form 1099-DA for Crypto in 2026: What Taxpayers and Issuers, [https\://www\.withum.com/resources/form-1099-da-for-crypto-in-2026-what-taxpayers-and-issuers-need-to-know/](https://www.withum.com/resources/form-1099-da-for-crypto-in-2026-what-taxpayers-and-issuers-need-to-know/)  
94. Dependency and Supply Chain Security Policy \- NautilusTrader, [https\://nautilustrader.io/security/supply-chain/](https://nautilustrader.io/security/supply-chain/)  
95. nautilus\_trader/osv-scanner.toml at develop \- GitHub, [https\://github.com/nautechsystems/nautilus\_trader/blob/develop/osv-scanner.toml](https://github.com/nautechsystems/nautilus_trader/blob/develop/osv-scanner.toml)  
96. nautilus\_trader\_upstream/docs/concepts/strategies.md at develop, [https\://github.com/nicezic/nautilus\_trader\_upstream/blob/develop/docs/concepts/strategies.md](https://github.com/nicezic/nautilus_trader_upstream/blob/develop/docs/concepts/strategies.md)  
97. Top Agent Frameworks To Use in 2026: A Comparison \- Splunk, [https\://www\.splunk.com/en\_us/blog/learn/agent-frameworks.html](https://www.splunk.com/en_us/blog/learn/agent-frameworks.html)  
98. TauricResearch/TradingAgents \- AI Ka School, [https\://www\.aikaschool.com/news/d-aHR0cHM6Ly9naXRodWIuY29tL1RhdXJpY1Jlc2VhcmNoL1RyYWRpbmdBZ2VudHM](https://www.aikaschool.com/news/d-aHR0cHM6Ly9naXRodWIuY29tL1RhdXJpY1Jlc2VhcmNoL1RyYWRpbmdBZ2VudHM)  
99. The best AI agent frameworks in 2026 \- LangChain, [https\://www\.langchain.com/resources/ai-agent-frameworks](https://www.langchain.com/resources/ai-agent-frameworks)  
100. NautilusTrader: open-source algorithmic trading platform, [https\://nautilustrader.io/](https://nautilustrader.io/)

[image1]: <data:image/png;base64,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>