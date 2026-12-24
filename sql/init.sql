-- Simul8:Push schema - the HTTP SMTP relay gateway and signed webhook receiver
-- (design reference: design/sentin8-simul8-simulators-design.md 2.1 COMM-4,
-- COMM-10, this file is the SQL truth for it).
--
-- Schema `mail`, database `simul8`, role `simul8_push_service`
-- (bypass_rls: false). Every tenant table carries ENABLE + FORCE ROW LEVEL
-- SECURITY with the platform tenant predicate.

CREATE SCHEMA IF NOT EXISTS mail;

CREATE TABLE IF NOT EXISTS push.simulators (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    family          text NOT NULL DEFAULT 'push',
    simulator       text NOT NULL,
    enabled         boolean NOT NULL DEFAULT false,
    active_scenario text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (env_id, simulator)
);

CREATE TABLE IF NOT EXISTS push.scenarios (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    family          text NOT NULL DEFAULT 'push',
    simulator       text NOT NULL,
    name            text NOT NULL,
    description     text NOT NULL DEFAULT '',
    script          jsonb NOT NULL DEFAULT '{}',
    active          boolean NOT NULL DEFAULT false,
    activated_at    timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (env_id, simulator, name)
);

CREATE TABLE IF NOT EXISTS push.runs (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    simulator       text NOT NULL,
    scenario        text,
    request         jsonb NOT NULL DEFAULT '{}',
    response        jsonb NOT NULL DEFAULT '{}',
    outcome         text NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mail_runs_env_created
    ON push.runs (env_id, created_at DESC);

CREATE TABLE IF NOT EXISTS push.seeds (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          uuid NOT NULL,
    kind            text NOT NULL,
    row             jsonb NOT NULL DEFAULT '{}',
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mail_seeds_env_kind
    ON push.seeds (env_id, kind);

CREATE TABLE IF NOT EXISTS push.outbox (
    id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id              uuid NOT NULL,
    event_type          text NOT NULL,
    stream_family       text NOT NULL,
    payload             jsonb NOT NULL,
    publisher_id_token  text,
    publisher_subject   text,
    relayed             boolean NOT NULL DEFAULT false,
    relayed_at          timestamptz,
    relay_attempts      int NOT NULL DEFAULT 0,
    next_retry_at       timestamptz,
    created_at          timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mail_outbox_unrelayed
    ON push.outbox (created_at) WHERE relayed = false;

CREATE TABLE IF NOT EXISTS push.audit_journal (
    id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id               uuid NOT NULL,
    action               text NOT NULL,
    target_resource_type text,
    target_resource_id   text,
    actor_user_id        text,
    actor_subject_type   text,
    severity             text NOT NULL DEFAULT 'info',
    correlation_id       text,
    before_state         jsonb,
    after_state          jsonb,
    details              jsonb,
    pushed               boolean NOT NULL DEFAULT false,
    pushed_at            timestamptz,
    created_at           timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mail_audit_journal_unpushed
    ON push.audit_journal (created_at) WHERE pushed = false;

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['simulators', 'scenarios', 'runs', 'seeds'] LOOP
        EXECUTE format('ALTER TABLE push.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE push.%I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format('DROP POLICY IF EXISTS %I_dml ON push.%I', t, t);
        EXECUTE format(
            'CREATE POLICY %I_dml ON push.%I '
            'USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id()) '
            'WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id())',
            t, t);
    END LOOP;
END $$;

ALTER TABLE push.outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE push.outbox FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS outbox_select ON push.outbox;
CREATE POLICY outbox_select ON push.outbox FOR SELECT
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS outbox_insert ON push.outbox;
CREATE POLICY outbox_insert ON push.outbox FOR INSERT
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
DROP POLICY IF EXISTS outbox_update ON push.outbox;
CREATE POLICY outbox_update ON push.outbox FOR UPDATE
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

ALTER TABLE push.audit_journal ENABLE ROW LEVEL SECURITY;
ALTER TABLE push.audit_journal FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS audit_journal_dml ON push.audit_journal;
CREATE POLICY audit_journal_dml ON push.audit_journal
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

CREATE OR REPLACE FUNCTION push.push_notify_outbox() RETURNS TRIGGER
LANGUAGE plpgsql AS $fn$
BEGIN
    PERFORM pg_notify('push_outbox_changed', NEW.id::text);
    RETURN NEW;
END;
$fn$;

DROP TRIGGER IF EXISTS mail_outbox_notify ON push.outbox;
CREATE TRIGGER mail_outbox_notify AFTER INSERT ON push.outbox
    FOR EACH ROW EXECUTE FUNCTION push.push_notify_outbox();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'simul8_push_service') THEN
        EXECUTE 'ALTER ROLE simul8_push_service SET search_path = mail, simul8, public';
        EXECUTE 'GRANT USAGE ON SCHEMA mail TO simul8_push_service';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE ON '
             || 'push.simulators, push.scenarios, push.runs, push.seeds, push.outbox '
             || 'TO simul8_push_service';
        EXECUTE 'GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA mail TO simul8_push_service';
        EXECUTE 'GRANT SELECT, INSERT ON push.audit_journal TO simul8_push_service';
        EXECUTE 'GRANT UPDATE (pushed, pushed_at) ON push.audit_journal TO simul8_push_service';
    END IF;
END $$;
