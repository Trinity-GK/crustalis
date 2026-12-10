# Prebuilt images

Building the Docker image compiles Rust, which takes minutes and more memory than a small server has. `npm run images:push` builds the site's two images on your own machine and pushes them to a registry, so servers pull them instead of building.

## Settings

| Setting | Where | Effect |
| --- | --- | --- |
| `APP_IMAGE` | `docker/compose.env` | The app image Compose pulls instead of building (site, admin, worker, scheduler, migrations) |
| `SSR_IMAGE` | `docker/compose.env` | The server-rendering image |

Both are commented out in [docker/compose.env.example](../../docker/compose.env.example); unset, Compose builds `laravel-rust-cms:latest` locally.

## For developers

```sh
npm run images:push                                  # ghcr.io/<owner>/<repo>, tagged from git
npm run images:push -- ghcr.io/acme/site --tag v1.2.0
npm run images:push -- --platform linux/arm64        # another platform (default linux/amd64)
npm run images:push -- --no-push                     # build and load locally, push nothing
```

| Argument | Meaning | Default |
| --- | --- | --- |
| first plain argument | The image name | `ghcr.io/<owner>/<repo>` from the `origin` remote, when that's on GitHub |
| `--tag` | The tag | `git describe --tags --always --dirty` |
| `--platform` | Target platform | `linux/amd64` |
| `--no-push` | Build only (`--load` instead of `--push`) | push |

It uses `docker buildx` and makes two images, each also tagged `latest`:

- `<name>:<tag>`, the `runtime` stage of the [Dockerfile](../../Dockerfile): site, admin, worker, scheduler and migrations;
- `<name>-ssr:<tag>`, from [docker/ssr.Dockerfile](../../docker/ssr.Dockerfile): server rendering.

The images hold this checkout as it is: its modules and your own code. Uncommitted changes go in too, and the tag then ends in `-dirty` (the script warns).

**Pushing to GitHub's registry** needs a token that may write packages:

```sh
gh auth refresh -s write:packages
gh auth token | docker login ghcr.io -u <your GitHub login> --password-stdin
```

**Deploying without building**, with Docker Compose: set the images in `docker/compose.env`, then pull and start.

```ini
APP_IMAGE=ghcr.io/acme/site:v1.2.0
SSR_IMAGE=ghcr.io/acme/site-ssr:v1.2.0
```

```sh
docker compose --env-file docker/compose.env pull
docker compose --env-file docker/compose.env up -d --no-build
```

Fly.io, Render and Railway can run the images too ([Deployment](../deployment.md#prebuilt-images)).

## Limits and gotchas

- Without an image name and with an `origin` that isn't on GitHub, it stops and asks for one.
- A private repository's images are private. The server needs `docker login ghcr.io` with a token that has `read:packages`.
- Building for `linux/amd64` on an ARM machine works, only slower.
- Run `npm run ci` before pushing an image for production: the script builds whatever is checked out and runs no tests.

## See also

- [Deployment](../deployment.md#prebuilt-images), [Updating the CMS](cms-update.md)
- [scripts/images.mjs](../../scripts/images.mjs), [compose.yaml](../../compose.yaml)
