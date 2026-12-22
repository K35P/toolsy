# Security policy

## Supported versions

Only the latest version of Toolsy gets security fixes. You can download it from the [README](README.md#download), or let the app update itself.

## Reporting a vulnerability

Please do not open a public issue. Send a [private report](https://github.com/K35P/toolsy/security/advisories/new) instead: only the maintainers can read it.

Include, if you can:

- the version of Toolsy (shown in Settings) and your operating system
- the steps to reproduce the problem, with a sample file if one is needed
- what an attacker could do with it

You will get an answer in the report itself, and credit in the release notes if you want it. Please keep the details private until a fix is available.

## What matters most

Toolsy opens files that may come from strangers and updates itself, so these reports are especially useful:

- images, SVG or PDF files that run code, or make the app read or write files it should not
- ways around the folder checks of the app
- ways to install an update that is not signed with the key of the project
