(async (args) => {
    const pending = Array.from(document.images).filter((img) => !img.complete);
    await Promise.race([
        Promise.all(pending.map((img) => new Promise((r) => { img.addEventListener('load', r, { once: true }); img.addEventListener('error', r, { once: true }); }))),
        new Promise((r) => setTimeout(r, 10000)),
    ]);
    await document.fonts.ready;
})
