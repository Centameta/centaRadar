-- Phase 0 schema draft. Event clocks are UTC Unix nanoseconds.
BEGIN;

CREATE TABLE pit_documents (
    document_id text PRIMARY KEY,
    source_class text NOT NULL,
    raw_blob_key text NOT NULL,
    event_period_end_ts_ns bigint NOT NULL,
    published_or_accepted_ts_ns bigint NOT NULL,
    ingested_ts_ns bigint NOT NULL
);
CREATE INDEX pit_documents_as_of_idx
    ON pit_documents (published_or_accepted_ts_ns, ingested_ts_ns);

CREATE TABLE pit_pointers (
    pointer_id text PRIMARY KEY,
    document_id text NOT NULL REFERENCES pit_documents,
    cleaned_extract text NOT NULL
);
CREATE INDEX pit_pointers_document_idx ON pit_pointers (document_id);

CREATE TABLE analyst_memos (
    run_id text NOT NULL,
    analyst text NOT NULL,
    as_of_ts_ns bigint NOT NULL,
    generated_ts_ns bigint NOT NULL,
    payload jsonb NOT NULL,
    PRIMARY KEY (run_id, analyst)
);
CREATE INDEX analyst_memos_as_of_idx ON analyst_memos (generated_ts_ns, as_of_ts_ns);

CREATE TABLE research_signals (
    run_id text PRIMARY KEY,
    instrument_id text NOT NULL,
    as_of_ts_ns bigint NOT NULL,
    generated_ts_ns bigint NOT NULL,
    payload jsonb NOT NULL
);
CREATE INDEX research_signals_as_of_idx
    ON research_signals (instrument_id, generated_ts_ns, as_of_ts_ns);

CREATE TABLE decision_outcomes (
    run_id text NOT NULL REFERENCES research_signals,
    horizon text NOT NULL,
    settled_ts_ns bigint NOT NULL,
    payload jsonb NOT NULL,
    PRIMARY KEY (run_id, horizon)
);
CREATE INDEX decision_outcomes_as_of_idx ON decision_outcomes (settled_ts_ns);

CREATE TABLE execution_audit (
    audit_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_ts_ns bigint NOT NULL,
    event_type text NOT NULL,
    payload jsonb NOT NULL
);
CREATE INDEX execution_audit_as_of_idx ON execution_audit (event_ts_ns);

CREATE TABLE tax_lots (
    lot_id text PRIMARY KEY,
    wallet_id text NOT NULL,
    asset_id text NOT NULL,
    acquired_ts_ns bigint NOT NULL,
    quantity numeric NOT NULL,
    basis_usd numeric NOT NULL,
    fee_fmv_usd numeric NOT NULL,
    covered_2026_flag boolean NOT NULL,
    transfer_link_id text,
    lot_method text NOT NULL
);
CREATE INDEX tax_lots_as_of_idx ON tax_lots (wallet_id, acquired_ts_ns);

COMMIT;
