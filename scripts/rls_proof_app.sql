-- The same proof, from the identity the server actually connects as.
--
-- Run as `delonix_ui_app`, not by `SET ROLE` from the owner: the owner is not
-- a member of the app role and must not be made one. A proof that needs a
-- privilege the product does not grant is proving a different product.

\set ON_ERROR_STOP on

-- T6 — the application role is scoped the same way...
BEGIN;
SET LOCAL ROLE delonix_ui_app;
SET LOCAL delonix_ui.organisation = '11111111-1111-1111-1111-111111111111';
DO $$
DECLARE n integer; s text;
BEGIN
    SELECT count(*), max(slug) INTO n, s FROM organisations;
    IF n <> 1 OR s <> 'alfa' THEN
        RAISE EXCEPTION 'T6 FAILED: the app role saw % row(s) (%), expected 1 (alfa)', n, s;
    END IF;
END
$$;
COMMIT;

-- T7 — ...and may not write the tenant root, because only SELECT was granted.
BEGIN;
SET LOCAL ROLE delonix_ui_app;
SET LOCAL delonix_ui.organisation = '11111111-1111-1111-1111-111111111111';
DO $$
BEGIN
    BEGIN
        UPDATE organisations SET name = 'stolen'
         WHERE id = '11111111-1111-1111-1111-111111111111';
        RAISE EXCEPTION 'T7 FAILED: the app role updated the tenant root; only SELECT is granted';
    EXCEPTION WHEN insufficient_privilege THEN
        NULL; -- refused, as it should be
    END;
END
$$;
ROLLBACK;

\echo 'RLS proof (app role): T6, T7 passed'
