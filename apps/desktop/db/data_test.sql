PRAGMA foreign_keys = ON;

--------------------------------------------------- -- TAG --------------------------------------------------- 
INSERT INTO tag (id, name) VALUES (1, 'Engine'),
(2, 'Brake'),
(3, 'Electrical'),
(4, 'Suspension'),
(5, 'Maintenance');

--------------------------------------------------- -- TAX CLASS --------------------------------------------------- 
INSERT INTO tax_class (id, class, amount) VALUES
(1, 'Standard', 15),
(2, 'Parts', 15),
(3, 'Labour', 15),
(4, 'Reduced', 10),
(5, 'Exempt', 0);

--------------------------------------------------- -- CATEGORY ---------------------------------------------------
INSERT INTO category (id, name, description) VALUES
(1, 'Engine Repair', 'Engine diagnostics and repair'),
(2, 'Brake Service', 'Brake inspection and repair'),
(3, 'Electrical', 'Battery and electrical system service'),
(4, 'Suspension', 'Suspension and steering repairs'),
(5, 'Maintenance', 'Routine vehicle maintenance');

--------------------------------------------------- -- DISCOUNT --------------------------------------------------- 
INSERT INTO discount (id, discount_type, amount) 
VALUES 
(1, 'Percentage', 10),
(2, 'Percentage', 15),
(3, 'Fixed', 25),
(4, 'Percentage', 20),
(5, 'Fixed', 50);

--------------------------------------------------- -- VENDOR --------------------------------------------------- 
INSERT INTO vendor (id, name) VALUES 
(1, 'AutoParts Montreal'),
(2, 'Canadian Auto Supply'),
(3, 'Quebec Motor Parts'),
(4, 'NorthStar Automotive'),
(5, 'Garage Wholesale Direct');

--------------------------------------------------- -- CUSTOMER --------------------------------------------------- 
INSERT INTO customer (id, date_created, name, email, phone_number) 
VALUES 
(1, '2026-01-10', 'Jean Tremblay', 'jean.tremblay@example.com', '514-555-0101'),
(2, '2026-02-15', 'Sophie Martin', 'sophie.martin@example.com', '514-555-0102'),
(3, '2026-03-02', 'Marc Gagnon', 'marc.gagnon@example.com', '514-555-0103'),
(4, '2026-03-20', 'Emma Roy', 'emma.roy@example.com', '514-555-0104'),
(5, '2026-04-05', 'Lucas Bouchard', 'lucas.bouchard@example.com', '514-555-0105');

--------------------------------------------------- -- EMPLOYEE --------------------------------------------------- 
INSERT INTO employee (id, employee_number, name, date_created, email, phone_number, title) 
VALUES 
(1, 'EMP-001', 'Alexandre Bergeron', '2025-09-01', 'alexandre@example.com', '514-555-0201', 'Service Manager'),
(2, 'EMP-002', 'Thomas Lefebvre', '2025-10-12', 'thomas@example.com', '514-555-0202', 'Senior Mechanic'),
(3, 'EMP-003', 'Chloe Fortin', '2026-01-08', 'chloe@example.com', '514-555-0203', 'Mechanic'),
(4, 'EMP-004', 'Antoine Girard', '2026-02-01', 'antoine@example.com', '514-555-0204', 'Diagnostic Technician'),
(5, 'EMP-005', 'Marie Pelletier', '2026-02-20', 'marie@example.com', '514-555-0205', 'Service Advisor'); 

--------------------------------------------------- -- ITEM --------------------------------------------------- 
INSERT INTO item (id, sku, name, cost, price, quantity, discount_id, tax_class_id) 
VALUES 
(1, 'ITM-BRK-001', 'Ceramic Brake Pad Set', 55.00, 89.99, 24, 1, 2),
(2, 'ITM-OIL-001', 'Synthetic Motor Oil 5W30', 28.00, 49.99, 40, NULL, 2),
(3, 'ITM-FLT-001', 'Engine Air Filter', 18.00, 34.99, 18, NULL, 2),
(4, 'ITM-BAT-001', '12V Automotive Battery', 110.00, 179.99, 10, 3, 2),
(5, 'ITM-SPK-001', 'Iridium Spark Plug', 12.00, 24.99, 50, 2, 2),
(6, 'ITM-BRK-002', 'Front Brake Rotor', 48.00, 84.99, 12, NULL, 2),
(7, 'ITM-BRK-003', 'DOT 4 Brake Fluid 1L', 9.00, 17.99, 30, NULL, 2),
(8, 'ITM-OIL-002', 'Spin-On Oil Filter', 6.00, 12.99, 36, NULL, 2),
(9, 'ITM-BAT-002', 'Battery Terminal Kit', 7.50, 14.99, 15, NULL, 2),
(10, 'ITM-SPK-002', 'Ignition Coil Pack', 38.00, 69.99, 8, 2, 2);

--------------------------------------------------- -- LABOUR --------------------------------------------------- 
INSERT INTO labour 
(id, sku, name, cost, price, duration, discount_id, tax_class_id) 
VALUES 
(1, 'LAB-BRK-001', 'Brake Pad Replacement', 45.00, 95.00, 90, 1, 3),
(2, 'LAB-OIL-001', 'Oil Change Labour', 15.00, 39.99, 30, NULL, 3),
(3, 'LAB-SUS-001', 'Suspension Installation', 100.00, 220.00, 180, 2, 3),
(4, 'LAB-ELE-001', 'Battery Installation', 25.00, 55.00, 30, NULL, 3),
(5, 'LAB-ENG-001', 'Engine Tune-Up Labour', 50.00, 120.00, 120, 3, 3);

--------------------------------------------------- -- ASSEMBLY --------------------------------------------------- 
INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id) VALUES (1, 'ASM-BRK-001', 'Front Brake Kit', 180.00, 299.99, 1, 1),
(2, 'ASM-ENG-001', 'Oil Change Kit', 35.00, 69.99, NULL, 1),
(3, 'ASM-SUS-001', 'Front Suspension Kit', 320.00, 499.99, 2, 1),
(4, 'ASM-ELE-001', 'Battery Service Kit', 140.00, 219.99, 3, 1),
(5, 'ASM-ENG-002', 'Engine Tune-Up Kit', 90.00, 159.99, NULL, 1);

--------------------------------------------------- -- BOX --------------------------------------------------- 
INSERT INTO item_box (id, sku, name, cost, price, quantity, contained_item_id, contained_quantity, discount_id, tax_class_id) VALUES (1, 'BOX-BRK-001', 'Brake Pad 4-Pack', 200.00, 329.99, 5, 1, 4, 1, 1),
(2, 'BOX-OIL-001', 'Oil Change Bundle', 45.00, 79.99, 12, 2, 1, NULL, 1),
(3, 'BOX-FLT-001', 'Filter Maintenance Pack', 30.00, 59.99, 8, 3, 2, NULL, 1),
(4, 'BOX-BAT-001', 'Battery Service Pack', 125.00, 199.99, 4, 4, 1, 3, 1),
(5, 'BOX-SPK-001', 'Spark Plug 4-Pack', 45.00, 89.99, 10, 5, 4, 2, 1);

