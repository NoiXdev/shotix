// Scrolling back up step by step leaves scroll-driven blocks (scrollytelling) in their first state.
(async (args) => {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const step = Math.max(200, Math.round(window.innerHeight * 0.75));
    // Endless pages: start no lower than args.maxY and stop when the scroll budget left (args.maxMs) is spent.
    const deadline = Date.now() + args.maxMs;
    for (let y = Math.min(document.documentElement.scrollHeight, args.maxY); y > 0; y -= step) {
        if (Date.now() >= deadline) break;
        window.scrollTo({ top: y, behavior: 'instant' });
        await sleep(100);
    }
    window.scrollTo({ top: 0, behavior: 'instant' });
    window.dispatchEvent(new Event('scroll'));
})
