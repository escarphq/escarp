#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

: "${POSTGRES_USER:?}" "${POSTGRES_DB:?}"
: "${RHEMON_DATABASE_USER:?Set the database role of the API}"
: "${RHEMON_DATABASE_PASSWORD:?Set the database password of the API}"

if [ "$RHEMON_DATABASE_USER" = "$POSTGRES_USER" ]; then
	echo "RHEMON_DATABASE_USER must differ from POSTGRES_USER" >&2
	exit 1
fi

psql --no-psqlrc --quiet -v ON_ERROR_STOP=1 --username="$POSTGRES_USER" --dbname="$POSTGRES_DB" <<'SQL'
\getenv api_role RHEMON_DATABASE_USER
\getenv api_password RHEMON_DATABASE_PASSWORD

SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = :'api_role' AND rolsuper) AS api_role_is_superuser \gset
\if :api_role_is_superuser
\warn 'The API role is a superuser; demoting it.'
\endif

BEGIN;

SELECT format('CREATE ROLE %I', :'api_role')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = :'api_role') \gexec

SELECT format(
    'ALTER ROLE %I WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS INHERIT PASSWORD %L',
    :'api_role', :'api_password'
) \gexec

SELECT format('REVOKE %I FROM %I', granted.rolname, :'api_role')
FROM pg_auth_members membership
JOIN pg_roles member ON member.oid = membership.member
JOIN pg_roles granted ON granted.oid = membership.roleid
WHERE member.rolname = :'api_role' \gexec

SELECT format('ALTER DATABASE %I OWNER TO %I', current_database(), :'api_role') \gexec
SELECT format('ALTER SCHEMA public OWNER TO %I', :'api_role') \gexec

SELECT format(
    'ALTER %s %s OWNER TO %I',
    CASE relation.relkind
        WHEN 'S' THEN 'SEQUENCE'
        WHEN 'v' THEN 'VIEW'
        WHEN 'm' THEN 'MATERIALIZED VIEW'
        ELSE 'TABLE'
    END,
    relation.oid::regclass,
    :'api_role'
)
FROM pg_class relation
JOIN pg_namespace namespace ON namespace.oid = relation.relnamespace
WHERE namespace.nspname = 'public'
  AND relation.relkind IN ('r', 'p', 'v', 'm', 'S')
  AND relation.relowner <> (SELECT oid FROM pg_roles WHERE rolname = :'api_role')
  AND NOT EXISTS (
      SELECT 1 FROM pg_depend dependency
      WHERE dependency.classid = 'pg_class'::regclass
        AND dependency.objid = relation.oid
        AND dependency.deptype IN ('a', 'i', 'e')
  )
ORDER BY relation.relkind <> 'S', relation.oid \gexec

SELECT format('ALTER ROUTINE %s OWNER TO %I', routine.oid::regprocedure, :'api_role')
FROM pg_proc routine
JOIN pg_namespace namespace ON namespace.oid = routine.pronamespace
WHERE namespace.nspname = 'public'
  AND routine.proowner <> (SELECT oid FROM pg_roles WHERE rolname = :'api_role')
  AND NOT EXISTS (
      SELECT 1 FROM pg_depend dependency
      WHERE dependency.classid = 'pg_proc'::regclass
        AND dependency.objid = routine.oid
        AND dependency.deptype = 'e'
  ) \gexec

COMMIT;
SQL

echo "Database role $RHEMON_DATABASE_USER owns database $POSTGRES_DB and schema public."

if [ -z "${RHEMON_DATABASE_RUNTIME_USER:-}" ]; then
	exit 0
fi

: "${RHEMON_DATABASE_RUNTIME_PASSWORD:?Set the database password of the runtime role}"

if [ "$RHEMON_DATABASE_RUNTIME_USER" = "$POSTGRES_USER" ] || [ "$RHEMON_DATABASE_RUNTIME_USER" = "$RHEMON_DATABASE_USER" ]; then
	echo "RHEMON_DATABASE_RUNTIME_USER must differ from POSTGRES_USER and RHEMON_DATABASE_USER" >&2
	exit 1
fi

psql --no-psqlrc --quiet -v ON_ERROR_STOP=1 --username="$POSTGRES_USER" --dbname="$POSTGRES_DB" <<'SQL'
\getenv runtime_role RHEMON_DATABASE_RUNTIME_USER
\getenv runtime_password RHEMON_DATABASE_RUNTIME_PASSWORD

BEGIN;

SELECT format('CREATE ROLE %I', :'runtime_role')
WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = :'runtime_role') \gexec

SELECT format(
    'ALTER ROLE %I WITH LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT PASSWORD %L',
    :'runtime_role', :'runtime_password'
) \gexec

SELECT format('REVOKE %I FROM %I', granted.rolname, :'runtime_role')
FROM pg_auth_members membership
JOIN pg_roles member ON member.oid = membership.member
JOIN pg_roles granted ON granted.oid = membership.roleid
WHERE member.rolname = :'runtime_role' \gexec

SELECT format('GRANT CONNECT ON DATABASE %I TO %I', current_database(), :'runtime_role') \gexec

COMMIT;
SQL

echo "Database role $RHEMON_DATABASE_RUNTIME_USER can connect to $POSTGRES_DB; rhemon_api migrate grants its privileges."