--------------------------------------------------- -- ASSEMBLY / TAG -- Many-to-many --------------------------------------------------- 
INSERT INTO junc_assembly_tag (tag_id, assembly_id) VALUES 
(1, 1),
-- Brake Kit -> Engine 
(2, 1),
-- Brake Kit -> Brake 
(5, 1),
-- Brake Kit -> Maintenance 
(1, 2),
-- Oil Change -> Engine 
(5, 2),
-- Oil Change -> Maintenance 
(4, 3),
-- Suspension -> Suspension 
(5, 3),
-- Suspension -> Maintenance 
(3, 4),
-- Battery -> Electrical 
(5, 4),
-- Battery -> Maintenance 
(1, 5),
-- Tune-Up -> Engine 
(5, 5);
-- Tune-Up -> Maintenance

--------------------------------------------------- -- LABOUR / TAG -- Many-to-many --------------------------------------------------- 
INSERT INTO junc_labour_tag (tag_id, labour_id) VALUES 
(2, 1),
-- Brake labour ->Brake 
(5, 1),
-- Brake labour -> Maintenance 
(1, 2),
-- Oil labour ->  Engine 
(5, 2),
-- Oil labour ->  Maintenance 
(4, 3),
-- Suspension labour ->  Suspension 
(5, 3),
-- Suspension labour ->  Maintenance 
(3, 4),
-- Battery labour -> Electrical 
(5, 4), 
-- Battery labour -> Maintenance 
(1, 5),
-- Tune-up labour -> Engine 
(5, 5);
-- Tune-up labour -> Maintenance

--------------------------------------------------- -- BOX / TAG -- Many-to-many --------------------------------------------------- 
INSERT INTO junc_item_box_tag (tag_id, item_box_id) VALUES 
(2, 1), 
(5, 1), 
(1, 2), 
(5, 2), 
(1, 3), 
(5, 3), 
(3, 4), 
(5, 4), 
(1, 5), 
(5, 5); 

--------------------------------------------------- -- ITEM / TAG -- Many-to-many --------------------------------------------------- 
INSERT INTO junc_item_tag (tag_id, item_id) VALUES 
(2, 1), 
(5, 1), 
(1, 2), 
(5, 2), 
(1, 3), 
(5, 3), 
(3, 4), 
(5, 4), 
(1, 5),
(5, 5),
(2, 6),
(2, 7),
(5, 8),
(3, 9),
(1, 10);

--------------------------------------------------- -- ASSEMBLY / ITEM -- Many-to-many with quantity --------------------------------------------------- 
INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES 
(1, 1, 4), 
(1, 2, 1), 
(2, 2, 1), 
(2, 3, 1), 
(3, 3, 2), 
(3, 1, 1), 
(4, 4, 1), 
(4, 2, 1), 
(5, 3, 1), 
(5, 5, 4); 

--------------------------------------------------- -- PURCHASE ORDER --------------------------------------------------- 
INSERT INTO purchase_order (id, order_id, name, vendor_id, order_date, arrival_date, status_id) VALUES
(1, 'PO-2026-001', 'Brake Pad Restock', 1, '2026-09-01', '2026-09-04', 3),
(2, 'PO-2026-002', 'Motor Oil Restock', 2, '2026-09-03', '2026-09-06', 3),
(3, 'PO-2026-003', 'Air Filter Order', 3, '2026-09-05', '2026-09-09', 3),
(4, 'PO-2026-004', 'Battery Order', 4, '2026-09-07', '2026-09-12', 2),
(5, 'PO-2026-005', 'Ignition Restock', 5, '2026-09-10', NULL, 1),
(6, 'PO-2026-006', 'Brake Service Supplies', 1, '2026-09-12', NULL, 1);

--------------------------------------------------- -- PURCHASE ORDER / ITEM -- Many-to-many with quantity ---------------------------------------------------
INSERT INTO junc_purchase_order_item (purchase_order_id, item_id, quantity) VALUES
(1, 1, 12),
-- Brake Pad Restock -> Ceramic Brake Pad Set
(1, 6, 4),
-- Brake Pad Restock -> Front Brake Rotor
(2, 2, 24),
-- Motor Oil Restock -> Synthetic Motor Oil
(2, 8, 20),
-- Motor Oil Restock -> Spin-On Oil Filter
(3, 3, 10),
-- Air Filter Order -> Engine Air Filter
(4, 4, 6),
-- Battery Order -> 12V Automotive Battery
(4, 9, 6),
-- Battery Order -> Battery Terminal Kit
(5, 5, 16),
-- Ignition Restock -> Iridium Spark Plug
(5, 10, 4),
-- Ignition Restock -> Ignition Coil Pack
(6, 7, 6);
-- Brake Service Supplies -> DOT 4 Brake Fluid

--------------------------------------------------- -- PURCHASE ORDER / BOX -- Many-to-many with quantity ---------------------------------------------------
INSERT INTO junc_purchase_order_item_box (purchase_order_id, item_box_id, quantity) VALUES
(1, 1, 2),
-- Brake Pad Restock -> Brake Pad 4-Pack
(2, 2, 6),
-- Motor Oil Restock -> Oil Change Bundle
(3, 3, 4),
-- Air Filter Order -> Filter Maintenance Pack
(4, 4, 2),
-- Battery Order -> Battery Service Pack
(5, 5, 3),
-- Ignition Restock -> Spark Plug 4-Pack
(6, 1, 1);
-- Brake Service Supplies -> Brake Pad 4-Pack

