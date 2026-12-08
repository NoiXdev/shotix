# Security policy

## Reporting a vulnerability

Write to **security@noix.dev**. Please do not open a public issue for anything
you believe is a security problem: the issue tracker is public from the moment
you press the button.

Include whatever you have: what you did, what happened, and which version you
were running (on macOS, Shotix > About Shotix; on every platform, `shotix --version`). A proof of
concept helps, and so does an explanation of what an attacker gains, but a
report you are unsure about is still worth sending.

**Do not include secrets.** Leave out cookie values, tokens and passwords, and
describe their role instead.

## What is in scope

- **Browser download.** On first launch Shotix downloads a browser engine and
  stores it in its data folder. A way to make it fetch or run something other
  than the pinned build is in scope.
- **Pages you capture.** Shotix loads the pages you give it in a browser. A
  page that escapes that browser, or makes Shotix read or write files outside
  the output folder, is in scope.
- **Cookies and settings.** Cookies you configure are sent only to the pages
  you capture. A path that writes them to logs, exported `.shotix.json` files
  or error messages is in scope.
- **Import files.** A crafted `.shotix.json` or URL list that makes Shotix do
  something other than load the listed pages is in scope.

## What is not

- Findings that need an attacker who already has access to your unlocked
  account.
- Behaviour of the websites you capture, or of a browser you chose with
  `SHOTIX_CHROME`.
- Results from automated scanners with no reproduction attached.

## Which versions

The latest release. There are no maintenance branches: a fix ships in the next
release. The current release is on the
[releases page](https://github.com/NoiXdev/shotix/releases/latest).

## What happens next

You will get a reply. If the report is a vulnerability, it is fixed and the
release notes say what changed; you are credited by the name you ask for, or
not at all. If it is not one, you get the reasoning rather than silence.
