#!/usr/bin/env python3
"""The RLS gate — ADR-0005 D4, the gate of slice 0.2.

Reads `migrations/*.sql` and refuses a schema change that would leave the second
isolation layer off. The rule the application cannot enforce about itself:

  * every `CREATE TABLE` is declared `-- scope: tenant` or `-- scope: global`;
  * a `tenant` table has ENABLE **and** FORCE row level security, and at least
    one policy;
  * a `global` table says why, in the same line, so the exception is argued and
    not merely taken;
  * no migration grants `BYPASSRLS` or `SUPERUSER`, disables RLS, or grants to
    `PUBLIC`.

The marker is explicit on purpose. Guessing tenancy from a column name works
until the first table that scopes by something else, and then it is a gate that
is confidently wrong.

    scripts/rls_gate.py              check the migrations
    scripts/rls_gate.py --self-test  plant every violation and require a refusal
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MIGRATIONS = ROOT / "migrations"

# `[ \t]` and not `\s`: with comments blanked out, a `\s*` after `^` happily
# crosses the blank lines above the statement and reports the wrong line, which
# then makes the marker search look in the wrong place. Measured, not imagined —
# it is in the self-test below.
CREATE_TABLE = re.compile(
    r"^[ \t]*CREATE[ \t]+TABLE[ \t]+(?:IF[ \t]+NOT[ \t]+EXISTS[ \t]+)?([a-z_][a-z0-9_]*)",
    re.IGNORECASE | re.MULTILINE)
MARKER = re.compile(r"^\s*--\s*scope:\s*(tenant|global)\b(.*)$", re.IGNORECASE)

# Checked on the *stripped* text (comments and string literals blanked), so that
# a word inside a message or a column name is not mistaken for a grant. The first
# version of this gate did exactly that and refused its own migration — both
# cases are in the self-test now.
ROLE_STMT = re.compile(r"^\s*(?:CREATE|ALTER)\s+(?:ROLE|USER|GROUP)\b", re.IGNORECASE)
ROLE_ATTRS = [
    (re.compile(r"(?<!NO)\bBYPASSRLS\b", re.IGNORECASE),
     "grants BYPASSRLS — a role that steps over a policy makes every policy advisory"),
    (re.compile(r"(?<!NO)\bSUPERUSER\b", re.IGNORECASE),
     "grants SUPERUSER — a superuser ignores every policy in this file"),
]
ANYWHERE = [
    (re.compile(r"\bDISABLE\s+ROW\s+LEVEL\s+SECURITY\b", re.IGNORECASE),
     "disables row level security"),
    (re.compile(r"\bGRANT\s+[^;]*\bTO\s+PUBLIC\b", re.IGNORECASE),
     "grants to PUBLIC"),
]


def strip_noise(sql: str) -> str:
    """Blank out `--` comments, /* */ comments and 'string literals', keeping
    every byte's position so reported line numbers stay true."""
    out = list(sql)
    i, n = 0, len(sql)
    while i < n:
        two = sql[i:i + 2]
        if two == "--":
            while i < n and sql[i] != "\n":
                out[i] = " "
                i += 1
        elif two == "/*":
            while i < n and sql[i:i + 2] != "*/":
                if sql[i] != "\n":
                    out[i] = " "
                i += 1
            for j in range(i, min(i + 2, n)):
                out[j] = " "
            i += 2
        elif sql[i] == "'":
            out[i] = " "
            i += 1
            while i < n:
                if sql[i] == "'" and sql[i:i + 2] == "''":
                    out[i] = out[i + 1] = " "
                    i += 2
                    continue
                was_quote = sql[i] == "'"
                if sql[i] != "\n":
                    out[i] = " "
                i += 1
                if was_quote:
                    break
        else:
            i += 1
    return "".join(out)


