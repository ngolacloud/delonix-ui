#!/usr/bin/env bash
# Runs the live RLS proof: bootstrap, migrate as a NON-SUPERUSER owner, prove.
#
# The whole point is the owner. A proof run as a superuser proves nothing,
# because a superuser bypasses every policy; FORCE ROW LEVEL SECURITY exists so
# that the owner — which is what every migration and maintenance script runs as —
# obeys them too.
#
#   CI:     PSQL="psql -h 127.0.0.1 -U postgres" scripts/rls_proof.sh
#   local:  PSQL="delonix exec -i <container> psql -U postgres" scripts/rls_proof.sh
#
# `set -e` is not enough on its own here: a failure inside a pipeline would be
# swallowed, so every step is its own line and psql runs with ON_ERROR_STOP.
set -euo pipefail

DB="${DB:-delonix_ui_proof}"
PSQL="${PSQL:-psql}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# `$PSQL` carries the connection only (host, or the container hop); each function
# adds its own user, so neither can inherit the other's identity by accident.
run_super() { PGPASSWORD="${SUPERPASS:-}" $PSQL -v ON_ERROR_STOP=1 -q \
                  -U "${SUPERUSER:-postgres}" -d "$DB" -f - ; }
# The owner connects AS ITSELF. `SET ROLE` from a superuser session would keep the
# session's superuser attribute for the purposes of RLS, and the proof would then
# pass for the wrong reason.
run_owner() { PGPASSWORD=change-me-owner $PSQL -v ON_ERROR_STOP=1 -q \
                  -U delonix_ui_owner -d "$DB" -f - ; }
# The identity the server connects as in production.
run_app()   { PGPASSWORD=change-me-app   $PSQL -v ON_ERROR_STOP=1 -q \
                  -U delonix_ui_app -d "$DB" -f - ; }

echo "1/4 bootstrap (superuser)"
run_super < "$ROOT/deploy/sql/bootstrap.sql"

echo "2/4 migrations (owner, not superuser)"
for m in "$ROOT"/migrations/*.sql; do
    echo "    $(basename "$m")"
    run_owner < "$m"
done

echo "3/4 proof as the owner (not superuser)"
run_owner < "$ROOT/scripts/rls_proof.sql"

echo "4/4 proof as the application role"
run_app < "$ROOT/scripts/rls_proof_app.sql"
