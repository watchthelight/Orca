<!-- <wtl> project: orca | file: services/invite-page/README.md | author: watchthelight </wtl> -->
# The invitation page

Three static files for `orca.watchthelight.org`. `join.html` is what an HTTPS invitation link
opens: `https://orca.watchthelight.org/join#<ticket>`. Its script reads the ticket from the part
of the address after the `#`, checks how it is written and puts it in an `orca://join/` link.
`index.html` says what Orca is and links to the program.

The page loads nothing from another site, has no analytics and sends nothing. The ticket is in
the fragment, which a browser does not send, so it does not reach the host or its logs. Why the
page exists and what it may do is in docs/decisions/0010-the-invitation-host.md and
docs/architecture/invitations.md.

## Putting it on the host

`.github/workflows/invite-page.yml` copies these files and the app's mark into one folder and
publishes it with GitHub Pages. It starts by hand only. Before its first run the repository's
Pages source has to be "GitHub Actions", the custom domain `orca.watchthelight.org`, and the
DNS zone needs a CNAME record `orca` that points to `watchthelight.github.io`. Each of those is
the owner's to approve (CLAUDE.md, "Limits on what a session may do").

## Looking at it on the development machine

```
python -m http.server 8377 --bind 127.0.0.1 --directory services/invite-page
```

Then open `http://127.0.0.1:8377/join.html#<ticket>`. That server wants the `.html` in the
address, the host does not. The mark is not in this folder: the workflow copies
`apps/desktop/src/assets/mark.svg` next to the pages, and without it the name stands alone.