--------------------------------------------------- -- SERVICE --------------------------------------------------- 
-- 1 to 5: published working copies. 6 to 10: their frozen v1, with the final
-- price (labour + item + assembly prices of the day).
INSERT INTO service (id, name, description, category_id, employee_id, status_id, price, notes_internal, version_of, version_number, published_on) VALUES
(1, 'Brake Pad Replacement', 'Inspect and replace worn front brake pads', 2, 2, 2, NULL, NULL, NULL, NULL, NULL),
(2, 'Oil Change', 'Replace engine oil and inspect the air filter', 5, 3, 2, NULL, NULL, NULL, NULL, NULL),
(3, 'Suspension Repair', 'Inspect and repair front suspension components', 4, 2, 2, NULL, NULL, NULL, NULL, NULL),
(4, 'Battery Replacement', 'Test and replace the vehicle battery', 3, 4, 2, NULL, NULL, NULL, NULL, NULL),
(5, 'Engine Tune-Up', 'Replace spark plugs and inspect engine components', 1, 3, 2, NULL, NULL, NULL, NULL, NULL),
(6, 'Brake Pad Replacement', 'Inspect and replace worn front brake pads', 2, 2, 4, 484.98, NULL, 1, 1, '2026-09-01'),
(7, 'Oil Change', 'Replace engine oil and inspect the air filter', 5, 3, 4, 159.97, NULL, 2, 1, '2026-09-01'),
(8, 'Suspension Repair', 'Inspect and repair front suspension components', 4, 2, 4, 754.98, NULL, 3, 1, '2026-09-01'),
(9, 'Battery Replacement', 'Test and replace the vehicle battery', 3, 4, 4, 454.98, NULL, 4, 1, '2026-09-01'),
(10, 'Engine Tune-Up', 'Replace spark plugs and inspect engine components', 1, 3, 4, 304.98, NULL, 5, 1, '2026-09-01');

--------------------------------------------------- -- SERVICE LINES -- Working copies (no unit price) and v1 (frozen unit price) ---------------------------------------------------
INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES
(1, 1, 1, NULL), (2, 2, 1, NULL), (3, 3, 1, NULL), (4, 4, 1, NULL), (5, 5, 1, NULL),
(6, 1, 1, 95.00), (7, 2, 1, 39.99), (8, 3, 1, 220.00), (9, 4, 1, 55.00), (10, 5, 1, 120.00);

INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES
(1, 1, 1, NULL), (2, 2, 1, NULL), (3, 3, 1, NULL), (4, 4, 1, NULL), (5, 5, 1, NULL),
(6, 1, 1, 89.99), (7, 2, 1, 49.99), (8, 3, 1, 34.99), (9, 4, 1, 179.99), (10, 5, 1, 24.99);

INSERT INTO junc_service_assembly (service_id, assembly_id, quantity, unit_price) VALUES
(1, 1, 1, NULL), (2, 2, 1, NULL), (3, 3, 1, NULL), (4, 4, 1, NULL), (5, 5, 1, NULL),
(6, 1, 1, 299.99), (7, 2, 1, 69.99), (8, 3, 1, 499.99), (9, 4, 1, 219.99), (10, 5, 1, 159.99);

--------------------------------------------------- -- APPOINTMENT ---------------------------------------------------
-- Each appointment points to the v1 of its service (rows 6 to 10).
INSERT INTO appointment (id, appointment_number, date_taken, date_occurring, approved, service_id, customer_id, time_occurring) VALUES
(1, 1001, '2026-09-15', '2026-09-20', 1, 6, 1, '09:00'),
(2, 1002, '2026-09-15', '2026-09-21', 1, 7, 2, '10:30'),
(3, 1003, '2026-09-16', '2026-09-22', 1, 8, 3, '14:00'),
(4, 1004, '2026-09-17', '2026-09-23', 0, 9, 4, '11:00'),
(5, 1005, '2026-09-18', '2026-09-24', 1, 10, 5, '08:00');

--------------------------------------------------- -- SERVICE ORDER --------------------------------------------------- 
INSERT INTO service_order (id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal) VALUES 
(1, '2026-09-15', '2026-09-20', 2, 1, 'Front brake pads replaced.', 'Customer reported squeaking while braking.'), 
(2, '2026-09-15', '2026-09-21', 3, 2, 'Oil and filter service completed.', 'Check oil level at next visit.'), 
(3, '2026-09-16', '2026-09-22', 2, 3, 'Front suspension repaired.', 'Left suspension component showed excessive wear.'), 
(4, '2026-09-17', '2026-09-23', 4, 4, 'Battery replaced and charging system tested.', 'Old battery failed load test.'), 
(5, '2026-09-18', '2026-09-24', 3, 5, 'Engine tune-up completed.', 'Spark plugs were heavily worn.');

--------------------------------------------------- -- SERVICE ORDER JUNCTIONS ---------------------------------------------------
INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES
(1, 1, 2),
(2, 2, 1),
(3, 3, 1),
(4, 4, 1),
(5, 5, 4);

INSERT INTO junc_service_order_labour (service_order_id, labour_id) VALUES
(1, 1),
(2, 2),
(3, 3),
(4, 4),
(5, 5);

INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity) VALUES
(1, 1, 1),
(2, 2, 1),
(3, 3, 1),
(4, 4, 1),
(5, 5, 1);

--------------------------------------------------- -- SALE --------------------------------------------------- 
INSERT INTO sale (id, timestamp, customer_id, employee_id, discount_id, item_box_id, item_id, assembly_id, labour_id, service_order_id) VALUES 
(1, '2026-09-15 10:30:00', 1, 5, 1, NULL, 1, NULL, NULL, 1), 
(2, '2026-09-15 14:15:00', 2, 5, NULL, 2, NULL, NULL, NULL, 2), 
(3, '2026-09-16 09:45:00', 3, 2, 2, NULL, NULL, 3, 3, 3), 
(4, '2026-09-17 13:20:00', 4, 5, 3, 4, NULL, NULL, NULL, 4), 
(5, '2026-09-18 16:10:00', 5, 3, NULL, NULL, 5, NULL, 5, 5);

--------------------------------------------------- -- SS-247: ONE RECORD FOR EACH STATE ---------------------------------------------------
-- Customers without full contact: none, phone only, email only.
INSERT INTO customer (id, date_created, name, email, phone_number) VALUES
(6, '2026-05-12', 'Olivia Côté', NULL, NULL),
(7, '2026-06-03', 'Noah Lavoie', NULL, '514-555-0107'),
(8, '2026-07-21', 'Léa Dubois', 'lea.dubois@example.com', NULL);

-- No discount, no tax class, no vendor; low stock (2) and no stock (0).
INSERT INTO item (id, sku, name, cost, price, quantity, discount_id, tax_class_id) VALUES
(11, 'ITM-WIP-001', 'Wiper Blade Pair', 9.00, 24.99, 2, NULL, NULL),
(12, 'ITM-CAB-001', 'Cabin Air Filter', 11.00, 29.99, 0, NULL, 2);
INSERT INTO labour (id, sku, name, cost, price, duration, discount_id, tax_class_id) VALUES
(6, 'LAB-TIR-001', 'Tire Rotation', 20.00, 49.99, 45, NULL, NULL);
INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id) VALUES
(6, 'ASM-WIP-001', 'Wiper Service Kit', 20.00, 44.99, NULL, NULL);
INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (6, 11, 1);
INSERT INTO item_box (id, sku, name, cost, price, quantity, contained_item_id, contained_quantity, discount_id, tax_class_id) VALUES
(6, 'BOX-WIP-001', 'Wiper Blade 5-Pack', 40.00, 99.99, 1, 11, 5, NULL, NULL);

