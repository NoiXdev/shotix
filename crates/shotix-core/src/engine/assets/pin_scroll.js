// Defensive: puts inner scrollers (endless sliders) back if a resize resets them.
// The full-page capture itself clips beyond the viewport and does not resize it.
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
