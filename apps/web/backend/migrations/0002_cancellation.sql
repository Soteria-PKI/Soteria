-- Customers can cancel their own appointments from the web portal's public
-- pages (`AppointmentScheduler::cancel`).

ALTER TYPE appointment_status ADD VALUE 'cancelled';

ALTER TABLE appointment ADD COLUMN cancelled_at TIMESTAMPTZ;