-- Services in each state:
-- 11 draft, never published (can be deleted).
-- 12 archived, with its v1 (13).
-- 14 published with 2 versions (15, 16) and a manual price; same as v2.
-- 17 published with unpublished changes: 4 spark plugs now, 2 in v1 (18).
INSERT INTO service (id, name, description, category_id, employee_id, status_id, price, notes_internal, version_of, version_number, published_on) VALUES
(11, 'Wheel Alignment', 'Adjust wheel angles to factory values', 4, 3, 1, NULL, 'Waiting for supplier price of new alignment rack.', NULL, NULL, NULL),
(12, 'Winter Tire Swap', 'Swap summer and winter tires', 5, 3, 3, NULL, 'Seasonal: archived until October.', NULL, NULL, NULL),
(13, 'Winter Tire Swap', 'Swap summer and winter tires', 5, 3, 4, 49.99, NULL, 12, 1, '2026-04-01'),
(14, 'Full Inspection', 'Engine tune-up and battery check', 5, 1, 2, 165.00, NULL, NULL, NULL, NULL),
(15, 'Full Inspection', 'Engine tune-up', 5, 1, 4, 120.00, NULL, 14, 1, '2026-10-01'),
(16, 'Full Inspection', 'Engine tune-up and battery check', 5, 1, 4, 165.00, NULL, 14, 2, '2026-11-15'),
(17, 'Spark Plug Service', 'Replace spark plugs', 1, 4, 2, NULL, NULL, NULL, NULL, NULL),
(18, 'Spark Plug Service', 'Replace spark plugs', 1, 4, 4, 169.98, NULL, 17, 1, '2026-10-20');
INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES
(11, 3, 1, NULL),
(12, 6, 1, NULL), (13, 6, 1, 49.99),
(14, 4, 1, NULL), (14, 5, 1, NULL), (15, 5, 1, 120.00), (16, 4, 1, 55.00), (16, 5, 1, 120.00),
(17, 5, 1, NULL), (18, 5, 1, 120.00);
INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES
(17, 5, 4, NULL), (18, 5, 2, 24.99);

-- Service orders in status "En cours" (2) and "Fini" (3). Labour only, so no
-- stock is held. Order 7 has 2 × labour.
INSERT INTO service_order (id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal, status_id) VALUES
(6, '2026-11-24', '2026-11-25', 3, 6, 'Tires rotated.', NULL, 3),
(7, '2026-12-08', '2026-12-12', 2, 2, NULL, 'Both front and rear alignment needed.', 2);
INSERT INTO junc_service_order_labour (service_order_id, labour_id, quantity) VALUES
(6, 6, 1),
(7, 3, 2);

-- Appointments 1 to 3 and 5 already have their service order (same customer
-- and date), so app makes none for them.
UPDATE appointment SET service_order_id = id WHERE id IN (1, 2, 3, 5);

-- Week of 2026-12-13: 4 on Monday 14 ("+1 more"), 1006 and 1007 overlap
-- (09:00–10:30 and 10:00–10:30). 1013 is not approved. 1014 is past and booked
-- an old version (v1 of Full Inspection); 1015 is upcoming in 2027.
INSERT INTO appointment (id, appointment_number, date_taken, date_occurring, approved, service_id, customer_id, time_occurring) VALUES
(6, 1006, '2026-12-09', '2026-12-14', 1, 6, 1, '09:00'),
(7, 1007, '2026-12-09', '2026-12-14', 1, 7, 4, '10:00'),
(8, 1008, '2026-12-10', '2026-12-14', 1, 9, 3, '15:00'),
(9, 1009, '2026-12-10', '2026-12-14', 1, 10, 2, '16:00'),
(10, 1010, '2026-12-10', '2026-12-15', 1, 7, 6, '10:30'),
(11, 1011, '2026-12-10', '2026-12-16', 1, 8, 7, '14:00'),
(12, 1012, '2026-12-11', '2026-12-18', 1, 18, 5, '08:00'),
(13, 1013, '2026-12-11', '2026-12-17', 0, 9, 8, '11:00'),
(14, 1014, '2026-11-10', '2026-11-20', 1, 15, 8, '13:30'),
(15, 1015, '2026-12-11', '2027-01-12', 1, 16, 1, '09:30');

--------------------------------------------------- -- SS-248: ARCHIVED ORDERS AND DELETED APPOINTMENTS ---------------------------------------------------
-- 8: "En cours" order that holds 2 × item 1 (stock 24 is after taking them);
--    archive gives them back (26).
-- 9: archived order of appointment 1016; appointment keeps link, app makes no
--    new order for it.
-- 10: order of appointment 1017, which was deleted; order stays.
-- 11: archived order made by hand (cancelled, no sale): hidden until
--     "Show archived" is on.
INSERT INTO service_order (id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal, status_id) VALUES
(8, '2026-12-10', '2026-12-16', 2, 5, NULL, 'Brake pads held for this order.', 2),
(9, '2026-11-02', '2026-11-12', 2, 3, 'Appointment 1016 · Suspension Repair (v1)', 'Customer did not come.', 4),
(10, '2026-11-20', '2026-11-25', 3, 4, 'Appointment 1017 · Oil Change (v1)', NULL, 1),
(11, '2026-12-02', '2026-12-05', 4, 7, NULL, 'Customer cancelled: battery under warranty elsewhere.', 4);
INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES
(8, 1, 2), (9, 3, 1), (10, 2, 1), (11, 4, 1);
INSERT INTO junc_service_order_labour (service_order_id, labour_id, quantity) VALUES
(8, 1, 1), (9, 3, 1), (10, 2, 1), (11, 4, 1);
INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity) VALUES
(9, 3, 1), (10, 2, 1);

-- 1016: past, its order 9 is archived. 1018: past, booked service lost in
-- migration of an old database (service_id empty), so list shows "—" and app
-- makes no order.
INSERT INTO appointment (id, appointment_number, date_taken, date_occurring, approved, service_id, customer_id, time_occurring, service_order_id) VALUES
(16, 1016, '2026-11-02', '2026-11-12', 1, 8, 3, '10:00', 9),
(18, 1018, '2026-11-20', '2026-11-28', 1, NULL, 6, '11:30', NULL);

--------------------------------------------------- -- SS-245: DRAFT WITH VERSION HISTORY ---------------------------------------------------
-- 19 was published (v1 = 20), archived, then restored: a draft with a version.
INSERT INTO labour (id, sku, name, cost, price, duration, discount_id, tax_class_id) VALUES
(7, 'LAB-BRK-002', 'Brake Fluid Flush', 30.00, 69.99, 45, NULL, 3);
INSERT INTO service (id, name, description, category_id, employee_id, status_id, price, notes_internal, version_of, version_number, published_on) VALUES
(19, 'Brake Fluid Flush', 'Replace brake fluid and bleed brakes', 2, 2, 1, NULL, 'Restored as draft for new fluid prices.', NULL, NULL, NULL),
(20, 'Brake Fluid Flush', 'Replace brake fluid and bleed brakes', 2, 2, 4, 105.97, NULL, 19, 1, '2026-08-15');
INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES
(19, 7, 1, NULL), (20, 7, 1, 69.99);
INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES
(19, 7, 2, NULL), (20, 7, 2, 17.99);

