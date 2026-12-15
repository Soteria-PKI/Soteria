-- Initial schema of the web portal: the service catalogue, the appointments
-- requested from the desktop app, and the staff who decide on them.

CREATE TABLE category (
  id   BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  name TEXT NOT NULL UNIQUE
);

CREATE TABLE service (
  id               BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  name             TEXT NOT NULL,
  description      TEXT,
  category_id      BIGINT REFERENCES category (id),
  -- How long an appointment for this service lasts, used to find overlaps.
  duration_minutes INT NOT NULL DEFAULT 60 CHECK (duration_minutes > 0),
  -- An inactive service can't be requested anymore, but old appointments keep it.
  is_active        BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE customer (
  id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  date_created TIMESTAMPTZ NOT NULL DEFAULT now(),
  name         TEXT NOT NULL,
  -- Identifies a customer across their requests.
  email        TEXT NOT NULL UNIQUE,
  phone_number TEXT
);

CREATE TYPE staff_role AS ENUM ('internal', 'administrator');

CREATE TABLE staff_account (
  id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  username      TEXT NOT NULL UNIQUE,
  -- Argon2 hash, from the `password-auth` crate.
  password_hash TEXT NOT NULL,
  role          staff_role NOT NULL DEFAULT 'internal',
  -- A deactivated account can't log in, but stays linked to its decisions.
  is_active     BOOLEAN NOT NULL DEFAULT TRUE,
  date_created  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE staff_session (
  -- SHA-256 hash of the token kept in the session cookie.
  token_hash       TEXT PRIMARY KEY,
  staff_account_id BIGINT NOT NULL REFERENCES staff_account (id) ON DELETE CASCADE,
  expires_at       TIMESTAMPTZ NOT NULL
);

CREATE TYPE appointment_status AS ENUM ('pending', 'approved', 'rejected');

CREATE SEQUENCE appointment_number_seq;

CREATE TABLE appointment (
  id                 BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  -- The number given back to the desktop app, to follow up on a request.
  appointment_number TEXT NOT NULL UNIQUE
                     DEFAULT 'RDV-' || lpad(nextval('appointment_number_seq')::TEXT, 6, '0'),
  date_taken         TIMESTAMPTZ NOT NULL DEFAULT now(),
  date_occurring     TIMESTAMPTZ NOT NULL,
  status             appointment_status NOT NULL DEFAULT 'pending',
  rejection_reason   TEXT,
  decided_by         BIGINT REFERENCES staff_account (id),
  decided_at         TIMESTAMPTZ,
  service_id         BIGINT NOT NULL REFERENCES service (id),
  customer_id        BIGINT NOT NULL REFERENCES customer (id)
);

ALTER SEQUENCE appointment_number_seq OWNED BY appointment.appointment_number;

CREATE INDEX appointment_service_date_idx ON appointment (service_id, date_occurring);
CREATE INDEX appointment_status_idx ON appointment (status);
