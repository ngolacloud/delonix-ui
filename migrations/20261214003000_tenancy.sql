-- Tenancy: users, teams, projects, and the roles a team holds on a project.
-- Slice 1.1 (ADR-0005 D1, D5; ADR-0004 D1).
--
-- ADR-0005 D1 fixed the shape:
--
--     organisation  →  project  →  environment  →  the engine's own objects
--
-- and fixed where grants live: on the project. A user is a member of teams; a
-- team holds a role on a project; a user's effective permission is the union of
-- their teams' roles on the project that owns the path to the object — and the
-- empty union is denial.
--
-- This file is the second isolation layer for that model (ADR-0005 D4). It has
-- to hold on its own: the application check above it is written by people, and
-- the whole reason for two layers is that they fail for different reasons.
--
-- Two things are deliberately NOT here:
--
--   * `environments` and the grant of reach from a project into an environment.
--     An environment is the unit of reach (ADR-0003) and arrives with its
--     transport and its capability probe in slice 1.5; a table whose only
--     column today would be an id is a table whose shape slice 1.5 would have
--     to change anyway.
--   * the grants for destructive actions (ADR-0005 D5). No command in this
--     product destroys anything yet, and an empty grant table is
--     indistinguishable from none: the resolution in `iam/domain` denies every
--     destructive permission outright, which is the fail-closed answer, and the
--     table lands in the slice that first needs it.

-- ---------------------------------------------------------------------------
-- scope: tenant — a person, as the directory knows them (ADR-0004 D1)
-- ---------------------------------------------------------------------------
-- The subject is the directory's, not ours: we never mint an identity. The
-- unique key is (organisation, subject) and not the subject alone, because the
-- same human at two customers is two users with two sets of grants, and
-- collapsing them is how one customer's operator reaches another's fleet.
--
-- `email` is stored for display and for the audit trail, never for matching: an
-- email changes, is reused, and is claimable by whoever controls the domain.
CREATE TABLE users (
    id              uuid PRIMARY KEY,
    organisation_id uuid NOT NULL REFERENCES organisations (id),
    subject         text NOT NULL CHECK (length(subject) BETWEEN 1 AND 255),
    email           text NOT NULL CHECK (length(email) BETWEEN 3 AND 320),
    display_name    text NOT NULL CHECK (length(display_name) BETWEEN 1 AND 160),
    status          text NOT NULL CHECK (status IN ('active', 'suspended', 'deprovisioned')),
    created_ms      bigint NOT NULL,
    updated_ms      bigint NOT NULL,
    UNIQUE (organisation_id, subject),
    -- A foreign key needs a unique constraint on exactly the columns it
    -- references. Referencing the PAIR is what makes a membership that mixes
    -- two organisations impossible to write, so this redundant-looking key is
    -- the one doing the work.
    UNIQUE (organisation_id, id)
);

CREATE INDEX users_organisation_idx ON users (organisation_id, created_ms, id);

ALTER TABLE users ENABLE ROW LEVEL SECURITY;
ALTER TABLE users FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON users
    USING (organisation_id = delonix_ui_current_organisation())
    WITH CHECK (organisation_id = delonix_ui_current_organisation());

CREATE POLICY platform ON users
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

GRANT SELECT, INSERT ON users TO delonix_ui_app;
GRANT UPDATE (email, display_name, status, updated_ms) ON users TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- scope: tenant — a team, which is what a role is granted to (ADR-0005 D1)
-- ---------------------------------------------------------------------------
-- Roles are never granted to a person directly. One indirection costs a join and
-- buys the only question that matters during an incident — "who can do this?" —
-- a single answer per team instead of a scan of every user.
CREATE TABLE teams (
    id              uuid PRIMARY KEY,
    organisation_id uuid NOT NULL REFERENCES organisations (id),
    slug            text NOT NULL
                    CHECK (slug ~ '^[a-z0-9][a-z0-9-]{1,38}[a-z0-9]$'),
    name            text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    created_ms      bigint NOT NULL,
    updated_ms      bigint NOT NULL,
    UNIQUE (organisation_id, slug),
    UNIQUE (organisation_id, id)
);

ALTER TABLE teams ENABLE ROW LEVEL SECURITY;
ALTER TABLE teams FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON teams
    USING (organisation_id = delonix_ui_current_organisation())
    WITH CHECK (organisation_id = delonix_ui_current_organisation());

CREATE POLICY platform ON teams
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

