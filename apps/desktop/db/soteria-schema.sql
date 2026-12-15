---------------------------------------------------
---                  category                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS category ( 
    id                   INTEGER PRIMARY KEY,
	name                 TEXT NOT NULL    ,
	description          TEXT     
 );

---------------------------------------------------
---                  customer                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  customer ( 
	id                   INTEGER PRIMARY KEY  ,
	date_created         DATE NOT NULL    ,
	name                 TEXT NOT NULL    ,
	email                TEXT     ,
	phone_number         TEXT     
 );

---------------------------------------------------
---                  discount                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  discount ( 
	id                   INTEGER PRIMARY KEY  ,
	discount_type        TEXT     ,
	amount               INT     
 );

---------------------------------------------------
---                  employee                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  employee ( 
	id                   INTEGER PRIMARY KEY  ,
	employee_number      TEXT NOT NULL    ,
	name                 TEXT NOT NULL    ,
	date_created         DATE NOT NULL    ,
	email                TEXT     ,
	phone_number         TEXT     ,
	title                TEXT     
 );

---------------------------------------------------
---                     tag                     ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  tag ( 
	id                   INTEGER PRIMARY KEY  ,
	name                 TEXT     
 );

---------------------------------------------------
---                  tax_class                  ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  tax_class ( 
	id                    INTEGER PRIMARY KEY  ,
	class                 TEXT NOT NULL    ,
	amount                DECIMAL(16) NOT NULL    
 );

---------------------------------------------------
---                  assembly                   ---
---------------------------------------------------
-- price empty = calculated from items (complete_assembly.rs). quantity and
-- low_stock_at are last, also on item and item_box: inventory_migration.rs
-- adds them to an old database with ADD COLUMN, and CRUD macro reads columns
-- by position. Empty low_stock_at = no threshold. archived (SS-264) is last
-- on item, item_box, labour and assembly, for same reason.
CREATE TABLE IF NOT EXISTS  assembly (
	id                   INTEGER PRIMARY KEY  ,
	sku                  TEXT     ,
	name                 TEXT NOT NULL    ,
	cost                 DECIMAL(255)     ,
	price                DECIMAL(256)     ,
	discount_id          INT     ,
	tax_class_id         INT     ,
	quantity             INT     ,
	low_stock_at         INT     ,
	archived             BOOLEAN NOT NULL DEFAULT 0   ,
	FOREIGN KEY ( discount_id ) REFERENCES discount( id )  ,
	FOREIGN KEY ( tax_class_id ) REFERENCES tax_class( id )  
 );

---------------------------------------------------
---                junc_assembly_tag                 ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_assembly_tag ( 
	id                   INTEGER PRIMARY KEY  ,
	tag_id                    INT     ,
	assembly_id               INT     ,
	CONSTRAINT pk_assembly_tag UNIQUE ( tag_id, assembly_id ),
	FOREIGN KEY ( tag_id ) REFERENCES tag( id )  ,
	FOREIGN KEY ( assembly_id ) REFERENCES assembly( id )  
 );

---------------------------------------------------
---                   labour                    ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  labour ( 
	id                   INTEGER PRIMARY KEY  ,
	sku                  TEXT     ,
	name                 TEXT NOT NULL    ,
	cost                 DECIMAL(255)     ,
	price                DECIMAL(256)     ,
	duration             INT     ,
	discount_id          INT     ,
	tax_class_id         INTEGER   ,
	archived             BOOLEAN NOT NULL DEFAULT 0   ,
	FOREIGN KEY ( discount_id ) REFERENCES discount( id )  ,
	FOREIGN KEY ( tax_class_id ) REFERENCES tax_class( id )  
 );

---------------------------------------------------
---                 junc_labour_tag                  ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_labour_tag ( 
	id                   INTEGER PRIMARY KEY  ,
	tag_id                   INT     ,
	labour_id                INT     ,
	CONSTRAINT pk_labour_tag UNIQUE ( tag_id, labour_id ),
	FOREIGN KEY ( tag_id ) REFERENCES tag( id )  ,
	FOREIGN KEY ( labour_id ) REFERENCES labour( id )  
 );