--------------------------------------------------- -- SS-210: KIT STOCK AND LOW STOCK THRESHOLDS ---------------------------------------------------
-- "Low stock only" (frame 243:9686): 4 items, 2 boxes and 2 assemblies at or
-- below their threshold. Ceramic Brake Pad Set (24, threshold 10) and Brake
-- Pad 4-Pack (5, threshold 3) are above. Other rows have no threshold.
UPDATE item SET low_stock_at = 10 WHERE id IN (1, 4, 10);
UPDATE item SET low_stock_at = 4 WHERE id = 11;
UPDATE item SET low_stock_at = 5 WHERE id = 12;
UPDATE item_box SET low_stock_at = 3 WHERE id = 1;
UPDATE item_box SET low_stock_at = 4 WHERE id = 4;
UPDATE item_box SET low_stock_at = 2 WHERE id = 6;
UPDATE assembly SET quantity = 2, low_stock_at = 2 WHERE id = 1;
UPDATE assembly SET quantity = 0, low_stock_at = 1 WHERE id = 3;

--------------------------------------------------- -- SS-210: EACH INVENTORY TYPE ON SERVICES AND SERVICE ORDERS ---------------------------------------------------
-- Item 13 and labour 8 have no price (lines show $0.00). Assembly 7 has no
-- manual price: services show its calculated price, 2 × 17.99 + 0 = 35.98
-- (cost 2 × 9.00 + 4.00 = 22.00). Boxes cannot go on services or service
-- orders. Draft 19 gets one line of each case: calculated price 69.99 +
-- 2 × 17.99 + 0 + 0 + 35.98 = 141.95. Order 12 is "En attente" (1), so it
-- holds no stock.
INSERT INTO item (id, sku, name, cost, price, quantity, discount_id, tax_class_id) VALUES
(13, 'ITM-GRS-001', 'Brake Caliper Grease', 4.00, NULL, 20, NULL, 2);
INSERT INTO labour (id, sku, name, cost, price, duration, discount_id, tax_class_id) VALUES
(8, 'LAB-CHK-001', 'Courtesy Brake Check', 10.00, NULL, 15, NULL, 3);
INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id) VALUES
(7, 'ASM-BRK-002', 'Brake Bleed Kit', 22.00, NULL, NULL, 1);
INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
(7, 7, 2), (7, 13, 1);
INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES
(19, 8, 1, NULL);
INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES
(19, 13, 1, NULL);
INSERT INTO junc_service_assembly (service_id, assembly_id, quantity, unit_price) VALUES
(19, 7, 1, NULL);
INSERT INTO service_order (id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal, status_id) VALUES
(12, '2026-12-12', '2026-12-19', 2, 3, NULL, 'Brake bleed: kit without manual price.', 1);
INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES
(12, 13, 1);
INSERT INTO junc_service_order_labour (service_order_id, labour_id, quantity) VALUES
(12, 8, 1);
INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity) VALUES
(12, 7, 1);

--------------------------------------------------- -- VENDOR LINKS (SS-259) ---------------------------------------------------
-- One preferred link for each item and box that had a vendor, with its cost.
-- Item 1 and box 1 have a second vendor, with a vendor SKU.
INSERT INTO junc_item_vendor (item_id, vendor_id, cost, vendor_sku, preferred) VALUES
(1, 1, 55.00, NULL, 1),
(1, 2, 52.50, 'CAS-88213', 0),
(2, 2, 28.00, NULL, 1),
(3, 3, 18.00, NULL, 1),
(4, 4, 110.00, NULL, 1),
(5, 5, 12.00, NULL, 1),
(6, 1, 48.00, NULL, 1),
(7, 1, 9.00, NULL, 1),
(8, 2, 6.00, NULL, 1),
(9, 4, 7.50, NULL, 1),
(10, 5, 38.00, NULL, 1),
(12, 3, 11.00, NULL, 1),
(13, 1, 4.00, NULL, 1);
INSERT INTO junc_item_box_vendor (item_box_id, vendor_id, cost, vendor_sku, preferred) VALUES
(1, 1, 200.00, NULL, 1),
(1, 3, 195.00, 'QMP-BP4', 0),
(2, 2, 45.00, NULL, 1),
(3, 3, 30.00, NULL, 1),
(4, 4, 125.00, NULL, 1),
(5, 5, 45.00, NULL, 1);

--------------------------------------------------- -- SS-258: KIT STOCK FOR BUILD, UNBUILD AND SHORTAGE DIALOGS ---------------------------------------------------
-- QA cases on a new order (line quantities in brackets):
-- * Item, 1 kit: Ceramic Brake Pad Set [26] (24 in stock) -> "Unbuild 1 Front
--   Brake Kit" (2 kits in stock; Front Suspension Kit has none).
-- * Item, several kits: Wiper Blade Pair [4] (2 in stock) -> "Kit to unbuild":
--   Wiper Twin Pack (1 kit gives 2), Wiper Service Kit (2 kits give 2).
--   [6]: both kits cover only a part.
-- * Item in no kit in stock: Cabin Air Filter [1] (0 in stock).
-- * Kit at 0, items enough: Front Suspension Kit [1] -> "Build 1".
-- * Kit at 0, item short: Cabin Filter Kit [1] -> Build 1 disabled, names
--   Cabin Air Filter.
-- * Kit without items: Seasonal Check Kit [1] -> Build 1 disabled.
-- Assembly edit screen: Wiper Service Kit (3 in stock) has read-only items
-- and Unbuild; Build 3 of it names Wiper Blade Pair.
UPDATE assembly SET quantity = 3 WHERE id = 6;
INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id, quantity) VALUES
(8, 'ASM-WIP-002', 'Wiper Twin Pack', 18.00, 44.99, NULL, NULL, 1),
(9, 'ASM-CAB-001', 'Cabin Filter Kit', 20.00, 49.99, NULL, 2, 0),
(10, 'ASM-SEA-001', 'Seasonal Check Kit', 0.00, 19.99, NULL, NULL, 0);
INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
(8, 11, 2),
(9, 12, 1), (9, 11, 1);

