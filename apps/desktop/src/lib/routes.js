// Sidebar nav items in design system order; icon is an Icon name.
export const appRoutes = [
  { name: "Home", path: "/", icon: "home" },
  { name: "Inventory", path: "/inventory", icon: "inventory" },
  { name: "Incoming Items", path: "/incoming-items", icon: "incoming" },
  { name: "Purchase Orders", path: "/purchase-orders", icon: "purchase-order" },
  { name: "Service Orders", path: "/ServiceOrder", icon: "service-order" },
  { name: "Services", path: "/services", icon: "services" },
  { name: "Appointments", path: "/appointments", icon: "appointments" },
];

// Account layout pages: no sidebar.
export const accountPaths = ["/login", "/register"];