---------------------------------------------------
---                   vendor                    ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  vendor ( 
	id                   INTEGER PRIMARY KEY  ,
	name                 TEXT NOT NULL    
 );

---------------------------------------------------
---                    item                     ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  item ( 
	id                   INTEGER PRIMARY KEY  ,
	sku                  TEXT     ,
	name                 TEXT NOT NULL    ,
	cost                 DECIMAL(255)     ,
	price                DECIMAL(256)     ,
	quantity             INT     ,
	discount_id          INT     ,
	tax_class_id         INTEGER   ,
	low_stock_at         INT     ,
	archived             BOOLEAN NOT NULL DEFAULT 0   ,
	FOREIGN KEY ( discount_id ) REFERENCES discount( id )  ,
	FOREIGN KEY ( tax_class_id ) REFERENCES tax_class( id )
 );

---------------------------------------------------
---                     item_box                     ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  item_box ( 
	id                   INTEGER PRIMARY KEY  ,
	sku                  TEXT     ,
	name                 TEXT NOT NULL    ,
	cost                 DECIMAL(255)     ,
	price                DECIMAL(256)     ,
	quantity             INT     ,
	contained_item_id    INTEGER   ,
	contained_quantity   INT     ,
	discount_id          INT     ,
	tax_class_id         INTEGER   ,
	low_stock_at         INT     ,
	archived             BOOLEAN NOT NULL DEFAULT 0   ,
	FOREIGN KEY ( discount_id ) REFERENCES discount( id )  ,
	FOREIGN KEY ( tax_class_id ) REFERENCES tax_class( id )  ,
	FOREIGN KEY ( contained_item_id ) REFERENCES item( id )  
 );

---------------------------------------------------
---                   junc_item_box_tag                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_item_box_tag ( 
	id                   INTEGER PRIMARY KEY  ,
	tag_id                   INT     ,
	item_box_id                   INT     ,
	CONSTRAINT pk_item_box_tag UNIQUE ( tag_id, item_box_id ),
	FOREIGN KEY ( tag_id ) REFERENCES tag( id )  ,
	FOREIGN KEY ( item_box_id ) REFERENCES item_box( id )  
 );

---------------------------------------------------
---                  junc_item_tag                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_item_tag ( 
	id                   INTEGER PRIMARY KEY  ,
	tag_id                   INT     ,
	item_id                  INT     ,
	CONSTRAINT pk_item_tag UNIQUE ( tag_id, item_id ),
	FOREIGN KEY ( tag_id ) REFERENCES tag( id )  ,
	FOREIGN KEY ( item_id ) REFERENCES item( id )  
 );

---------------------------------------------------
---             junc_assembly_item              ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_assembly_item ( 
	id                   INTEGER PRIMARY KEY  ,
	assembly_id          INTEGER   ,
	item_id              INTEGER   ,
	quantity             INTEGER   ,
	CONSTRAINT pk_junc_assembly_item UNIQUE ( assembly_id, item_id ),
	FOREIGN KEY ( assembly_id ) REFERENCES assembly( id )  ,
	FOREIGN KEY ( item_id ) REFERENCES item( id )  
 );

---------------------------------------------------
---                  po_status                  ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  po_status (
	id                   INTEGER PRIMARY KEY  ,
	name                 TEXT NOT NULL UNIQUE
 );

-- Backend and PO page rely on these ids, so schema creates them (not test
-- data): an existing database never loads test data again. Row 3 was
-- 'Received' before SS-259 (po_migration.rs renames it).
INSERT OR IGNORE INTO po_status (id, name) VALUES
(1, 'Pending'),
(2, 'In Transit'),
(3, 'Finished');

