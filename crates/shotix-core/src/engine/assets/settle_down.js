(async (args) => {
    document.querySelectorAll('img[loading="lazy"]').forEach((img) => { img.loading = 'eager'; });

    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const step = Math.max(200, Math.round(window.innerHeight * 0.75));
    // Endless pages keep growing: stop after args.maxMs or below args.maxY.
    const started = Date.now();
    for (let y = 0; y < document.documentElement.scrollHeight; y += step) {
        if (Date.now() - started > args.maxMs || y > args.maxY) break;
        window.scrollTo({ top: y, behavior: 'instant' });
        await sleep(120);
    }
    window.scrollTo({ top: document.documentElement.scrollHeight, behavior: 'instant' });
    await sleep(300);
})
