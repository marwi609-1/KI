-- Wird von PostgreSQL nur beim ersten Start mit leerem Volume ausgeführt.

CREATE TABLE cases (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    status      text NOT NULL DEFAULT 'eingegangen'
                CHECK (status IN ('eingegangen', 'rueckfrage', 'abgelehnt', 'berechnet', 'fehler')),
    employer    text,
    trip        jsonb NOT NULL,
    issues      jsonb,
    calculation jsonb,
    total       numeric(12, 2),
    report_path text,
    error       text,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    -- Einen Betrag gibt es nur für berechnete Vorgänge.
    CHECK ((status = 'berechnet') = (total IS NOT NULL))
);

CREATE TABLE receipts (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    case_id      bigint NOT NULL REFERENCES cases (id),
    filename     text NOT NULL,
    mime_type    text,
    sha256       char(64) NOT NULL,
    storage_path text NOT NULL,
    duplicate_of bigint REFERENCES receipts (id),
    text         text,
    extraction   jsonb,
    llm_model    text,
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX receipts_sha256 ON receipts (sha256);
CREATE INDEX receipts_case_id ON receipts (case_id);

-- Legt einen Beleg an und erkennt Dubletten. Die Sperre verhindert, dass zwei
-- gleichzeitig eingereichte gleiche Dateien beide als Original gelten.
-- Belege aus technisch gescheiterten Vorgängen zählen nicht, sonst wäre ein
-- zweiter Versuch mit derselben Datei nie erstattungsfähig.
CREATE FUNCTION register_receipt(
    p_case_id bigint, p_filename text, p_mime_type text, p_sha256 text, p_storage_path text
) RETURNS TABLE (receipt_id bigint, is_duplicate boolean)
LANGUAGE plpgsql AS $$
DECLARE
    v_original bigint;
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended(p_sha256, 0));
    SELECT r.id INTO v_original
    FROM receipts r JOIN cases c ON c.id = r.case_id
    WHERE r.sha256 = p_sha256 AND r.duplicate_of IS NULL AND c.status <> 'fehler'
    ORDER BY r.id
    LIMIT 1;
    RETURN QUERY
        INSERT INTO receipts (case_id, filename, mime_type, sha256, storage_path, duplicate_of)
        VALUES (p_case_id, p_filename, p_mime_type, p_sha256, p_storage_path, v_original)
        RETURNING id, duplicate_of IS NOT NULL;
END $$;

-- Baut die Anfrage an die Engine genau in der Form von CalculationRequest.
CREATE FUNCTION engine_request(p_case_id bigint) RETURNS jsonb
LANGUAGE sql STABLE AS $$
    SELECT jsonb_build_object(
        'employer', c.employer,
        'trip', c.trip,
        'receipts', COALESCE((
            SELECT jsonb_agg(jsonb_build_object(
                'id', r.id,
                'filename', r.filename,
                'sha256', r.sha256,
                'duplicate_of', r.duplicate_of,
                'text', r.text,
                'extraction', r.extraction
            ) ORDER BY r.id)
            FROM receipts r WHERE r.case_id = c.id
        ), '[]'::jsonb)
    )
    FROM cases c WHERE c.id = p_case_id
$$;
