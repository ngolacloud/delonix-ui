-- Run ONCE, by a database superuser, before the first migration.
--
-- This file exists so that `migrations/` never needs CREATEROLE. A migration
-- role that can create roles can create itself a better one, and then the whole
-- of ADR-0005 D4 rests on nobody noticing. Role creation is a deployment act
-- with a human behind it; schema change is the application's.
--
--   psql -v ON_ERROR_STOP=1 -U postgres -d delonix_ui -f deploy/sql/bootstrap.sql
--
-- Passwords here are placeholders: in production both roles authenticate the way
-- the deployment chose (a secret, a client certificate, IAM), and neither is ever
-- written into a manifest in Git (ADR-0014 D5).

\set ON_ERROR_STOP on

-- The owner of the schema. Runs migrations. NOT a superuser, so that
-- FORCE ROW LEVEL SECURITY constrains it too — which is the entire point: a
-- maintenance script run by the owner must not be able to read across tenants.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'delonix_ui_owner') THEN
        CREATE ROLE delonix_ui_owner LOGIN
            NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS
            PASSWORD 'change-me-owner';
    END IF;
END
$$;

-- What the server connects as. Owns nothing, creates nothing, and holds only the
-- grants each migration gives it, table by table.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'delonix_ui_app') THEN
        CREATE ROLE delonix_ui_app LOGIN
            NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS
            PASSWORD 'change-me-app';
    END IF;
END
$$;

-- The platform capability, as a ROLE and not as a setting.
--
-- `delonix_ui.platform` (the baseline migration) is the escape hatch of
-- ADR-0004 D5: a platform administrator acting inside somebody else's
-- organisation. It was a bare session setting, and a session setting is
-- something the application role can set for itself — measured on 2026-12-14:
-- as `delonix_ui_app`, one `set_config('delonix_ui.platform','on',true)` turned
-- a scoped transaction that saw ONE organisation into one that saw every
-- organisation.
--
-- That defeats the point of the second layer. ADR-0005 D4 promises a layer that
-- is not derived from the application's own correctness; a switch the
-- application can flip is derived from it entirely, and any SQL injection or
-- one careless `set_config` becomes a fleet-wide read.
--
-- So the switch now needs two things at once: the setting AND membership of
-- this role, which the application role does not have and cannot grant itself.
-- NOLOGIN: nobody connects as it, it is held.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'delonix_ui_platform') THEN
        CREATE ROLE delonix_ui_platform NOLOGIN
            NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;
    END IF;
END
$$;

-- Held by the owner, which is what runs the platform transactions a deployment
-- needs (creating an organisation, suspending one). A human platform
-- administrator gets a login role of their own and this granted to it, which is
-- the just-in-time, time-boxed act ADR-0004 D5 describes — never the
-- application's pooled connection.
GRANT delonix_ui_platform TO delonix_ui_owner;

-- And it is stated rather than assumed: if the application role ever ends up a
-- member of this, the whole arrangement is back to a flippable switch.
DO $$
BEGIN
    IF pg_has_role('delonix_ui_app', 'delonix_ui_platform', 'USAGE') THEN
        RAISE EXCEPTION
            'delonix_ui_app is a member of delonix_ui_platform — the tenant '
            'isolation of ADR-0005 D4 would be a setting the application can set';
    END IF;
END
$$;

-- PostgreSQL 15 and later no longer let just anyone create in `public`.
GRANT CREATE, USAGE ON SCHEMA public TO delonix_ui_owner;
GRANT USAGE ON SCHEMA public TO delonix_ui_app;

-- Anything the owner creates from now on is readable-by-grant only: the app role
-- gets nothing by default, and each migration grants exactly what its table needs.
ALTER DEFAULT PRIVILEGES FOR ROLE delonix_ui_owner IN SCHEMA public
    REVOKE ALL ON TABLES FROM delonix_ui_app;

\echo 'bootstrap: delonix_ui_owner, delonix_ui_app and delonix_ui_platform are present'
