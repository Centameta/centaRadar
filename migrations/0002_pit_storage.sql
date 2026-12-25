BEGIN;

CREATE TABLE public.pit_raw_blobs (
    raw_bytes bytea NOT NULL,
    blob_key text GENERATED ALWAYS AS (encode(sha256(raw_bytes), 'hex')) STORED PRIMARY KEY
);

ALTER TABLE public.pit_documents
    ADD FOREIGN KEY (raw_blob_key) REFERENCES public.pit_raw_blobs (blob_key),
    ADD CHECK (btrim(document_id) <> ''),
    ADD CHECK (btrim(source_class) <> '');

CREATE FUNCTION public.pit_reject_mutation() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog
AS $$
BEGIN
    RAISE EXCEPTION 'PIT storage is append-only' USING ERRCODE = '55000';
END;
$$;

CREATE TRIGGER pit_blobs_append_only
BEFORE UPDATE OR DELETE OR TRUNCATE ON public.pit_raw_blobs
FOR EACH STATEMENT EXECUTE FUNCTION public.pit_reject_mutation();
CREATE TRIGGER pit_documents_append_only
BEFORE UPDATE OR DELETE OR TRUNCATE ON public.pit_documents
FOR EACH STATEMENT EXECUTE FUNCTION public.pit_reject_mutation();
CREATE TRIGGER pit_pointers_append_only
BEFORE UPDATE OR DELETE OR TRUNCATE ON public.pit_pointers
FOR EACH STATEMENT EXECUTE FUNCTION public.pit_reject_mutation();

CREATE FUNCTION public.pit_archive_document(
    id text, source text, period_end bigint, publication bigint, ingestion bigint, raw bytea
) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog
AS $$
DECLARE
    key text := encode(sha256(raw), 'hex');
BEGIN
    INSERT INTO public.pit_raw_blobs (raw_bytes) VALUES (raw)
    ON CONFLICT (blob_key) DO NOTHING;
    IF NOT EXISTS (
        SELECT FROM public.pit_raw_blobs AS b WHERE b.blob_key = key AND b.raw_bytes = raw
    ) THEN
        RAISE EXCEPTION 'PIT raw content does not match stored blob' USING ERRCODE = '23514';
    END IF;
    INSERT INTO public.pit_documents (
        document_id, source_class, raw_blob_key, event_period_end_ts_ns,
        published_or_accepted_ts_ns, ingested_ts_ns
    ) VALUES (id, source, key, period_end, publication, ingestion);
END;
$$;

CREATE FUNCTION public.pit_archive_pointer(id text, extract_text text) RETURNS text
LANGUAGE sql SECURITY DEFINER SET search_path = pg_catalog
BEGIN ATOMIC
    INSERT INTO public.pit_pointers (pointer_id, document_id, cleaned_extract)
    VALUES (
        encode(sha256(convert_to(jsonb_build_array(id, extract_text)::text, 'UTF8')), 'hex'),
        id, extract_text
    )
    RETURNING pointer_id;
END;

CREATE FUNCTION public.pit_document_at(id text, as_of_ts_ns bigint)
RETURNS TABLE (
    document_id text, source_class text, raw_blob_key text, event_period_end_ts_ns bigint,
    published_or_accepted_ts_ns bigint, ingested_ts_ns bigint, raw_bytes bytea
)
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog
AS $$
BEGIN
    IF id IS NULL OR as_of_ts_ns IS NULL THEN
        RAISE EXCEPTION 'PIT document read requires an ID and cutoff' USING ERRCODE = '22004';
    END IF;
    RETURN QUERY
    SELECT d.document_id, d.source_class, d.raw_blob_key, d.event_period_end_ts_ns,
           d.published_or_accepted_ts_ns, d.ingested_ts_ns, b.raw_bytes
    FROM public.pit_documents AS d
    JOIN public.pit_raw_blobs AS b ON b.blob_key = d.raw_blob_key
    WHERE d.document_id = id
      AND d.published_or_accepted_ts_ns <= as_of_ts_ns
      AND d.ingested_ts_ns <= as_of_ts_ns;
END;
$$;

CREATE FUNCTION public.pit_pointer_at(id text, as_of_ts_ns bigint)
RETURNS TABLE (pointer_id text, document_id text, cleaned_extract text)
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog
AS $$
BEGIN
    IF id IS NULL OR as_of_ts_ns IS NULL THEN
        RAISE EXCEPTION 'PIT pointer read requires an ID and cutoff' USING ERRCODE = '22004';
    END IF;
    RETURN QUERY
    SELECT p.pointer_id, p.document_id, p.cleaned_extract
    FROM public.pit_pointers AS p
    JOIN public.pit_documents AS d ON d.document_id = p.document_id
    WHERE p.pointer_id = id
      AND d.published_or_accepted_ts_ns <= as_of_ts_ns
      AND d.ingested_ts_ns <= as_of_ts_ns;
END;
$$;

CREATE FUNCTION public.pit_utc_date_start_ns(input text) RETURNS bigint
LANGUAGE plpgsql IMMUTABLE SET search_path = pg_catalog
AS $$
DECLARE
    parts text[] := regexp_match(input, '^([0-9]{4})-([0-9]{1,2})-([0-9]{1,2})$');
BEGIN
    IF parts IS NULL OR parts[1] = '0000' THEN
        RAISE EXCEPTION 'Expected calendar date YYYY-M-D or YYYY-MM-DD' USING ERRCODE = '22007';
    END IF;
    RETURN (make_date(parts[1]::int, parts[2]::int, parts[3]::int) - DATE '1970-01-01')::bigint
        * 86400000000000;
END;
$$;

REVOKE ALL ON public.pit_raw_blobs, public.pit_documents, public.pit_pointers FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION public.pit_reject_mutation(),
    public.pit_archive_document(text, text, bigint, bigint, bigint, bytea),
    public.pit_archive_pointer(text, text),
    public.pit_document_at(text, bigint),
    public.pit_pointer_at(text, bigint)
FROM PUBLIC;

COMMIT;
