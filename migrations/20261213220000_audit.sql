-- The audit log: append-only, hash-chained, written before the effect.
-- Slice 0.4 (ADR-0013 D1, D2, D6).
--
-- Three things are enforced here rather than in Rust, because an audit log that
-- depends on the application behaving is not an audit log:
--
--   1. the application role may INSERT and SELECT, and may UPDATE exactly four
--      columns — the outcome and what comes with it. It may never DELETE.
--   2. a trigger refuses a second completion, and refuses any change to the
--      recorded intent. Column privileges stop the wrong column; the trigger
--      stops the right column at the wrong time.
--   3. row-level security scopes the log to its organisation, like everything
--      else (D6), FORCEd so the owner is not exempt.
--
-- What the chain covers, said plainly: `intent_hash` chains the INTENT — who
-- asked for what, and what the two decisions were. The outcome is written
-- afterwards by design (D1), so it cannot be inside the chained hash; it gets
-- `record_hash`, computed once at completion over the intent hash and the
-- outcome, and the trigger allows it to be written exactly once. An alteration
-- of an outcome after export is detectable by the SIEM receiver (D5); an
-- alteration before export is detectable by comparing `record_hash`. Neither is
-- as strong as the chain, and saying so is better than implying otherwise.

-- ---------------------------------------------------------------------------
-- scope: tenant — the chain head, one row per organisation
-- ---------------------------------------------------------------------------
-- Separate from the records so that taking the next sequence number and reading
-- the previous hash is ONE row lock, not a scan of the log. Two commands racing
-- in the same organisation serialise here, which is what makes the sequence
-- gapless and the chain single-threaded.
CREATE TABLE audit_chain (
    organisation uuid PRIMARY KEY REFERENCES organisations (id),
    next_seq     bigint NOT NULL DEFAULT 1 CHECK (next_seq >= 1),
    head_hash    bytea CHECK (head_hash IS NULL OR length(head_hash) = 32)
);

ALTER TABLE audit_chain ENABLE ROW LEVEL SECURITY;
ALTER TABLE audit_chain FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON audit_chain
    USING (organisation = delonix_ui_current_organisation())
    WITH CHECK (organisation = delonix_ui_current_organisation());

CREATE POLICY platform ON audit_chain
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

GRANT SELECT, INSERT, UPDATE ON audit_chain TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- scope: tenant — the records
-- ---------------------------------------------------------------------------
CREATE TABLE audit_records (
    id            uuid PRIMARY KEY,
    organisation  uuid NOT NULL REFERENCES organisations (id),
    chain_seq     bigint NOT NULL CHECK (chain_seq >= 1),

    started_ms    bigint NOT NULL,

    -- Who asked. `actor` is the subject as the identity provider gave it; the
    -- session is kept so a compromised session can be traced, and it is never
    -- rendered beside the actor in the product (ADR-0004 D3).
    actor_kind    text NOT NULL CHECK (actor_kind IN ('user', 'api_key', 'service_account', 'webhook')),
    actor         text NOT NULL CHECK (length(actor) BETWEEN 1 AND 320),
    session       text,
    as_platform   boolean NOT NULL DEFAULT false,

    -- What was asked. Structured, not a sentence: ADR-0013 D4's questions are
    -- queries because of this (`arguments` is jsonb, already redacted).
    command       text NOT NULL CHECK (length(command) BETWEEN 1 AND 200),
    object        text NOT NULL,
    effect        text NOT NULL CHECK (effect IN ('mutate', 'destroy')),
    arguments     jsonb NOT NULL,
    redacted      integer NOT NULL DEFAULT 0 CHECK (redacted >= 0),

    -- The two decisions, and the rule that produced each. NULL while pending,
    -- and deliberately so: ADR-0021 put the audit OUTSIDE authorization, so that
    -- a refusal is recorded too. At the moment the record is written, neither
    -- decision has been taken yet. They are therefore part of the completion,
    -- covered by `record_hash` and not by the chain — the honest consequence of
    -- the order those two ADRs fixed, written here rather than faked with a
    -- placeholder value at insert time.
    authz         text,
    admission     text,

    -- The chain, over the intent.
    previous_hash bytea CHECK (previous_hash IS NULL OR length(previous_hash) = 32),
    intent_hash   bytea NOT NULL CHECK (length(intent_hash) = 32),

    -- The outcome: the only part that is written later, and the only part the
    -- application role may ever change.
    outcome       text NOT NULL CHECK (outcome IN ('pending', 'succeeded', 'failed', 'refused')),
    detail        text,
    finished_ms   bigint,
    record_hash   bytea CHECK (record_hash IS NULL OR length(record_hash) = 32),

    UNIQUE (organisation, chain_seq),
    -- A finished record has everything a finished record has; a pending one has
    -- none of it. There is no half-finished state to interpret later.
    CONSTRAINT finished_together CHECK (
        (outcome = 'pending'
            AND finished_ms IS NULL AND record_hash IS NULL
            AND authz IS NULL AND admission IS NULL)
        OR (outcome <> 'pending'
            AND finished_ms IS NOT NULL AND record_hash IS NOT NULL
            AND authz IS NOT NULL AND admission IS NOT NULL)
    )
);

