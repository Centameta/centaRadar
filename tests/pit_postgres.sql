BEGIN;

SET LOCAL TIME ZONE 'America/New_York';
SET LOCAL DateStyle = 'SQL, DMY';

DO $$
DECLARE
    cutoff bigint := public.pit_utc_date_start_ns('2024-7-5');
    payload bytea := decode('0001c0ff', 'hex');
    publication_offset integer;
    ingestion_offset integer;
    doc_id text;
    ptr_id text;
    expected boolean;
    stored bytea;
    extract_text text;
    cases integer := 0;
BEGIN
    IF cutoff <> 1720137600000000000
        OR cutoff <> public.pit_utc_date_start_ns('2024-07-05')
        OR public.pit_utc_date_start_ns('1969-12-31') <> -86400000000000 THEN
        RAISE EXCEPTION 'Date normalization did not produce UTC midnight nanoseconds';
    END IF;
    BEGIN
        PERFORM public.pit_utc_date_start_ns('2023-02-29');
        RAISE EXCEPTION 'Invalid leap day accepted';
    EXCEPTION WHEN datetime_field_overflow THEN NULL;
    END;
    BEGIN
        PERFORM public.pit_utc_date_start_ns(' 2024-7-5');
        RAISE EXCEPTION 'Malformed date accepted';
    EXCEPTION WHEN invalid_datetime_format THEN NULL;
    END;
    BEGIN
        PERFORM public.pit_utc_date_start_ns('9999-12-31');
        RAISE EXCEPTION 'Out-of-range nanoseconds accepted';
    EXCEPTION WHEN numeric_value_out_of_range THEN NULL;
    END;

    FOR publication_offset IN -2..2 LOOP
        FOR ingestion_offset IN -2..2 LOOP
            doc_id := format('fixture-%s-%s', publication_offset, ingestion_offset);
            PERFORM public.pit_archive_document(
                doc_id, 'filing', cutoff + 100, cutoff + publication_offset,
                cutoff + ingestion_offset, payload
            );
            ptr_id := public.pit_archive_pointer(doc_id, 'fixture extract');
            expected := publication_offset <= 0 AND ingestion_offset <= 0;

            SELECT d.raw_bytes INTO stored FROM public.pit_document_at(doc_id, cutoff) AS d;
            IF FOUND <> expected OR (expected AND stored IS DISTINCT FROM payload) THEN
                RAISE EXCEPTION 'Document mismatch at publication %, ingestion %',
                    publication_offset, ingestion_offset;
            END IF;
            SELECT p.cleaned_extract INTO extract_text FROM public.pit_pointer_at(ptr_id, cutoff) AS p;
            IF FOUND <> expected OR (expected AND extract_text IS DISTINCT FROM 'fixture extract') THEN
                RAISE EXCEPTION 'Pointer mismatch at publication %, ingestion %',
                    publication_offset, ingestion_offset;
            END IF;
            cases := cases + 1;
        END LOOP;
    END LOOP;

    IF (SELECT count(*) FROM public.pit_raw_blobs) <> 1
        OR (SELECT count(DISTINCT pointer_id) FROM public.pit_pointers) <> cases THEN
        RAISE EXCEPTION 'Raw bytes did not deduplicate or pointers lost parent identity';
    END IF;
    BEGIN
        PERFORM public.pit_document_at(doc_id, NULL);
        RAISE EXCEPTION 'Document read accepted NULL cutoff';
    EXCEPTION WHEN null_value_not_allowed THEN NULL;
    END;
    BEGIN
        PERFORM public.pit_pointer_at(ptr_id, NULL);
        RAISE EXCEPTION 'Pointer read accepted NULL cutoff';
    EXCEPTION WHEN null_value_not_allowed THEN NULL;
    END;
    BEGIN
        UPDATE public.pit_documents SET ingested_ts_ns = cutoff;
        RAISE EXCEPTION 'Document clock was mutable';
    EXCEPTION WHEN object_not_in_prerequisite_state THEN NULL;
    END;
    BEGIN
        UPDATE public.pit_raw_blobs SET raw_bytes = ''::bytea;
        RAISE EXCEPTION 'Raw bytes were mutable';
    EXCEPTION WHEN object_not_in_prerequisite_state THEN NULL;
    END;
    RAISE NOTICE 'Passed % PostgreSQL PIT cases (documents and pointers); zero post-cutoff leaks', cases;
END;
$$;

CREATE ROLE pit_fixture_reader NOLOGIN;
GRANT EXECUTE ON FUNCTION public.pit_document_at(text, bigint),
    public.pit_pointer_at(text, bigint) TO pit_fixture_reader;
SET LOCAL ROLE pit_fixture_reader;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.pit_document_at('fixture-0-0', 1720137600000000000))
        OR EXISTS (SELECT FROM public.pit_document_at('fixture-0-1', 1720137600000000000)) THEN
        RAISE EXCEPTION 'Reader did not get expected PIT-filtered rows';
    END IF;
    IF has_table_privilege('public.pit_documents', 'SELECT')
        OR has_table_privilege('public.pit_pointers', 'SELECT')
        OR has_table_privilege('public.pit_raw_blobs', 'SELECT')
        OR has_table_privilege('public.execution_audit', 'INSERT')
        OR has_function_privilege(
            'public.pit_archive_document(text,text,bigint,bigint,bigint,bytea)', 'EXECUTE'
        ) THEN
        RAISE EXCEPTION 'Reader received excess privileges';
    END IF;
END;
$$;

ROLLBACK;