def check_sql(name: str, sql: str) -> list[str]:
    bad: list[str] = []
    lines = sql.splitlines()
    clean = strip_noise(sql)

    for pattern, why in ANYWHERE:
        for m in pattern.finditer(clean):
            i = clean[: m.start()].count("\n") + 1
            bad.append(f"{name}:{i}: {why}\n      {lines[i - 1].strip()}")

    # Role attributes count only inside a CREATE/ALTER ROLE statement.
    pos = 0
    for stmt in clean.split(";"):
        if ROLE_STMT.match(stmt):
            for pattern, why in ROLE_ATTRS:
                m = pattern.search(stmt)
                if m:
                    i = clean[: pos + m.start()].count("\n") + 1
                    bad.append(f"{name}:{i}: {why}\n      {lines[i - 1].strip()}")
        pos += len(stmt) + 1

    for m in CREATE_TABLE.finditer(clean):
        table = m.group(1)
        line_no = clean[: m.start()].count("\n") + 1

        # The marker is the nearest `-- scope:` comment above the statement,
        # searching back only through the comment block that introduces it.
        scope = reason = None
        for j in range(line_no - 2, max(-1, line_no - 40), -1):
            mk = MARKER.match(lines[j])
            if mk:
                scope, reason = mk.group(1).lower(), mk.group(2).strip(" -—\t")
                break
        if scope is None:
            bad.append(f"{name}:{line_no}: table `{table}` has no `-- scope: tenant` or "
                       f"`-- scope: global` marker above it (ADR-0005 D4)")
            continue

        if scope == "global":
            if len(reason) < 8:
                bad.append(f"{name}:{line_no}: table `{table}` is `scope: global` with no reason — "
                           f"write why on the same line, so the exception is argued")
            continue

        body = clean[m.start():]
        want = [
            (re.compile(rf"ALTER\s+TABLE\s+{table}\s+ENABLE\s+ROW\s+LEVEL\s+SECURITY", re.I),
             f"`ALTER TABLE {table} ENABLE ROW LEVEL SECURITY`"),
            (re.compile(rf"ALTER\s+TABLE\s+{table}\s+FORCE\s+ROW\s+LEVEL\s+SECURITY", re.I),
             f"`ALTER TABLE {table} FORCE ROW LEVEL SECURITY` — without FORCE the owner "
             f"(and therefore every migration and maintenance script) ignores the policies"),
            (re.compile(rf"CREATE\s+POLICY\s+\w+\s+ON\s+{table}\b", re.I),
             f"at least one `CREATE POLICY ... ON {table}` — RLS with no policy denies "
             f"everything, which is a different bug, not safety"),
        ]
        for pattern, what in want:
            if not pattern.search(body):
                bad.append(f"{name}:{line_no}: tenant table `{table}` is missing {what}")
    return bad


def load() -> list[tuple[str, str]]:
    if not MIGRATIONS.is_dir():
        raise SystemExit("rls gate: no migrations/ directory")
    return [(p.name, p.read_text()) for p in sorted(MIGRATIONS.glob("*.sql"))]