-- The log is read by time within an organisation, and by actor. Both are the
-- questions of ADR-0013 D4, and both would otherwise scan.
CREATE INDEX audit_records_time_idx ON audit_records (organisation, started_ms DESC, id);
CREATE INDEX audit_records_actor_idx ON audit_records (organisation, actor, started_ms DESC);
-- "every destructive leaf against this environment last month" — a partial
-- index, because destructive commands are the minority and the ones asked about.
CREATE INDEX audit_records_destroy_idx ON audit_records (organisation, started_ms DESC)
    WHERE effect = 'destroy';
-- "what is still pending" — the records a crash left behind (D1).
CREATE INDEX audit_records_pending_idx ON audit_records (organisation, started_ms)
    WHERE outcome = 'pending';

ALTER TABLE audit_records ENABLE ROW LEVEL SECURITY;
ALTER TABLE audit_records FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON audit_records
    USING (organisation = delonix_ui_current_organisation())
    WITH CHECK (organisation = delonix_ui_current_organisation());

CREATE POLICY platform ON audit_records
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

-- ---------------------------------------------------------------------------
-- Append-only, by privilege
-- ---------------------------------------------------------------------------
-- No DELETE, ever, for the application role: retention is a platform job and
-- will be a separate, audited path. UPDATE is granted on four columns only, so
-- rewriting who asked for what is not a bug away — it is not permitted.
GRANT SELECT, INSERT ON audit_records TO delonix_ui_app;
GRANT UPDATE (outcome, detail, finished_ms, record_hash, authz, admission)
    ON audit_records TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- Append-only, by trigger
-- ---------------------------------------------------------------------------
-- Column privileges stop the wrong column. This stops the right column at the
-- wrong time: completing a record twice, un-completing one, or moving it to
-- another organisation's chain. It runs for every role, the owner included.
CREATE FUNCTION audit_records_append_only() RETURNS trigger
    LANGUAGE plpgsql AS
$$
BEGIN
    IF OLD.outcome <> 'pending' THEN
        RAISE EXCEPTION 'audit record % is already %, and an audit record is completed once',
            OLD.id, OLD.outcome
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF NEW.outcome = 'pending' THEN
        RAISE EXCEPTION 'an audit record cannot return to pending (record %)', OLD.id
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    IF ROW (NEW.id, NEW.organisation, NEW.chain_seq, NEW.started_ms, NEW.actor_kind, NEW.actor,
            NEW.session, NEW.as_platform, NEW.command, NEW.object, NEW.effect, NEW.arguments,
            NEW.redacted, NEW.previous_hash, NEW.intent_hash)
       IS DISTINCT FROM
       ROW (OLD.id, OLD.organisation, OLD.chain_seq, OLD.started_ms, OLD.actor_kind, OLD.actor,
            OLD.session, OLD.as_platform, OLD.command, OLD.object, OLD.effect, OLD.arguments,
            OLD.redacted, OLD.previous_hash, OLD.intent_hash)
    THEN
        RAISE EXCEPTION 'the recorded intent of audit record % is immutable', OLD.id
            USING ERRCODE = 'integrity_constraint_violation';
    END IF;
    RETURN NEW;
END
$$;

CREATE TRIGGER audit_records_append_only
    BEFORE UPDATE ON audit_records
    FOR EACH ROW EXECUTE FUNCTION audit_records_append_only();

-- A DELETE trigger as well, because a future GRANT by a tired hand should not be
-- enough. Retention will drop whole partitions as the owner, with this trigger
-- disabled in the same transaction and that fact recorded — not by a row-by-row
-- delete from the application.
CREATE FUNCTION audit_records_no_delete() RETURNS trigger
    LANGUAGE plpgsql AS
$$
BEGIN
    RAISE EXCEPTION 'audit records are not deleted (record %); see ADR-0013 D2 on retention', OLD.id
        USING ERRCODE = 'integrity_constraint_violation';
END
$$;

CREATE TRIGGER audit_records_no_delete
    BEFORE DELETE ON audit_records
    FOR EACH ROW EXECUTE FUNCTION audit_records_no_delete();
