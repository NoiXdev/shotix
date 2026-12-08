// Same as Playwright's `animations: 'disabled'`: finite animations jump to their
// end state, infinite ones go back to their initial state.
(async (args) => {
    for (const animation of document.getAnimations()) {
        const timing = animation.effect ? animation.effect.getComputedTiming() : null;
        if (!timing || timing.endTime === Infinity || animation.playbackRate === 0) animation.cancel();
        else animation.finish();
    }
})