--------------------------------------------------- -- SS-260: REORDER LIST ---------------------------------------------------
-- Order 13 is "En cours" (2) and holds its lines, so stocks below are after
-- taking them: Brake Hardware Clip Set 2 -> 1, Brake Line Fitting 0 -> -1,
-- Rear Brake Kit 0 -> -2, Caliper Service Kit 0 -> -1.
-- Expected "To reorder" view (Purchase orders, "To reorder"):
-- * Needed for SO's: Brake Hardware Clip Set (1 in stock, 4 for 2 Rear Brake
--   Kits, threshold 2: suggested 5; vendors AutoParts Montreal (preferred,
--   6.50) and Quebec Motor Parts (5.90, QMP-CLP2)), then Brake Line Fitting
--   (-1, no vendor: suggested 1).
-- * Low stock: 12V Automotive Battery, Battery Service Pack, Cabin Air Filter,
--   Ignition Coil Pack, Wiper Blade 5-Pack, Wiper Blade Pair.
-- * Groups: AutoParts Montreal, Garage Wholesale Direct, NorthStar Automotive,
--   Quebec Motor Parts, then "No vendor" (Brake Line Fitting, Wiper Blade
--   5-Pack, Wiper Blade Pair). Clip Set to Quebec Motor Parts: line cost 5.90.
-- * Caliper Service Kit is below zero, but its part (grease, 20) is in stock:
--   no row. Kits never get a row.
-- QA steps:
-- 1. Service orders: Banner "2 items have stock below zero."; "See reorder
--    list" opens view above.
-- 2. Order 13: "Reorder" on Brake Hardware Clip Set (short only by kit need),
--    Brake Line Fitting and Rear Brake Kit (part Clip Set short); none on
--    Caliper Service Kit.
-- 3. Order 13: Brake Line Fitting [2] -> "Unbuild 2 Brake Line Kit". After
--    it, line has no "Reorder" (1 in stock); Save -> 0; Banner "1 item has
--    stock below zero.".
-- 4. List: order 13 back to "En attente" gives stock back -> no Banner; to
--    "En cours" again -> Banner again.
-- SS-277 rows (end of file) add 4 more rows below zero: add 4 to each Banner
-- count above, so step 4 keeps a Banner (4 items).
-- 5. "Create PO" on AutoParts Montreal: Pending PO with Clip Set x 5 at
--    6.50. "Create PO" on "No vendor" asks for a vendor first.
INSERT INTO item (id, sku, name, cost, price, quantity, discount_id, tax_class_id, low_stock_at) VALUES
(14, 'ITM-BRK-004', 'Brake Hardware Clip Set', 6.50, 14.99, 1, NULL, 2, 2),
(15, 'ITM-BRK-005', 'Brake Line Fitting', 3.00, 8.99, -1, NULL, 2, NULL);
INSERT INTO junc_item_vendor (item_id, vendor_id, cost, vendor_sku, preferred) VALUES
(14, 1, 6.50, NULL, 1),
(14, 3, 5.90, 'QMP-CLP2', 0);
INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id, quantity) VALUES
(11, 'ASM-BRK-003', 'Rear Brake Kit', 22.00, 59.99, NULL, 1, -2),
(12, 'ASM-BRK-004', 'Brake Line Kit', 7.00, 24.99, NULL, 1, 2),
(13, 'ASM-BRK-005', 'Caliper Service Kit', 4.00, 12.99, NULL, 1, -1);
INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
(11, 14, 2), (11, 7, 1),
(12, 15, 1), (12, 13, 1),
(13, 13, 1);
INSERT INTO service_order (id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal, status_id) VALUES
(13, '2026-12-13', '2026-12-17', 2, 1, NULL, 'Rear brakes: parts on order.', 2);
INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES
(13, 14, 1), (13, 15, 1);
INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity) VALUES
(13, 11, 2), (13, 13, 1);

--------------------------------------------------- -- SS-277: EVERY STATE AND MAIN COMBINATIONS ---------------------------------------------------
-- Stocks below are after orders "En cours" (2) and "Fini" (3) took their lines:
-- order 14 holds 1 x item 21 and 1 x kit 15 (through its service line), 16
-- holds 2 x kit 16, 17 holds 3 x item 23, 18 holds 3 x item 20 and 1 x kit 17.
-- Upcoming dates are in 2027; POs 13 to 15 arrive relative to load day.

-- state: unused tag
INSERT INTO tag (id, name) VALUES (6, 'Seasonal');

-- state: 2 customers with same email in different case (customer 1 keeps
-- lowest id for jean.tremblay@example.com)
INSERT INTO customer (id, date_created, name, email, phone_number) VALUES
(9, '2026-10-05', 'Jean-Paul Tremblay', 'JEAN.TREMBLAY@EXAMPLE.COM', '514-555-0109');

-- state: archived item, low but left out of reorder list; on archived kit 14
--        only, on order 15 and on Pending PO 8
-- state: item with stock NULL and cost NULL
-- state: low-stock item with only a non-preferred link (NULL cost)
-- state: unused item (Delete possible)
-- state: item below zero with no "En cours" line (Fini order 18 took 3 of 1)
-- state: tax class 10 % on an order (item 20)
INSERT INTO item (id, sku, name, cost, price, quantity, discount_id, tax_class_id, low_stock_at, archived) VALUES
(16, 'ITM-BRK-006', 'Drum Brake Shoe Set', 12.00, 24.99, 1, NULL, 2, 5, 1),
(17, 'ITM-SHP-001', 'Shop Rag Bundle', NULL, 9.99, NULL, NULL, 1, NULL, 0),
(18, 'ITM-WHL-001', 'Wheel Bearing', 21.00, 44.99, 1, NULL, 2, 3, 0),
(19, 'ITM-TIR-001', 'Tire Valve Stem', 1.50, 4.99, 40, NULL, 2, NULL, 0),
(20, 'ITM-ELE-002', 'Fuse Assortment', 6.00, 14.99, -2, NULL, 4, NULL, 0),
(21, 'ITM-BAT-003', 'Battery Hold-Down Bolt', 5.50, 12.99, 7, NULL, 2, NULL, 0),
(22, 'ITM-SUS-001', 'Strut Mount Bearing', 18.50, 39.99, 1, NULL, 2, NULL, 0),
(23, 'ITM-BRK-007', 'Brake Cleaner Spray', 4.25, 9.99, -2, NULL, 2, NULL, 0);

-- state: archived labour (on published service 23)
-- state: unused labour (Delete possible)
-- state: labour duration 0 and NULL
-- state: tax class 0 % on an order (labour 12)
INSERT INTO labour (id, sku, name, cost, price, duration, discount_id, tax_class_id, archived) VALUES
(9, 'LAB-ENG-002', 'Carburetor Rebuild', 60.00, 140.00, 150, NULL, 3, 1),
(10, 'LAB-ELE-002', 'Headlight Aim', 10.00, 29.99, 20, NULL, 3, 0),
(11, 'LAB-SHP-001', 'Courtesy Wash', 5.00, 15.00, 0, NULL, 3, 0),
(12, 'LAB-DIA-001', 'Diagnostic Scan', 30.00, 79.99, NULL, NULL, 5, 0);

