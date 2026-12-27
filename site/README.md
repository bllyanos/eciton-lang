# The site of swarm

A small program that has the pages of `swarm docs` in it: the documentation on port 8791, and the page in front on 8792.
The top of `Dockerfile` says how to make the image. To try it here:

```sh
swarm docs . site/pages && swarm run site
```

| Variable | |
| --- | --- |
| `DOCS_URL` | where the documentation is for others, like `https://docs.example.com`, without a `/` at the end. Links of the page in front lead there |
| `HOME_URL` | where the page in front is, for the name at the top of the documentation |
| `DOCS_PORT`, `HOME_PORT` | other ports |
