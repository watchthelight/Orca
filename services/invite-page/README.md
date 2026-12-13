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
publishes it with GitHub Pages. It starts by hand only, so a changed page goes out when
somebody decides it does. The repository's Pages source is "GitHub Actions", the custom domain
is `orca.watchthelight.org` with HTTPS enforced, and the owner's DNS zone has a CNAME record
`orca` that points to `watchthelight.github.io`, answered by DNS only. All three were set on
2026-12-13 on the owner's word.

## Looking at it on the development machine

```
python -m http.server 8377 --bind 127.0.0.1 --directory services/invite-page
```

Then open `http://127.0.0.1:8377/join.html#<ticket>`. That server wants the `.html` in the
address, the host does not. The mark is not in this folder: the workflow copies
`apps/desktop/src/assets/mark.svg` next to the pages, and without it the name stands alone.
