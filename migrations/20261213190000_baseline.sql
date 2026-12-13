-- The baseline: the roles, the tenant context convention, and the one table
-- every other table will hang off. Slice 0.2 (ADR-0002 D3, ADR-0005 D4).
--
-- Two independent layers guard tenant isolation (ADR-0005): the application's
-- scope check, and what is below. This file is what is below, and it has to hold
-- on its own — a forgotten scope in a query written a year from now is caught
-- here or it is not caught at all.
--
-- The tenant context is per TRANSACTION (`SET LOCAL`), never per connection: the
-- pool would otherwise carry one request's organisation into the next, which is a
-- cross-tenant leak that only appears under load.

-- ---------------------------------------------------------------------------
-- The roles are a precondition, not a product of this file
-- ---------------------------------------------------------------------------
-- They are created once by `deploy/sql/bootstrap.sql`, run by a superuser. This
-- migration therefore never needs CREATEROLE — a migration role that can create
-- roles can create itself a better one, and then every policy below is advisory.
--
-- Missing roles fail here, loudly, rather than later and quietly: a GRANT to a
-- role that does not exist is an error anyway, and this says why.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'delonix_ui_app') THEN
        RAISE EXCEPTION
            'role delonix_ui_app is missing — run deploy/sql/bootstrap.sql first (as a superuser)';
    END IF;
    IF (SELECT rolsuper OR rolbypassrls FROM pg_roles WHERE rolname = current_user) THEN
        RAISE EXCEPTION
            'migrations must not run as a superuser or a BYPASSRLS role (current_user = %): '
            'FORCE ROW LEVEL SECURITY would not constrain them, and ADR-0005 D4 rests on it',
            current_user;
    END IF;
END
$$;

-- ---------------------------------------------------------------------------
-- The tenant context
-- ---------------------------------------------------------------------------
-- `delonix_ui.organisation` carries the organisation of the current transaction.
-- It is set from the validated session and from nowhere else (ADR-0005 D2): no
-- handler accepts an organisation from a path, a body or a header.
--
-- `delonix_ui.platform` is the deliberate escape for a platform administrator
-- acting inside an organisation (ADR-0004 D5). It is just-in-time, time-boxed and
-- recorded in that organisation's own audit log; the policy below is the only
-- place it is honoured, so there is exactly one line to audit.
--
-- `true` as the second argument to `current_setting` means "NULL if unset" rather
-- than an error, so an unset context denies instead of exploding — fail closed,
-- and fail legibly.

CREATE FUNCTION delonix_ui_current_organisation() RETURNS uuid
    LANGUAGE sql STABLE AS
$$ SELECT nullif(current_setting('delonix_ui.organisation', true), '')::uuid $$;

CREATE FUNCTION delonix_ui_is_platform() RETURNS boolean
    LANGUAGE sql STABLE AS
$$ SELECT coalesce(current_setting('delonix_ui.platform', true), '') = 'on' $$;

-- ---------------------------------------------------------------------------
-- scope: tenant — the tenant root itself (ADR-0005 D1)
-- ---------------------------------------------------------------------------
CREATE TABLE organisations (
    id         uuid PRIMARY KEY,
    slug       text NOT NULL UNIQUE
               CHECK (slug ~ '^[a-z0-9][a-z0-9-]{1,38}[a-z0-9]$'),
    name       text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    status     text NOT NULL CHECK (status IN ('active', 'suspended')),
    created_ms bigint NOT NULL,
    updated_ms bigint NOT NULL
);

CREATE INDEX organisations_created_idx ON organisations (created_ms, id);

ALTER TABLE organisations ENABLE ROW LEVEL SECURITY;
ALTER TABLE organisations FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON organisations
    USING (id = delonix_ui_current_organisation());

CREATE POLICY platform ON organisations
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

-- An organisation reads itself; it never writes itself. Creation, suspension and
-- deletion are platform transactions.
GRANT SELECT ON organisations TO delonix_ui_app;

-- Note: `_sqlx_migrations` is created by the migrator itself, not by this file,
-- and holds no tenant data. It is mentioned only so a reader does not go looking
-- for a policy on it.
