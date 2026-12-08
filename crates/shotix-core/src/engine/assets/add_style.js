// The built-in CSS goes in as text; every user rule is inserted on its own, so one
// invalid selector is rejected alone and cannot disable the other rules.
(async (args) => {
    const style = document.createElement('style');
    style.textContent = args.css;
    (document.head || document.documentElement).appendChild(style);
    for (const rule of args.rules) {
        try { style.sheet.insertRule(rule, style.sheet.cssRules.length); } catch {}
    }
})