-- state: archived assembly (kit stock 0)
-- state: kit below zero with a short part (kit 16, order 16)
-- 15 is a part of service 29; 17 is on Fini order 18.
INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id, quantity, low_stock_at, archived) VALUES
(14, 'ASM-BRK-006', 'Drum Brake Kit', 30.00, 69.99, NULL, 1, 0, NULL, 1),
(15, 'ASM-ELE-002', 'Battery Hold-Down Kit', 18.00, 39.99, NULL, 1, 1, NULL, 0),
(16, 'ASM-SUS-002', 'Strut Mount Kit', 37.00, 89.99, NULL, 1, -2, NULL, 0),
(17, 'ASM-ELE-003', 'Fuse Box Repair Kit', 15.00, 34.99, NULL, 4, 2, NULL, 0);
INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
(14, 16, 2),
(15, 21, 2),
(16, 22, 2),
(17, 20, 1);

-- state: archived box
-- state: box with stock below zero (hand edit; boxes are on no order)
INSERT INTO item_box (id, sku, name, cost, price, quantity, contained_item_id, contained_quantity, discount_id, tax_class_id, low_stock_at, archived) VALUES
(7, 'BOX-FLT-002', 'Air Filter 10-Pack', 150.00, 299.99, 0, 3, 10, NULL, 1, NULL, 1),
(8, 'BOX-BRK-002', 'Brake Fluid 12-Pack', 95.00, 179.99, -1, 7, 12, NULL, 1, 1, 0);

-- state: links with none preferred, link with NULL cost (item 18)
-- state: archived records keep their links (item 16, box 7)
INSERT INTO junc_item_vendor (item_id, vendor_id, cost, vendor_sku, preferred) VALUES
(16, 4, 12.00, NULL, 1),
(18, 2, NULL, 'CAS-WB-44', 0),
(20, 5, 6.00, NULL, 1),
(21, 4, 5.50, NULL, 1),
(22, 4, 18.50, 'NSA-SMB-2', 1),
(23, 2, 4.25, NULL, 1);
INSERT INTO junc_item_box_vendor (item_box_id, vendor_id, cost, vendor_sku, preferred) VALUES
(7, 3, 150.00, NULL, 1),
(8, 1, 95.00, NULL, 1);

-- Services (working copy, then its versions):
-- state: published with no version (unpublished changes, not on web yet)
-- state: archived, never published
-- state: published with a line of an archived labour (publish refused); no
--        changes since v1 24
-- state: category NULL and employee NULL; labour duration 0 and NULL on a
--        published service (25, v1 26)
-- state: draft with no lines
-- state: draft with items only (Publish off)
-- state: published service with a kit part (29, v1 30), on service lines of
--        orders 14 and 15
INSERT INTO service (id, name, description, category_id, employee_id, status_id, price, notes_internal, version_of, version_number, published_on) VALUES
(21, 'Seasonal Tire Rotation', 'Rotate tires at each season change', 5, 3, 2, NULL, NULL, NULL, NULL, NULL),
(22, 'Undercoat Rust Proofing', 'Spray rust proofing under vehicle', 5, 2, 3, NULL, 'Supplier stopped this product.', NULL, NULL, NULL),
(23, 'Carburetor Service', 'Rebuild and adjust carburetor', 1, 2, 2, NULL, NULL, NULL, NULL, NULL),
(24, 'Carburetor Service', 'Rebuild and adjust carburetor', 1, 2, 4, 140.00, NULL, 23, 1, '2026-06-10'),
(25, 'Pre-Trip Check', 'Quick scan and wash before a long trip', NULL, NULL, 2, NULL, NULL, NULL, NULL, NULL),
(26, 'Pre-Trip Check', 'Quick scan and wash before a long trip', NULL, NULL, 4, 94.99, NULL, 25, 1, '2026-11-01'),
(27, 'Hybrid Battery Check', NULL, 3, NULL, 1, NULL, 'Idea: price not known yet.', NULL, NULL, NULL),
(28, 'Wiper Refill', 'Replace both wiper blades', 5, 3, 1, NULL, NULL, NULL, NULL, NULL),
(29, 'Battery Hold-Down Service', 'Replace battery hold-down and terminals', 3, 4, 2, NULL, NULL, NULL, NULL, NULL),
(30, 'Battery Hold-Down Service', 'Replace battery hold-down and terminals', 3, 4, 4, 107.98, NULL, 29, 1, '2026-11-20');
INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES
(21, 6, 1, NULL),
(22, 3, 1, NULL),
(23, 9, 1, NULL), (24, 9, 1, 140.00),
(25, 11, 1, NULL), (25, 12, 1, NULL), (26, 11, 1, 15.00), (26, 12, 1, 79.99),
(29, 4, 1, NULL), (30, 4, 1, 55.00);
INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES
(28, 11, 2, NULL),
(29, 21, 1, NULL), (30, 21, 1, 12.99);
INSERT INTO junc_service_assembly (service_id, assembly_id, quantity, unit_price) VALUES
(29, 15, 1, NULL), (30, 15, 1, 39.99);

-- Service orders. Every line has an explicit price (frozen, not estimated).
-- Service line unit cost = part costs of v1 30 (labour 4, item 21, kit 15):
-- 25.00 + 5.50 + 18.00 = 48.50.
INSERT INTO service_order (id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal, status_id) VALUES
(14, '2026-12-11', '2027-01-25', 4, 9, 'Appointment RDV-001020 · Battery Hold-Down Service (v1)', 'Parts set aside for this order.', 2),
(15, '2026-12-12', '2026-12-22', 2, 4, NULL, 'Old drum brake shoes from stock: price lowered by hand.', 1),
(16, '2026-12-13', '2027-01-20', 2, 3, 'Appointment RDV-001021 · Suspension Repair (v1)', 'Strut mount kits not built yet.', 2),
(17, '2026-12-14', NULL, NULL, NULL, NULL, 'Walk-in: brake cleaner for shop use.', 2),
(18, '2026-11-26', '2026-11-27', 4, 8, 'Fuses and fuse box repaired; diagnostic scan.', NULL, 3);

-- state: service line with parts "En cours" (order 14, holds item 21 and kit
--        15) and "En attente" (order 15, holds nothing)
INSERT INTO junc_service_order_service (service_order_id, service_id, quantity, unit_price, unit_cost) VALUES
(14, 30, 1, 107.98, 48.50),
(15, 30, 2, 107.98, 48.50);

