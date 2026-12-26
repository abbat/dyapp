enum InventoryLoad: Sendable {
    case loaded([IdentityInventoryRow], published: Bool, allowed: Bool?, otherCopy: Bool), failed
}
