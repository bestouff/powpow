ALTER TABLE poles ADD COLUMN can_handle_cash BOOLEAN NOT NULL DEFAULT false;

CREATE TABLE season_pass_campaigns (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    season SMALLINT NOT NULL CHECK (season BETWEEN 2000 AND 9999),
    url TEXT NOT NULL,
    form_type TEXT NOT NULL,
    form_slug TEXT NOT NULL,
    UNIQUE (form_type, form_slug)
);

CREATE TABLE season_passes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    userid UUID NOT NULL REFERENCES staff(id) ON DELETE RESTRICT,
    campaign_id UUID NOT NULL REFERENCES season_pass_campaigns(id) ON DELETE RESTRICT,
    helloasso_item_id BIGINT NOT NULL UNIQUE,
    season SMALLINT NOT NULL CHECK (season BETWEEN 2000 AND 9999),
    tariff TEXT NOT NULL,
    promo TEXT,
    printed BOOLEAN NOT NULL DEFAULT false,
    active BOOLEAN NOT NULL DEFAULT true
);

CREATE INDEX season_passes_season ON season_passes (season);