def self_test(files: list[tuple[str, str]]) -> int:
    plants = [
        ("a tenant table with no ENABLE",
         "-- scope: tenant\nCREATE TABLE t (id uuid);\n"
         "ALTER TABLE t FORCE ROW LEVEL SECURITY;\nCREATE POLICY own ON t USING (true);\n"),
        ("a tenant table with no FORCE",
         "-- scope: tenant\nCREATE TABLE t (id uuid);\n"
         "ALTER TABLE t ENABLE ROW LEVEL SECURITY;\nCREATE POLICY own ON t USING (true);\n"),
        ("a tenant table with no policy",
         "-- scope: tenant\nCREATE TABLE t (id uuid);\n"
         "ALTER TABLE t ENABLE ROW LEVEL SECURITY;\nALTER TABLE t FORCE ROW LEVEL SECURITY;\n"),
        ("a table with no scope marker at all",
         "CREATE TABLE t (id uuid);\n"),
        ("a global table with no reason",
         "-- scope: global\nCREATE TABLE t (id uuid);\n"),
        ("a role granted BYPASSRLS",
         "CREATE ROLE r BYPASSRLS;\n"),
        ("a role granted SUPERUSER",
         "CREATE ROLE r SUPERUSER;\n"),
        ("row level security switched off",
         "ALTER TABLE organisations DISABLE ROW LEVEL SECURITY;\n"),
        ("a grant to PUBLIC",
         "GRANT SELECT ON organisations TO PUBLIC;\n"),
        ("the marker belonging to a distant table, not this one",
         "-- scope: tenant\nCREATE TABLE a (id uuid);\n"
         "ALTER TABLE a ENABLE ROW LEVEL SECURITY;\nALTER TABLE a FORCE ROW LEVEL SECURITY;\n"
         "CREATE POLICY own ON a USING (true);\n" + "-- filler\n" * 45 + "CREATE TABLE b (id uuid);\n"),
    ]
    failures = 0
    for what, sql in plants:
        if check_sql("planted.sql", sql):
            print(f"  caught: {what}")
        else:
            print(f"  NOT CAUGHT: {what}")
            failures += 1

    # Regressions: three ways this gate was wrong before it was right.
    regressions = [
        ("a word inside a string literal is not a grant",
         "DO $$ BEGIN RAISE EXCEPTION 'run this as a superuser, never with BYPASSRLS'; END $$;\n"),
        ("a column named rolbypassrls is not a grant",
         "DO $$ BEGIN PERFORM rolsuper, rolbypassrls FROM pg_roles; END $$;\n"),
        ("blank lines above a statement do not move its line number",
         "-- scope: tenant\n-- a comment block\n\n\nCREATE TABLE t (id uuid);\n"
         "ALTER TABLE t ENABLE ROW LEVEL SECURITY;\nALTER TABLE t FORCE ROW LEVEL SECURITY;\n"
         "CREATE POLICY own ON t USING (true);\n"),
    ]
    for what, sql in regressions:
        if check_sql("planted.sql", sql):
            print(f"  FALSE POSITIVE: {what}")
            failures += 1
        else:
            print(f"  no false positive: {what}")

    # A correct table must NOT be flagged: a gate that refuses everything is useless.
    ok = ("-- scope: tenant\nCREATE TABLE t (id uuid);\n"
          "ALTER TABLE t ENABLE ROW LEVEL SECURITY;\n"
          "ALTER TABLE t FORCE ROW LEVEL SECURITY;\n"
          "CREATE POLICY own ON t USING (true);\n"
          "-- scope: global — a lookup table of currency codes, the same for everyone\n"
          "CREATE TABLE currencies (code text PRIMARY KEY);\n")
    if check_sql("planted.sql", ok):
        print("  FALSE POSITIVE: a correct migration was refused")
        failures += 1
    else:
        print("  passes a correct migration (no false positive)")

    real = [b for n, s in files for b in check_sql(n, s)]
    if real:
        print("  NOT CLEAN: the migrations as they stand already fail the gate")
        failures += 1
    else:
        print("  clean: the migrations as they stand pass")
    return failures


def main() -> int:
    files = load()
    if "--self-test" in sys.argv:
        print(f"rls gate self-test over {len(files)} migration(s):")
        failures = self_test(files)
        if failures:
            print(f"\nrls gate: SELF-TEST FAILED — {failures} case(s).")
            return 1
        print("\nrls gate: self-test passed — every violation is refused.")
        return 0

    bad = [b for name, sql in files for b in check_sql(name, sql)]
    if bad:
        print(f"rls gate: {len(bad)} problem(s)\n")
        for b in bad:
            print("    " + b)
        print("\nSee docs/adr/0005-authorization-is-one-check-with-the-database-underneath.md D4")
        return 1
    print(f"rls gate: {len(files)} migration(s), every table declared and every tenant table forced.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
