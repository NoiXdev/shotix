(async (args) => {
    document.querySelectorAll('img[loading="lazy"]').forEach((img) => { img.loading = 'eager'; });

    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const step = Math.max(200, Math.round(window.innerHeight * 0.75));
    // Endless pages keep growing: stop when the run's scroll budget (args.maxMs) is spent or below args.maxY.
    const deadline = Date.now() + args.maxMs;
    for (let y = 0; y < document.documentElement.scrollHeight; y += step) {
        if (Date.now() >= deadline || y > args.maxY) break;
        window.scrollTo({ top: y, behavior: 'instant' });
        await sleep(120);
    }
    window.scrollTo({ top: document.documentElement.scrollHeight, behavior: 'instant' });
    await sleep(300);
})
