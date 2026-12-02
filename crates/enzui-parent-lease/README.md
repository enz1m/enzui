# enzui-parent-lease

The lifetime rules for an XDG portal parent lease, with no Wayland or portal
dependency.

A parented portal request carries a `parent_window` handle that is only
meaningful while the exported protocol object behind it is alive. Every adopter
owes the same four things:

1. hold the lease for exactly as long as the request wants the parent
   relationship;
2. release it once, when the request settles or is cancelled;
3. retire it the moment the surface it names is replaced;
4. refuse a response that belongs to a lease it no longer holds.

`ParentLease` is that owner. It is generic over the lease type, so the rules are
tested without a compositor.

## Surface identity

The owner assigns a unique `SurfaceIncarnation` when creating a surface so
leases can distinguish surfaces that reuse a numeric object ID or window ID.

`enzui-wayland` adopts these rules for the real xdg-foreign export, and
`enzui-widgets` adopts them for portal requests.
