// The full-page capture briefly resizes the viewport and resets inner scrollers (endless sliders).
(async (args) => {
    const root = document.scrollingElement;
    const saved = Array.from(document.querySelectorAll('*'))
        .filter((el) => el !== root && el !== document.body && (el.scrollLeft || el.scrollTop))
        .map((el) => [el, el.scrollLeft, el.scrollTop]);
    const restore = () => saved.forEach(([el, x, y]) => {
        if (el.scrollLeft !== x) el.scrollLeft = x;
        if (el.scrollTop !== y) el.scrollTop = y;
    });
    window.addEventListener('resize', restore, true);
    new ResizeObserver(restore).observe(document.documentElement);
})