---------------------------------------------------
---               purchase_order                ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  purchase_order (
	id                   INTEGER PRIMARY KEY  ,
	order_id             TEXT NOT NULL    ,
	name                 TEXT NOT NULL    ,
	vendor_id            INTEGER   ,
	order_date           DATE NOT NULL    ,
	arrival_date         DATE     ,
	status_id            INTEGER NOT NULL   ,
	FOREIGN KEY ( vendor_id ) REFERENCES vendor( id )  ,
	FOREIGN KEY ( status_id ) REFERENCES po_status( id )
 );

---------------------------------------------------
---          junc_purchase_order_item           ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_purchase_order_item (
	id                   INTEGER PRIMARY KEY  ,
	purchase_order_id    INTEGER NOT NULL   ,
	item_id              INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	cost                 REAL     ,
	received_quantity    INTEGER     ,
	CONSTRAINT pk_junc_purchase_order_item UNIQUE ( purchase_order_id, item_id ),
	FOREIGN KEY ( purchase_order_id ) REFERENCES purchase_order( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( item_id ) REFERENCES item( id )
 );

---------------------------------------------------
---        junc_purchase_order_item_box         ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_purchase_order_item_box (
	id                   INTEGER PRIMARY KEY  ,
	purchase_order_id    INTEGER NOT NULL   ,
	item_box_id          INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	cost                 REAL     ,
	received_quantity    INTEGER     ,
	CONSTRAINT pk_junc_purchase_order_item_box UNIQUE ( purchase_order_id, item_box_id ),
	FOREIGN KEY ( purchase_order_id ) REFERENCES purchase_order( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( item_box_id ) REFERENCES item_box( id )
 );

---------------------------------------------------
---     junc_item_vendor, junc_item_box_vendor      ---
---------------------------------------------------
-- Vendor links (SS-259): a vendor, its cost and SKU for an item or a box.
-- One link for each vendor; at most one preferred link (partial index).
-- Only set_vendor_links (vendor_links.rs) writes them.
CREATE TABLE IF NOT EXISTS  junc_item_vendor (
	id                   INTEGER PRIMARY KEY  ,
	item_id              INTEGER NOT NULL   ,
	vendor_id            INTEGER NOT NULL   ,
	cost                 REAL     ,
	vendor_sku           TEXT     ,
	preferred            INTEGER NOT NULL DEFAULT 0   ,
	CONSTRAINT pk_junc_item_vendor UNIQUE ( item_id, vendor_id ),
	FOREIGN KEY ( item_id ) REFERENCES item( id )  ,
	FOREIGN KEY ( vendor_id ) REFERENCES vendor( id )
 );
CREATE UNIQUE INDEX IF NOT EXISTS one_preferred_item_vendor
	ON junc_item_vendor ( item_id ) WHERE preferred = 1;

CREATE TABLE IF NOT EXISTS  junc_item_box_vendor (
	id                   INTEGER PRIMARY KEY  ,
	item_box_id          INTEGER NOT NULL   ,
	vendor_id            INTEGER NOT NULL   ,
	cost                 REAL     ,
	vendor_sku           TEXT     ,
	preferred            INTEGER NOT NULL DEFAULT 0   ,
	CONSTRAINT pk_junc_item_box_vendor UNIQUE ( item_box_id, vendor_id ),
	FOREIGN KEY ( item_box_id ) REFERENCES item_box( id )  ,
	FOREIGN KEY ( vendor_id ) REFERENCES vendor( id )
 );
CREATE UNIQUE INDEX IF NOT EXISTS one_preferred_item_box_vendor
	ON junc_item_box_vendor ( item_box_id ) WHERE preferred = 1;

---------------------------------------------------
---                    sale                     ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  sale ( 
	id                   INTEGER PRIMARY KEY  ,
	timestamp            DATETIME NOT NULL    ,
	customer_id          INTEGER NOT NULL   ,
	employee_id          INTEGER NOT NULL   ,
	discount_id          INT     ,
	item_box_id               INT     ,
	item_id              INT     ,
	assembly_id          INT     ,
	labour_id            INT     ,
	service_order_id     INT     ,
	FOREIGN KEY ( discount_id ) REFERENCES discount( id )  ,
	FOREIGN KEY ( employee_id ) REFERENCES employee( id )  ,
	FOREIGN KEY ( customer_id ) REFERENCES customer( id )  ,
	FOREIGN KEY ( item_id ) REFERENCES item( id )  ,
	FOREIGN KEY ( item_box_id ) REFERENCES item_box( id )  ,
	FOREIGN KEY ( labour_id ) REFERENCES labour( id )  ,
	foreign key ( service_order_id ) references service_order( id )  
 );

---------------------------------------------------
---               service_status                ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  service_status (
	id                   INTEGER PRIMARY KEY  ,
	name                 TEXT NOT NULL UNIQUE
 );

-- Backend relies on these ids. 1 to 3 are states of a working copy. 4 marks a
-- frozen version (a copy made by publish), never edited after.
INSERT OR IGNORE INTO service_status (id, name) VALUES
(1, 'draft'),
(2, 'published'),
(3, 'archived'),
(4, 'version');

---------------------------------------------------
---                   service                   ---
---------------------------------------------------
-- A row is a working copy (version_of empty) or a frozen version of one
-- (status 4, version_of and version_number set). price is the manual price of
-- a working copy, or the final price of a version.
CREATE TABLE IF NOT EXISTS  service (
	id                   INTEGER PRIMARY KEY  ,
	name                 TEXT NOT NULL    ,
	description          TEXT     ,
	category_id          INT     ,
	employee_id          INT     ,
	status_id            INTEGER NOT NULL DEFAULT 1   ,
	price                REAL     ,
	notes_internal       TEXT     ,
	version_of           INTEGER   ,
	version_number       INTEGER   ,
	published_on         DATE     ,
	web_sent_version_id  INTEGER   ,
	FOREIGN KEY ( category_id ) REFERENCES category( id )  ,
	FOREIGN KEY ( employee_id ) REFERENCES employee( id )  ,
	FOREIGN KEY ( status_id ) REFERENCES service_status( id )  ,
	FOREIGN KEY ( version_of ) REFERENCES service( id )
 );

---------------------------------------------------
---            junc_service_labour              ---
---------------------------------------------------
-- unit_price is empty on a working copy and frozen on a version. Same for the
-- item and assembly lines below.
CREATE TABLE IF NOT EXISTS  junc_service_labour (
	id                   INTEGER PRIMARY KEY  ,
	service_id           INTEGER NOT NULL   ,
	labour_id            INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	CONSTRAINT pk_junc_service_labour UNIQUE ( service_id, labour_id ),
	FOREIGN KEY ( service_id ) REFERENCES service( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( labour_id ) REFERENCES labour( id )
 );

---------------------------------------------------
---             junc_service_item               ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_service_item (
	id                   INTEGER PRIMARY KEY  ,
	service_id           INTEGER NOT NULL   ,
	item_id              INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	CONSTRAINT pk_junc_service_item UNIQUE ( service_id, item_id ),
	FOREIGN KEY ( service_id ) REFERENCES service( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( item_id ) REFERENCES item( id )
 );

---------------------------------------------------
---           junc_service_assembly             ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_service_assembly (
	id                   INTEGER PRIMARY KEY  ,
	service_id           INTEGER NOT NULL   ,
	assembly_id          INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	CONSTRAINT pk_junc_service_assembly UNIQUE ( service_id, assembly_id ),
	FOREIGN KEY ( service_id ) REFERENCES service( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( assembly_id ) REFERENCES assembly( id )
 );

---------------------------------------------------
---                 appointment                 ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  appointment ( 
	id                   INTEGER PRIMARY KEY  ,
	appointment_number   INTEGER   ,
	date_taken           DATE NOT NULL    ,
	date_occurring       DATE NOT NULL    ,
	approved             NUMERIC NOT NULL DEFAULT FALSE   ,
	service_id           INTEGER   ,
	customer_id          INTEGER   ,
	time_occurring       TEXT NOT NULL    ,
	service_order_id     INTEGER   ,
	web_appointment_id   INTEGER   ,
	is_new               BOOLEAN NOT NULL DEFAULT 0   ,
	FOREIGN KEY ( customer_id ) REFERENCES customer( id )  ,
	FOREIGN KEY ( service_id ) REFERENCES service( id )  ,
	FOREIGN KEY ( service_order_id ) REFERENCES service_order( id )
 );

-- time_occurring is HH:MM (24 h). Each appointment gets at most one service
-- order, made when Appointments page loads. A unique index on
-- service_order_id keeps that rule; appointment_migration.rs creates it, so it
-- also works on an old database where this column does not exist yet.
-- web_appointment_id is id of a web portal appointment (plan 011), empty for
-- one made on desktop; web_sync_migration.rs makes it unique same way.
-- is_new (SS-279) is 1 for a web appointment that a sync inserted, until
-- user opens it or its service order; local and test data stay 0.

---------------------------------------------------
---                  so_status                  ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  so_status (
	id                   INTEGER PRIMARY KEY  ,
	name                 TEXT NOT NULL UNIQUE
 );

-- The backend relies on these ids (1 = waiting, 2 = in progress: stock taken,
-- 3 = finished: stock taken and the order locked), so they are created here
-- rather than in the test data.
-- 4 = archived: no stock, hidden from list (SS-248).
INSERT OR IGNORE INTO so_status (id, name) VALUES
(1, 'En attente'),
(2, 'En cours'),
(3, 'Fini'),
(4, 'Archivé');

---------------------------------------------------
---                service_order                ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  service_order ( 
	id                   INTEGER PRIMARY KEY  ,
	date_created         DATE NOT NULL    ,
	date_due             DATE     ,
	employee_id          INTEGER   ,
	customer_id          INTEGER   ,
	notes_receipt        TEXT     ,
	notes_internal       TEXT     ,
	status_id            INTEGER NOT NULL DEFAULT 1   ,
	FOREIGN KEY ( employee_id ) REFERENCES employee( id )  ,
	FOREIGN KEY ( customer_id ) REFERENCES customer( id )  ,
	FOREIGN KEY ( status_id ) REFERENCES so_status( id )
 );

---------------------------------------------------
---          junc_service_order_item            ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_service_order_item (
	id                   INTEGER PRIMARY KEY  ,
	service_order_id     INTEGER NOT NULL   ,
	item_id              INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	unit_cost            REAL     ,
	discount_amount      REAL     ,
	discount_percent     REAL     ,
	price_changed        INTEGER NOT NULL DEFAULT 0   ,
	price_estimated      INTEGER NOT NULL DEFAULT 0   ,
	CONSTRAINT pk_junc_service_order_item UNIQUE ( service_order_id, item_id ),
	FOREIGN KEY ( service_order_id ) REFERENCES service_order( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( item_id ) REFERENCES item( id )
 );

---------------------------------------------------
---          junc_service_order_labour          ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_service_order_labour (
	id                   INTEGER PRIMARY KEY  ,
	service_order_id     INTEGER NOT NULL   ,
	labour_id            INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	unit_cost            REAL     ,
	discount_amount      REAL     ,
	discount_percent     REAL     ,
	price_changed        INTEGER NOT NULL DEFAULT 0   ,
	price_estimated      INTEGER NOT NULL DEFAULT 0   ,
	CONSTRAINT pk_junc_service_order_labour UNIQUE ( service_order_id, labour_id ),
	FOREIGN KEY ( service_order_id ) REFERENCES service_order( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( labour_id ) REFERENCES labour( id )
 );

---------------------------------------------------
---         junc_service_order_assembly         ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  junc_service_order_assembly (
	id                   INTEGER PRIMARY KEY  ,
	service_order_id     INTEGER NOT NULL   ,
	assembly_id          INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	unit_cost            REAL     ,
	discount_amount      REAL     ,
	discount_percent     REAL     ,
	price_changed        INTEGER NOT NULL DEFAULT 0   ,
	price_estimated      INTEGER NOT NULL DEFAULT 0   ,
	CONSTRAINT pk_junc_service_order_assembly UNIQUE ( service_order_id, assembly_id ),
	FOREIGN KEY ( service_order_id ) REFERENCES service_order( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( assembly_id ) REFERENCES assembly( id )
 );

-- SS-258: a line takes quantity x assembly_id kits from assembly.quantity while
-- its order holds stock (status 2 or 3), and a return gives back those kits.
-- A line saved before SS-258 took recipe items instead: those items count as
-- kits built and then taken, so upgrade moves no stock and changes no row
-- (test in database_connection.rs).

-- SS-266: each service order line freezes unit_price, unit_cost and its
-- discount when added (discount_amount = $ off each unit, discount_percent =
-- % off; at most one is set). price_changed = price set by hand.
-- price_estimated = values copied from inventory at upgrade
-- (so_price_migration.rs adds these columns to an old database).

---------------------------------------------------
---         junc_service_order_service          ---
---------------------------------------------------
-- A service line points to a frozen service version (service.status_id 4).
-- Its parts are lines of that version; quantity multiplies them. unit_price is
-- final price of version, unit_cost sum of part costs, when added.
CREATE TABLE IF NOT EXISTS  junc_service_order_service (
	id                   INTEGER PRIMARY KEY  ,
	service_order_id     INTEGER NOT NULL   ,
	service_id           INTEGER NOT NULL   ,
	quantity             INTEGER NOT NULL DEFAULT 1   ,
	unit_price           REAL     ,
	unit_cost            REAL     ,
	discount_amount      REAL     ,
	discount_percent     REAL     ,
	price_changed        INTEGER NOT NULL DEFAULT 0   ,
	price_estimated      INTEGER NOT NULL DEFAULT 0   ,
	CONSTRAINT pk_junc_service_order_service UNIQUE ( service_order_id, service_id ),
	FOREIGN KEY ( service_order_id ) REFERENCES service_order( id ) ON DELETE CASCADE  ,
	FOREIGN KEY ( service_id ) REFERENCES service( id )
 );

---------------------------------------------------
---                shop_settings                ---
---------------------------------------------------
-- Shop name and address for printed quotes and invoices (SS-266). One row
-- only (id 1). Web portal connection (plan 011): web_address and web_key;
-- web_cursor is "now" of last pull, as web sent it (RFC 3339); web_last_sync
-- and web_last_error are time and error of last sync.
CREATE TABLE IF NOT EXISTS  shop_settings (
	id                   INTEGER PRIMARY KEY CHECK (id = 1)  ,
	shop_name            TEXT     ,
	address              TEXT     ,
	web_address          TEXT     ,
	web_key              TEXT     ,
	web_cursor           TEXT     ,
	web_last_sync        TEXT     ,
	web_last_error       TEXT
 );

INSERT INTO shop_settings (id) SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM shop_settings);

---------------------------------------------------
---                   account                   ---
---------------------------------------------------
CREATE TABLE IF NOT EXISTS  account ( 
	id                   INTEGER PRIMARY KEY  ,
	username_hash        TEXT NOT NULL UNIQUE    ,
	password_hash        TEXT NOT NULL    ,
	date_created         DATE NOT NULL    
 );

CREATE TABLE IF NOT EXISTS database_version (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    version INT NOT NULL
);

-- One row only (id 1): schema runs at each start. Migration of SS-253 reduces older databases to one row.
INSERT INTO database_version (version) SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM database_version);
