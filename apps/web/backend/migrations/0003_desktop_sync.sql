-- The desktop app owns the services and sends each published version
-- (`ServiceCatalogue::save_from_desktop`); it reads back the appointments
-- changed since its last sync.

ALTER TABLE service ADD COLUMN desktop_service_id BIGINT UNIQUE;
ALTER TABLE service ADD COLUMN desktop_version_id BIGINT;
ALTER TABLE service ADD COLUMN version_number INT;
ALTER TABLE service ADD COLUMN price NUMERIC(12, 2) CHECK (price >= 0);
ALTER TABLE service ADD COLUMN category_name TEXT;

ALTER TABLE appointment ADD COLUMN desktop_version_id BIGINT;
ALTER TABLE appointment ADD COLUMN updated_at TIMESTAMPTZ NOT NULL DEFAULT now();
