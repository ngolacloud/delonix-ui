-- The live proof of slice 0.2: row-level security is not a comment in a file.
--
-- Run against a database where `migrations/` has already been applied BY A
-- NON-SUPERUSER OWNER. The owner matters: a superuser bypasses every policy, so
-- a proof run as one proves nothing. FORCE ROW LEVEL SECURITY is precisely what
-- makes the owner obey, and the owner is what every migration and maintenance
-- script runs as.
--
-- Every check raises instead of printing, so `psql -v ON_ERROR_STOP=1` turns a
-- broken invariant into a failed exit code.

\set ON_ERROR_STOP on

-- Two organisations, inserted by the owner with the platform escape on.
BEGIN;
SET LOCAL delonix_ui.platform = 'on';
INSERT INTO organisations (id, slug, name, status, created_ms, updated_ms) VALUES
    ('11111111-1111-1111-1111-111111111111', 'alfa',  'Alfa',  'active', 0, 0),
    ('22222222-2222-2222-2222-222222222222', 'bravo', 'Bravo', 'active', 0, 0);
COMMIT;

-- T1 — the owner, with a tenant context, sees ONE row. This is FORCE working:
--      without it the owner would see both and every migration would be a leak.
BEGIN;
SET LOCAL delonix_ui.organisation = '11111111-1111-1111-1111-111111111111';
DO $$
DECLARE n integer; s text;
BEGIN
    SELECT count(*), max(slug) INTO n, s FROM organisations;
    IF n <> 1 OR s <> 'alfa' THEN
        RAISE EXCEPTION 'T1 FAILED: owner with context Alfa saw % row(s) (%), expected 1 (alfa)', n, s;
    END IF;
END
$$;
COMMIT;

-- T2 — the other tenant sees the other row, and only it.
BEGIN;
SET LOCAL delonix_ui.organisation = '22222222-2222-2222-2222-222222222222';
DO $$
DECLARE n integer; s text;
BEGIN
    SELECT count(*), max(slug) INTO n, s FROM organisations;
    IF n <> 1 OR s <> 'bravo' THEN
        RAISE EXCEPTION 'T2 FAILED: context Bravo saw % row(s) (%), expected 1 (bravo)', n, s;
    END IF;
END
$$;
COMMIT;

-- T3 — no context at all denies. Fail closed: an unset tenant is not "all".
BEGIN;
DO $$
DECLARE n integer;
BEGIN
    SELECT count(*) INTO n FROM organisations;
    IF n <> 0 THEN
        RAISE EXCEPTION 'T3 FAILED: with no tenant context, % row(s) were visible, expected 0', n;
    END IF;
END
$$;
COMMIT;

-- T4 — the context does NOT survive the transaction. `SET LOCAL` is the whole
--      reason a pooled connection cannot carry one request's tenant into the next.
BEGIN;
DO $$
DECLARE n integer;
BEGIN
    SELECT count(*) INTO n FROM organisations;
    IF n <> 0 THEN
        RAISE EXCEPTION 'T4 FAILED: the previous transaction''s context leaked — % row(s) visible', n;
    END IF;
END
$$;
COMMIT;

-- T5 — the platform escape sees everything, and it is one line to audit.
BEGIN;
SET LOCAL delonix_ui.platform = 'on';
DO $$
DECLARE n integer;
BEGIN
    SELECT count(*) INTO n FROM organisations;
    IF n <> 2 THEN
        RAISE EXCEPTION 'T5 FAILED: the platform context saw % row(s), expected 2', n;
    END IF;
END
$$;
COMMIT;

-- T8 — the application role holds none of the three powers that would make the
--      policies decorative.
DO $$
DECLARE r record;
BEGIN
    SELECT rolsuper, rolbypassrls INTO r FROM pg_roles WHERE rolname = 'delonix_ui_app';
    IF r.rolsuper OR r.rolbypassrls THEN
        RAISE EXCEPTION 'T8 FAILED: delonix_ui_app is superuser=% bypassrls=%', r.rolsuper, r.rolbypassrls;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_tables
                WHERE tablename = 'organisations' AND tableowner = 'delonix_ui_app') THEN
        RAISE EXCEPTION 'T8 FAILED: delonix_ui_app owns the table it is supposed to be constrained by';
    END IF;
END
$$;

\echo 'RLS proof (owner): T1..T5, T8 passed'
