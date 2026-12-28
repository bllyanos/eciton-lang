# The site of swarm

A small program that has the pages of `swarm docs` in it: the page in front, and the documentation behind it. The top of
`Dockerfile` says how to make the image. To try it here:

```sh
swarm docs . site/pages && swarm run site
```

It listens on port 8792, or on the one in `PORT`.
