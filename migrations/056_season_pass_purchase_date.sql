ALTER TABLE season_passes ADD COLUMN purchased_at TIMESTAMPTZ;

UPDATE season_passes p SET purchased_at = m.order_date
FROM memberships m WHERE m.helloasso_item_id = p.helloasso_item_id;
