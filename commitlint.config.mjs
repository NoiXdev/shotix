export default {
  extends: ['@commitlint/config-conventional'],
  rules: {
    // Chosen, not inherited. 100 is the number every other line-length decision in
    // this repository uses (`printWidth` in prettier.config.mjs), and `git log`
    // indents a body by four spaces, so a 100-column body still fits a 104-column
    // terminal without wrapping. The conventional default happens to be 100 as well —
    // the point is that it is now a decision, and raising it would be one too.
    //
    // Worth knowing before trusting the name: commitlint's parser puts ordinary
    // trailers in the BODY. A long `Co-Authored-By` line is held to this limit, not to
    // the footer's — measured, not assumed.
    'body-max-line-length': [2, 'always', 100],
    // Off on purpose, and it governs less than it sounds like: only what the parser
    // recognises as a footer, which here is a `BREAKING CHANGE:` note. That note is
    // copied verbatim into the changelog, where a hard wrap in the middle of a
    // sentence reads as a formatting bug, and a wrapped link stops being a link. So
    // the one kind of line that must be allowed to run long is allowed to. This is not
    // a general licence: everything else in a message is still capped above.
    'footer-max-line-length': [0],
  },
}
