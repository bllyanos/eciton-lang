# The site of Eciton

A small program that has the pages of `eciton docs` in it: the page in front, and the documentation behind it. The top of
`Dockerfile` says how to make the image. To try it here:

```sh
eciton docs . site/pages && cp -r site/media site/pages/ && eciton run site
```

It listens on port 8792, or on the one in `PORT`.

The documentation of the ORM is in the folder `site/pages/orm`. It comes from
[eciton-orm](https://github.com/bllyanos/eciton-orm): `manual/make.sh <this folder>/pages/orm` writes it there.
