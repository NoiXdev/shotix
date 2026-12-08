// Runs before any page script, so the site reads the theme on its first paint.
(async (args) => {
    try { localStorage.setItem(args.key, args.value); } catch {}
})