GRANT SELECT, INSERT ON teams TO delonix_ui_app;
GRANT UPDATE (name, updated_ms) ON teams TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- scope: tenant — a project, the unit of work and of cost (ADR-0005 D1)
-- ---------------------------------------------------------------------------
CREATE TABLE projects (
    id              uuid PRIMARY KEY,
    organisation_id uuid NOT NULL REFERENCES organisations (id),
    slug            text NOT NULL
                    CHECK (slug ~ '^[a-z0-9][a-z0-9-]{1,38}[a-z0-9]$'),
    name            text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    status          text NOT NULL CHECK (status IN ('active', 'archived')),
    created_ms      bigint NOT NULL,
    updated_ms      bigint NOT NULL,
    UNIQUE (organisation_id, slug),
    UNIQUE (organisation_id, id)
);

CREATE INDEX projects_organisation_idx ON projects (organisation_id, slug);

ALTER TABLE projects ENABLE ROW LEVEL SECURITY;
ALTER TABLE projects FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON projects
    USING (organisation_id = delonix_ui_current_organisation())
    WITH CHECK (organisation_id = delonix_ui_current_organisation());

CREATE POLICY platform ON projects
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

GRANT SELECT, INSERT ON projects TO delonix_ui_app;
GRANT UPDATE (name, status, updated_ms) ON projects TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- scope: tenant — who is in a team
-- ---------------------------------------------------------------------------
-- `organisation_id` is carried here rather than reached through `team_id`
-- because the policy has to be true of the row itself. A policy that joins to
-- another table to find its tenant is a policy that depends on that table's
-- policy being right, and then the second layer is derived from itself.
--
-- The composite foreign keys pin the pair: a membership cannot name a team from
-- one organisation and a user from another, and that is enforced by the
-- database rather than by whoever writes the insert.
CREATE TABLE team_members (
    organisation_id uuid NOT NULL REFERENCES organisations (id),
    team_id         uuid NOT NULL,
    user_id         uuid NOT NULL,
    added_ms        bigint NOT NULL,
    PRIMARY KEY (team_id, user_id),
    FOREIGN KEY (organisation_id, team_id) REFERENCES teams (organisation_id, id),
    FOREIGN KEY (organisation_id, user_id) REFERENCES users (organisation_id, id)
);

CREATE INDEX team_members_user_idx ON team_members (organisation_id, user_id);

ALTER TABLE team_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE team_members FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON team_members
    USING (organisation_id = delonix_ui_current_organisation())
    WITH CHECK (organisation_id = delonix_ui_current_organisation());

CREATE POLICY platform ON team_members
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

GRANT SELECT, INSERT, DELETE ON team_members TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- scope: tenant — the grant itself: a team's role on a project (ADR-0005 D5)
-- ---------------------------------------------------------------------------
-- The role is a text column with a CHECK rather than an enum type, and the five
-- values are repeated in `iam/domain`. Two copies of a list is a thing to be
-- suspicious of, so: the Rust test `every_role_name_round_trips` asserts the
-- list matches this CHECK, by reading this file. One of them is the law and the
-- other is proven to agree with it.
CREATE TABLE team_project_roles (
    organisation_id uuid NOT NULL REFERENCES organisations (id),
    team_id         uuid NOT NULL,
    project_id      uuid NOT NULL,
    role            text NOT NULL CHECK (role IN (
                        'viewer', 'developer', 'operator',
                        'project_admin', 'organisation_owner')),
    granted_ms      bigint NOT NULL,
    granted_by      uuid NOT NULL,
    PRIMARY KEY (team_id, project_id, role),
    FOREIGN KEY (organisation_id, team_id) REFERENCES teams (organisation_id, id),
    FOREIGN KEY (organisation_id, project_id) REFERENCES projects (organisation_id, id),
    FOREIGN KEY (organisation_id, granted_by) REFERENCES users (organisation_id, id)
);

CREATE INDEX team_project_roles_project_idx
    ON team_project_roles (organisation_id, project_id);

ALTER TABLE team_project_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE team_project_roles FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON team_project_roles
    USING (organisation_id = delonix_ui_current_organisation())
    WITH CHECK (organisation_id = delonix_ui_current_organisation());

CREATE POLICY platform ON team_project_roles
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

-- No UPDATE: a grant is added or removed, never edited. An edited grant has no
-- history, and "who had this role last Tuesday" is the question an incident
-- asks first.
GRANT SELECT, INSERT, DELETE ON team_project_roles TO delonix_ui_app;