-- state: line of an archived record on an open order, price changed by hand
--        (order 15, item 16: 19.99, current 24.99)
-- state: Fini order holding items and a kit, 10 % tax line (order 18)
-- state: customer, employee and due date NULL ("En cours" order 17; its need
--        date is today at each read of the reorder list, so it follows the
--        current day)
INSERT INTO junc_service_order_item (service_order_id, item_id, quantity, unit_price, unit_cost, price_changed) VALUES
(15, 16, 1, 19.99, 12.00, 1),
(17, 23, 3, 9.99, 4.25, 0),
(18, 20, 3, 14.99, 6.00, 0);

-- state: frozen price differs from current price, not changed by hand (order
--        15, labour 2: 34.99, current 39.99)
-- state: frozen percent discount (order 16) and fixed discount on a 0 % tax
--        line (order 18, labour 12: 5.00 off)
INSERT INTO junc_service_order_labour (service_order_id, labour_id, quantity, unit_price, unit_cost, discount_amount, discount_percent) VALUES
(15, 2, 1, 34.99, 15.00, NULL, NULL),
(16, 3, 1, 220.00, 100.00, NULL, 15),
(18, 12, 1, 79.99, 30.00, 5.00, NULL);

INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity, unit_price, unit_cost) VALUES
(16, 16, 2, 89.99, 37.00),
(18, 17, 1, 34.99, 15.00);

-- Appointments, all upcoming in 2027. 20 and 21 already have their order;
-- app makes an order for 19, 22, 23 and 24 on first Appointments page load.
-- state: booking of a working copy (19 books 14: line of v2 16)
-- state: booking of a draft, appointment with no number (RDV-000022) and no
--        customer (22: order without lines, Banner)
-- state: booking of a version of an archived service (23 books 13: order
--        without lines, Banner)
-- state: booking of a labour with duration 0 (24 books 26: 0 min)
INSERT INTO appointment (id, appointment_number, date_taken, date_occurring, approved, service_id, customer_id, time_occurring, service_order_id) VALUES
(19, 1019, '2026-12-10', '2027-01-08', 1, 14, 2, '10:00', NULL),
(20, 1020, '2026-12-11', '2027-01-25', 1, 30, 9, '09:00', 14),
(21, 1021, '2026-12-12', '2027-01-20', 1, 8, 3, '13:00', 16),
(22, NULL, '2026-12-12', '2027-01-11', 1, 11, NULL, '15:30', NULL),
(23, 1023, '2026-12-13', '2027-01-13', 1, 13, 5, '11:00', NULL),
(24, 1024, '2026-12-13', '2027-01-14', 1, 26, 6, '08:30', NULL);

-- Purchase orders.
-- state: reorder "counts" and "too late": order 16 needs 4 x item 22 by
--        2027-01-20 (appointment 21), 1 in stock. In Transit PO 7 (2027-01-15)
--        counts 2; Pending PO 8 (2027-02-10) is too late; 1 still short.
-- state: In Transit with no date (PO 9: never counts)
-- state: Finished with received exact, short and over (PO 10)
-- state: PO without lines (11) and without vendor (12)
-- state: incoming today (13), tomorrow (14) and in 5 days (15): arrival is
--        relative to load day
INSERT INTO purchase_order (id, order_id, name, vendor_id, order_date, arrival_date, status_id) VALUES
(7, 'PO-2026-007', 'Strut Mount Restock', 4, '2026-12-10', '2027-01-15', 2),
(8, 'PO-2026-008', 'Strut Mounts and Drum Shoes', 4, '2026-12-12', '2027-02-10', 1),
(9, 'PO-2026-009', 'Brake Cleaner Order', 2, '2026-12-13', NULL, 2),
(10, 'PO-2026-010', 'Brake Parts Delivery', 1, '2026-11-02', '2026-11-06', 3),
(11, 'PO-2026-011', 'Quebec Parts Draft', 3, '2026-12-14', NULL, 1),
(12, 'PO-2026-012', 'Wheel Bearings', NULL, '2026-12-14', NULL, 1),
(13, 'PO-2026-013', 'Motor Oil Delivery', 2, '2026-12-07', date('now', 'localtime'), 2),
(14, 'PO-2026-014', 'Air Filter Delivery', 3, '2026-12-08', date('now', 'localtime', '+1 day'), 2),
(15, 'PO-2026-015', 'Oil Bundle Delivery', 2, '2026-12-09', date('now', 'localtime', '+5 days'), 1);
-- state: line cost set (PO 7, 8) and line of an archived item (PO 8, item 16)
INSERT INTO junc_purchase_order_item (purchase_order_id, item_id, quantity, cost, received_quantity) VALUES
(7, 22, 2, 18.50, NULL),
(8, 22, 5, 18.50, NULL), (8, 16, 4, 12.00, NULL),
(9, 23, 6, 4.25, NULL),
(10, 6, 4, 48.00, 4), (10, 7, 10, 9.00, 8), (10, 8, 12, 6.00, 14),
(12, 18, 3, NULL, NULL),
(13, 2, 12, 28.00, NULL),
(14, 3, 6, NULL, NULL);
INSERT INTO junc_purchase_order_item_box (purchase_order_id, item_box_id, quantity, cost, received_quantity) VALUES
(15, 2, 3, 45.00, NULL);

-- state: appointments on demo day 2026-12-15 (with 1010 at 10:30): 1025
--        (09:00–10:30) and 1026 (10:00–12:30) overlap; app makes their
--        orders on first Appointments page load
INSERT INTO appointment (id, appointment_number, date_taken, date_occurring, approved, service_id, customer_id, time_occurring, service_order_id) VALUES
(25, 1025, '2026-12-11', '2026-12-15', 1, 6, 2, '09:00', NULL),
(26, 1026, '2026-12-12', '2026-12-15', 1, 16, 3, '10:00', NULL),
(27, 1027, '2026-12-12', '2026-12-15', 1, 9, 4, '13:00', NULL),
(28, 1028, '2026-12-13', '2026-12-15', 1, 30, 5, '15:30', NULL);

-- state: demo account (demo / Demo2026!)
INSERT INTO account (id, username_hash, password_hash, date_created) VALUES
(1, '2a97516c354b68848cdbd8f54a226a0a55b21ed138e207ad6c5cbb9c00aa5aea', '$argon2id$v=19$m=19456,t=2,p=1$pesvD3dxAtc3VRGEABkSNw$hmKl4IVdpJA5wSQr55d52dPeIwicJhlfPPTzmRTrq2g', '2026-12-14');

-- state: shop name and address set (printed quotes and invoices). Last
-- statement: load test checks it (a failing statement stops this file).
UPDATE shop_settings SET shop_name = 'Garage Soteria',
  address = '1234 rue Sainte-Catherine Ouest, Montréal, QC H3G 1P1'
WHERE id = 1;
