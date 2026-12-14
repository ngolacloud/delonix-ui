-- Organisation grants live on the organisation, and a grant flows down the
-- hierarchy, never up. ADR-0024 D2, refining ADR-0005 D1.
--
-- WHY THIS MIGRATION EXISTS, measured against the schema slice 1.1 shipped:
--
-- ADR-0005 D1 says grants live on projects, and D5 gives the organisation owner
-- powers that are about no project at all — billing, the identity binding, the
-- price book. With no organisation-level grant in the model, slice 1.1 read
-- "holding the role anywhere in the organisation" as holding it, and the
-- `CHECK` below used to accept 'organisation_owner' on a project. Those two
-- facts together are a privilege escalation inside one organisation: whoever
-- holds `access.grant` on a single project could insert an 'organisation_owner'
-- row on that project and reach billing. Proved, in the domain crate:
--
--     decide(billing.manage, "organisation",
--            held{ organisation_wide: [organisation_owner] })  -> Ok
--
-- It never crossed an organisation — the line that matters most held — but it
-- was wider than D5 reads, and it was reachable by a project administrator.

-- ---------------------------------------------------------------------------
-- scope: tenant — a team's role across the whole organisation (ADR-0024 D2)
-- ---------------------------------------------------------------------------
-- The same five names as `team_project_roles`, because at this level any of
-- them is meaningful: "viewer of everything we run" is a real grant, and so is
-- "project administrator of every project". What is NOT meaningful is the other
-- direction, which is why the project table's CHECK is narrowed below.
CREATE TABLE team_organisation_roles (
    organisation_id uuid NOT NULL REFERENCES organisations (id),
    team_id         uuid NOT NULL,
    role            text NOT NULL CHECK (role IN (
                        'viewer', 'developer', 'operator',
                        'project_admin', 'organisation_owner')),
    granted_ms      bigint NOT NULL,
    granted_by      uuid NOT NULL,
    PRIMARY KEY (team_id, role),
    FOREIGN KEY (organisation_id, team_id) REFERENCES teams (organisation_id, id),
    FOREIGN KEY (organisation_id, granted_by) REFERENCES users (organisation_id, id)
);

CREATE INDEX team_organisation_roles_team_idx
    ON team_organisation_roles (organisation_id, team_id);

ALTER TABLE team_organisation_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE team_organisation_roles FORCE ROW LEVEL SECURITY;

CREATE POLICY own ON team_organisation_roles
    USING (organisation_id = delonix_ui_current_organisation())
    WITH CHECK (organisation_id = delonix_ui_current_organisation());

CREATE POLICY platform ON team_organisation_roles
    USING (delonix_ui_is_platform())
    WITH CHECK (delonix_ui_is_platform());

-- No UPDATE, for the same reason as the project grants: a grant is added or
-- removed, never edited, so that "who had this role last Tuesday" has an answer.
GRANT SELECT, INSERT, DELETE ON team_organisation_roles TO delonix_ui_app;

-- ---------------------------------------------------------------------------
-- The project table stops accepting the organisation role
-- ---------------------------------------------------------------------------
-- This is the half that closes the escalation, and it closes it in the schema
-- rather than in the application: an INSERT that the gate of ADR-0005 D3 somehow
-- let through still cannot write this row. Dropping and re-adding is deliberate
-- — a narrowed CHECK is validated against the existing rows, so a deployment
-- that already holds such a grant fails here, loudly, instead of carrying it.
ALTER TABLE team_project_roles DROP CONSTRAINT team_project_roles_role_check;

ALTER TABLE team_project_roles ADD CONSTRAINT team_project_roles_role_check
    CHECK (role IN ('viewer', 'developer', 'operator', 'project_admin'));
