-- Preserve the unknown purpose of historical non-membership payments.
ALTER TABLE cash ALTER COLUMN is_membership TYPE TEXT
    USING CASE WHEN is_membership THEN 'membership' ELSE 'other' END;
ALTER TABLE cash RENAME COLUMN is_membership TO payment_type;
ALTER TABLE cash ADD CONSTRAINT cash_payment_type_check
    CHECK (payment_type IN ('membership', 'gift', 'season_pass', 'other'));
