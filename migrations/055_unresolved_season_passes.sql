ALTER TABLE season_passes
    ALTER COLUMN userid DROP NOT NULL,
    ADD COLUMN helloasso_order_id BIGINT,
    ADD COLUMN recipient_first_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN recipient_last_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN recipient_email TEXT NOT NULL DEFAULT '',
    ADD COLUMN payer_first_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN payer_last_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN payer_email TEXT NOT NULL DEFAULT '',
    ADD COLUMN review_reason TEXT,
    ADD COLUMN recipient_version BIGINT NOT NULL DEFAULT 0;

-- Preserve the submitted identity independently of the linked staff profile.
UPDATE season_passes p SET
    helloasso_order_id = m.helloasso_order_id,
    recipient_first_name = COALESCE(m.beneficiary_first_name, s.first_name, ''),
    recipient_last_name = COALESCE(m.beneficiary_last_name, s.last_name, ''),
    recipient_email = COALESCE(m.email, ''),
    payer_first_name = COALESCE(u.first_name, ''),
    payer_last_name = COALESCE(u.last_name, ''),
    payer_email = COALESCE(m.payer_email, '')
FROM staff s, memberships m LEFT JOIN users u ON u.email = m.payer_email
WHERE s.id = p.userid AND m.helloasso_item_id = p.helloasso_item_id;

UPDATE season_passes p SET
    recipient_first_name = s.first_name,
    recipient_last_name = s.last_name
FROM staff s WHERE s.id = p.userid AND p.helloasso_order_id IS NULL;
