# The site of Tetramorium

A small program that has the pages of `terium docs` in it: the page in front, and the documentation behind it. The top of
`Dockerfile` says how to make the image. To try it here:

```sh
terium docs . site/pages && terium run site
```

It listens on port 8792, or on the one in `PORT`.

The documentation of the ORM is in the folder `site/pages/orm`. It comes from
[tetramorium-orm](https://github.com/bllyanos/tetramorium-orm): `manual/make.sh <this folder>/pages/orm` writes it there.
