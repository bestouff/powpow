UPDATE cash SET payment_type = 'gift' WHERE payment_type = 'other';

ALTER TABLE cash DROP CONSTRAINT cash_payment_type_check;
ALTER TABLE cash ADD CONSTRAINT cash_payment_type_check
    CHECK (payment_type IN ('membership', 'gift', 'season_pass'));
