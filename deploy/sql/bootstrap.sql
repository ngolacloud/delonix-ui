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

-- PostgreSQL 15 and later no longer let just anyone create in `public`.
GRANT CREATE, USAGE ON SCHEMA public TO delonix_ui_owner;
GRANT USAGE ON SCHEMA public TO delonix_ui_app;

-- Anything the owner creates from now on is readable-by-grant only: the app role
-- gets nothing by default, and each migration grants exactly what its table needs.
ALTER DEFAULT PRIVILEGES FOR ROLE delonix_ui_owner IN SCHEMA public
    REVOKE ALL ON TABLES FROM delonix_ui_app;

\echo 'bootstrap: delonix_ui_owner and delonix_ui_app are present'
