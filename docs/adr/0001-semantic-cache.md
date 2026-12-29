# Persist file facts and rebuild bindings

Adding or deleting a module can change how an unchanged caller resolves. Atlas persists file facts outside the project and binds them again for every snapshot. This retains the cost of resolving edges and prevents a previous snapshot's bindings from surviving by default.
