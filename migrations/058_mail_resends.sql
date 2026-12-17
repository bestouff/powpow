CREATE TABLE mail_resends (
    id uuid PRIMARY KEY,
    hook text NOT NULL REFERENCES mail_templates(hook),
    requested_by uuid REFERENCES staff(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    skipped integer NOT NULL DEFAULT 0
);

-- Freeze the personalized messages when the administrator saves and resends.
-- A later template edit must not change an already requested mailing.
CREATE TABLE mail_resend_deliveries (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    resend_id uuid NOT NULL REFERENCES mail_resends(id) ON DELETE CASCADE,
    recipient_key text NOT NULL,
    address text NOT NULL,
    name text NOT NULL,
    subject text NOT NULL,
    body text NOT NULL,
    sent_at timestamptz,
    attempts integer NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (resend_id, recipient_key)
);

CREATE INDEX mail_resend_pending ON mail_resend_deliveries (next_attempt_at)
WHERE sent_at IS NULL;
